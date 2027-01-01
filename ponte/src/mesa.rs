//! O editor de áudio para o Kotlin. Tempos em quadros de 48 kHz; edições em JSON, com a lista em som/src/mesa.rs.
use crate::{NUMERO, com, devolve, texto, trava};
use jni::JNIEnv;
use jni::objects::{JClass, JFloatArray, JString};
use jni::sys::{jboolean, jbyteArray, jfloatArray, jint, jlong, jstring};
use nucleo::Filmes;
use serde_json::{Value, json};
use som::{Aberta, Acao, Alvo, CURVAS, Efeito, Exportar, FormatoSom, Gravacao, Mesas, Mistura, Quadro, Resultado, TipoEfeito};
use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, LazyLock, Mutex};

struct Tela {
    aberta: Aberta,
    mistura: Mutex<Option<Mistura>>,
    gravacao: Mutex<Option<Gravacao>>,
}

static MESAS: LazyLock<Mutex<HashMap<i64, Arc<Tela>>>> = LazyLock::new(Mutex::default);

fn tela(n: jlong) -> Resultado<Arc<Tela>> {
    trava(&MESAS).get(&n).cloned().ok_or_else(|| "O projeto foi fechado".into())
}

fn ler<T: serde::de::DeserializeOwned>(env: &mut JNIEnv, s: &JString) -> Resultado<T> {
    serde_json::from_str(&texto(env, s)?).map_err(|e| format!("Pedido inválido: {e}"))
}

fn onda(env: &JNIEnv, v: &[[f32; 2]]) -> Resultado<jbyteArray> {
    let b: Vec<u8> = v.iter().flatten().map(|v| (v * 255.0).round() as u8).collect();
    env.byte_array_from_slice(&b).map(|b| b.into_raw()).map_err(|e| e.to_string())
}

fn numeros(env: &JNIEnv, v: &[f32]) -> Resultado<jfloatArray> {
    let a = env.new_float_array(v.len() as i32).map_err(|e| e.to_string())?;
    env.set_float_array_region(&a, 0, v).map_err(|e| e.to_string())?;
    Ok(a.into_raw())
}

ponte! {
    // os efeitos, as curvas prontas e os formatos, para o Kotlin não repetir as listas
    Java_com_estudio_yrrc_Motor_mesaCatalogo(env) -> jstring = std::ptr::null_mut(); {
        let e: Vec<Value> = TipoEfeito::TODOS.iter().map(|t| {
            let c: Vec<Value> = t.controles().iter().map(|c| json!({"chave": c.chave, "nome": c.nome, "min": c.min, "max": c.max, "padrao": c.padrao, "unidade": c.unidade, "passo": c.passo})).collect();
            json!({"chave": t.chave(), "nome": t.nome(), "controles": c})
        }).collect();
        let c: Vec<Value> = CURVAS.iter().enumerate().map(|(i, c)| json!({"nome": c.0, "valores": Efeito::valores_da_curva(i)})).collect();
        let f: Vec<Value> = [FormatoSom::Mp3, FormatoSom::M4a, FormatoSom::Wav, FormatoSom::Flac].iter().map(|f| json!({"chave": f, "extensao": f.extensao(), "qualidades": f.qualidades()})).collect();
        devolve(env, &json!({"efeitos": e, "curvas": c, "formatos": f}).to_string())
    }

    Java_com_estudio_yrrc_Motor_mesaAbrir(env, pasta: JString<'l>, id: JString<'l>) -> jlong = 0; {
        let aberta = Aberta::abrir(&Mesas::em(texto(env, &pasta)?).pasta(&texto(env, &id)?)?)?;
        let n = NUMERO.fetch_add(1, Ordering::Relaxed);
        trava(&MESAS).insert(n, Arc::new(Tela { aberta, mistura: Mutex::default(), gravacao: Mutex::default() }));
        Ok(n)
    }

    Java_com_estudio_yrrc_Motor_mesaFechar(_env, n: jlong) -> () = (); {
        if let Some(t) = trava(&MESAS).remove(&n) {
            t.aberta.cancelar();
        }
        Ok(())
    }

    // devolve os pedaços que devem ficar escolhidos. Trocar a velocidade demora: chame fora da tela
    Java_com_estudio_yrrc_Motor_mesaFazer(env, n: jlong, a: JString<'l>) -> jstring = std::ptr::null_mut(); {
        let a: Acao = ler(env, &a)?;
        let t = tela(n)?;
        t.aberta.preparar(&a)?;
        let ids = t.aberta.fazer(&a)?;
        devolve(env, &json!(ids).to_string())
    }

    Java_com_estudio_yrrc_Motor_mesaArrastar(env, n: jlong, a: JString<'l>) -> () = (); {
        let a: Acao = ler(env, &a)?;
        tela(n)?.aberta.edicao().arrastar(&a)
    }

    // 0 solta o arrasto, 1 desfaz, 2 refaz, 3 marca, 4 aplica desde a marca, 5 volta à marca
    Java_com_estudio_yrrc_Motor_mesaHistorico(_env, n: jlong, o_que: jint) -> () = (); {
        let t = tela(n)?;
        let mut e = t.aberta.edicao();
        match o_que { 1 => e.desfazer(), 2 => e.refazer(), 3 => e.marcar(), 4 => e.aplicar(), 5 => e.cancelar(), _ => e.soltar() }
        Ok(())
    }

    Java_com_estudio_yrrc_Motor_mesaEstado(env, n: jlong) -> jstring = std::ptr::null_mut(); {
        let t = tela(n)?;
        let (m, desfaz, refaz, copiado) = { let e = t.aberta.edicao(); (e.mesa().clone(), e.desfaz(), e.refaz(), e.copiado()) };
        // a amostra do ruído são mil números que a tela não usa: vai só se existe
        let mut faixas = json!(m.faixas);
        fn enxugar(v: &mut Value) {
            match v {
                Value::Object(o) => {
                    if let Some(a) = o.get_mut("amostra") { *a = json!(true); }
                    o.values_mut().for_each(enxugar);
                }
                Value::Array(a) => a.iter_mut().for_each(enxugar),
                _ => {}
            }
        }
        enxugar(&mut faixas);
        let toca: Vec<bool> = m.faixas.iter().map(|f| m.toca(f)).collect();
        let curvas: Vec<Value> = m.faixas.iter().flat_map(|f| f.efeitos.iter().chain(f.pedacos.iter().flat_map(|p| &p.efeitos)))
            .filter(|e| e.tipo == TipoEfeito::Equalizador).map(|e| json!([e.id, e.curva_pronta()])).collect();
        devolve(env, &json!({"faixas": faixas, "toca": toca, "duracao": m.duracao(), "desfaz": desfaz, "refaz": refaz, "copiado": copiado, "curvas": curvas}).to_string())
    }

    Java_com_estudio_yrrc_Motor_mesaIma(_env, n: jlong, t: jlong, sem: jlong, alcance: jlong) -> jlong = -1; {
        Ok(tela(n)?.aberta.mesa().ima(t, sem.max(0) as u64, alcance).unwrap_or(-1))
    }

    // `fd`: um arquivo aberto para leitura, que passa a ser deste lado e é fechado aqui
    Java_com_estudio_yrrc_Motor_mesaImportar(env, n: jlong, fd: jint, nome: JString<'l>, ext: JString<'l>) -> jstring = std::ptr::null_mut(); {
        #[cfg(unix)]
        // SAFETY: o Kotlin entrega o descritor com detachFd e não mexe mais nele
        let f: File = unsafe { std::os::fd::FromRawFd::from_raw_fd(fd) };
        #[cfg(not(unix))]
        let f: File = { let _ = fd; return Err("Só no Android".into()) };
        let (nome, ext) = (texto(env, &nome)?, texto(env, &ext)?);
        let novo = tela(n)?.aberta.importar(f, &nome, &ext)?;
        devolve(env, &json!(novo).to_string())
    }

    // de 0 a 1000
    Java_com_estudio_yrrc_Motor_mesaProgresso(_env, n: jlong) -> jint = 0; {
        Ok(tela(n)?.aberta.progresso.feito.load(Ordering::Relaxed) as jint)
    }

    Java_com_estudio_yrrc_Motor_mesaCancelar(_env, n: jlong) -> () = (); {
        tela(n)?.aberta.cancelar();
        Ok(())
    }

    // máximo e médio de cada coluna, um byte para cada. `de` e `ate` contam a partir do começo do arquivo,
    // para a onda continuar certa enquanto o pedaço é aparado ou levado
    Java_com_estudio_yrrc_Motor_mesaOnda(env, n: jlong, pedaco: jlong, de: jlong, ate: jlong, colunas: jint) -> jbyteArray = std::ptr::null_mut(); {
        let t = tela(n)?;
        let m = t.aberta.mesa();
        let p = m.pedaco(pedaco as u64).ok_or("Esse som não existe mais")?;
        let zero = p.inicio - p.entrada;
        onda(env, &t.aberta.acervo.onda(p, zero + de, zero + ate, colunas.max(1) as usize)?)
    }

    Java_com_estudio_yrrc_Motor_mesaMapa(env, n: jlong, colunas: jint) -> jbyteArray = std::ptr::null_mut(); {
        onda(env, &tela(n)?.aberta.mapa(colunas.clamp(1, 4096) as usize))
    }

    // com os efeitos da faixa, menos `sem`
    Java_com_estudio_yrrc_Motor_mesaOndaPronta(env, n: jlong, faixa: jlong, de: jlong, ate: jlong, colunas: jint, sem: jlong) -> jbyteArray = std::ptr::null_mut(); {
        onda(env, &tela(n)?.aberta.onda_pronta(faixa as u64, de, ate, colunas.max(1) as usize, (sem > 0).then_some(sem as u64))?)
    }

    Java_com_estudio_yrrc_Motor_mesaEspectro(env, n: jlong, faixa: jlong, t: jlong, colunas: jint) -> jfloatArray = std::ptr::null_mut(); {
        numeros(env, &tela(n)?.aberta.espectro(faixa as u64, t, colunas.clamp(1, 1024) as usize)?)
    }

    Java_com_estudio_yrrc_Motor_mesaCurva(env, valores: JString<'l>, pontos: jint) -> jfloatArray = std::ptr::null_mut(); {
        let mut e = Efeito::novo(0, TipoEfeito::Equalizador);
        for (k, v) in ler::<HashMap<String, f32>>(env, &valores)? {
            e.definir(&k, v);
        }
        numeros(env, &e.curva(pontos.clamp(2, 2048) as usize))
    }

    Java_com_estudio_yrrc_Motor_mesaAmostra(env, n: jlong, alvo: JString<'l>, efeito: jlong, faixa: jlong, de: jlong, ate: jlong) -> () = (); {
        let a: Alvo = ler(env, &alvo)?;
        tela(n)?.aberta.amostra(&a, efeito as u64, faixa as u64, de, ate).map(|_| ())
    }

    Java_com_estudio_yrrc_Motor_mesaNormalizar(env, n: jlong, alvo: JString<'l>) -> () = (); {
        let a: Alvo = ler(env, &alvo)?;
        tela(n)?.aberta.normalizar(&a).map(|_| ())
    }

    // ---- tocar ----

    Java_com_estudio_yrrc_Motor_mesaTocar(_env, n: jlong, t: jlong) -> () = (); {
        let x = tela(n)?;
        let mut m = trava(&x.mistura);
        match m.as_mut() {
            Some(m) => m.ir(t),
            None => *m = Some(Mistura::nova(x.aberta.acervo.clone(), t, true)),
        }
        Ok(())
    }

    // `ate` zero: não repete. `sem`: um efeito que fica de fora, ou zero
    Java_com_estudio_yrrc_Motor_mesaModo(_env, n: jlong, de: jlong, ate: jlong, sem: jlong) -> () = (); {
        let x = tela(n)?;
        if let Some(m) = trava(&x.mistura).as_mut() {
            m.volta = (ate > de).then_some((de, ate));
            m.sem = (sem > 0).then_some(sem as u64);
        }
        Ok(())
    }

    // enche `saida` e devolve onde o bloco começa, ou -1 no fim. Os dois últimos números são os picos de cada lado
    Java_com_estudio_yrrc_Motor_mesaBloco(env, n: jlong, saida: JFloatArray<'l>) -> jlong = -1; {
        let x = tela(n)?;
        let t = env.get_array_length(&saida).map_err(|e| e.to_string())? as usize;
        let mesa = x.aberta.mesa();
        let mut m = trava(&x.mistura);
        let m = m.as_mut().ok_or("Nada para tocar")?;
        let mut b: Vec<Quadro> = vec![[0.0; 2]; t.saturating_sub(2) / 2];
        let de = m.volta.filter(|v| m.t >= v.1).map_or(m.t, |v| v.0);
        if m.bloco(&mesa, &mut b) == 0 {
            return Ok(-1);
        }
        b.push(m.picos);
        env.set_float_array_region(&saida, 0, b.as_flattened()).map_err(|e| e.to_string())?;
        Ok(de)
    }

    // ---- gravar ----

    Java_com_estudio_yrrc_Motor_mesaGravar(_env, n: jlong, taxa: jint) -> () = (); {
        let x = tela(n)?;
        let g = Gravacao::nova(&x.aberta.acervo, taxa.max(4000) as u32)?;
        *trava(&x.gravacao) = Some(g);
        Ok(())
    }

    Java_com_estudio_yrrc_Motor_mesaGravarBloco(env, n: jlong, som: JFloatArray<'l>, quantos: jint, canais: jint) -> () = (); {
        let mut b = vec![0f32; quantos.max(0) as usize];
        env.get_float_array_region(&som, 0, &mut b).map_err(|e| e.to_string())?;
        let x = tela(n)?;
        trava(&x.gravacao).as_mut().ok_or("Nada está sendo gravado")?.por(&b, canais.max(1) as usize)
    }

    // duração em quadros de 48 kHz, nível desde a última leitura, e a onda dos últimos `pontos`
    Java_com_estudio_yrrc_Motor_mesaGravando(env, n: jlong, pontos: jint) -> jfloatArray = std::ptr::null_mut(); {
        let x = tela(n)?;
        let mut g = trava(&x.gravacao);
        let g = g.as_mut().ok_or("Nada está sendo gravado")?;
        let mut v = vec![g.duracao() as f32, std::mem::take(&mut g.nivel)];
        v.extend(g.onda[g.onda.len().saturating_sub(pontos.max(0) as usize)..].as_flattened());
        numeros(env, &v)
    }

    // vazio se foi descartada
    Java_com_estudio_yrrc_Motor_mesaGravarFim(env, n: jlong, guardar: jboolean) -> jstring = std::ptr::null_mut(); {
        let x = tela(n)?;
        let g = trava(&x.gravacao).take().ok_or("Nada está sendo gravado")?;
        if guardar == 0 {
            g.descartar();
            return devolve(env, "");
        }
        let (fonte, total) = g.terminar(&x.aberta.acervo, &som::Progresso::default())?;
        devolve(env, &json!({"fonte": fonte, "nome": "Gravação", "total": total}).to_string())
    }

    // ---- arquivos ----

    Java_com_estudio_yrrc_Motor_mesaExportar(env, n: jlong, pedido: JString<'l>, para: JString<'l>) -> () = (); {
        let p: Exportar = ler(env, &pedido)?;
        let para = texto(env, &para)?;
        tela(n)?.aberta.exportar(&p, Path::new(&para))
    }

    Java_com_estudio_yrrc_Motor_mesaEntregar(env, n: jlong, para: JString<'l>) -> jlong = 0; {
        let para = texto(env, &para)?;
        tela(n)?.aberta.entregar(Path::new(&para))
    }

    Java_com_estudio_yrrc_Motor_mesaTamanho(env, n: jlong, pedido: JString<'l>) -> jlong = 0; {
        let p: Exportar = ler(env, &pedido)?;
        Ok(p.tamanho(tela(n)?.aberta.mesa().duracao()) as jlong)
    }

    Java_com_estudio_yrrc_Motor_mesas(env, pasta: JString<'l>) -> jstring = std::ptr::null_mut(); {
        let l = Mesas::em(texto(env, &pasta)?).lista();
        devolve(env, &json!(l).to_string())
    }

    Java_com_estudio_yrrc_Motor_mesasNovo(env, pasta: JString<'l>) -> jstring = std::ptr::null_mut(); {
        let id = Mesas::em(texto(env, &pasta)?).novo_id();
        devolve(env, &id)
    }

    Java_com_estudio_yrrc_Motor_mesasNome(env, pasta: JString<'l>, id: JString<'l>) -> jstring = std::ptr::null_mut(); {
        let nome = Mesas::em(texto(env, &pasta)?).nome(&texto(env, &id)?)?;
        devolve(env, &nome)
    }

    Java_com_estudio_yrrc_Motor_mesaGuardar(env, n: jlong, pasta: JString<'l>, id: JString<'l>, nome: JString<'l>) -> () = (); {
        let (pasta, id, nome) = (texto(env, &pasta)?, texto(env, &id)?, texto(env, &nome)?);
        Mesas::em(pasta).guardar(&id, &nome, &tela(n)?.aberta)
    }

    Java_com_estudio_yrrc_Motor_mesasTirar(env, pasta: JString<'l>, id: JString<'l>) -> () = (); {
        let p = texto(env, &pasta)?;
        Mesas::em(p).tirar(&texto(env, &id)?)
    }

    // ---- ida e volta com o vídeo ----

    Java_com_estudio_yrrc_Motor_filmesSomNovo(env, pasta: JString<'l>, mesa: JString<'l>) -> jstring = std::ptr::null_mut(); {
        let f = Filmes::em(texto(env, &pasta)?);
        let c = f.som_novo(&texto(env, &mesa)?)?;
        devolve(env, &c.to_string_lossy())
    }

    // o projeto de áudio de onde veio esse som, ou vazio
    Java_com_estudio_yrrc_Motor_filmesMesaDoSom(env, origem: JString<'l>) -> jstring = std::ptr::null_mut(); {
        let o = texto(env, &origem)?;
        devolve(env, Filmes::mesa_do_som(&o).unwrap_or_default())
    }

    Java_com_estudio_yrrc_Motor_filmesLimparSons(env, pasta: JString<'l>) -> () = (); {
        Filmes::em(texto(env, &pasta)?).limpar_sons();
        Ok(())
    }
}
