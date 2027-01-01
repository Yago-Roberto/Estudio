//! O que o Kotlin chama (classe `com.estudio.yrrc.Motor`). Cada foto aberta tem um número; o desenho
//! da prévia usa uma cópia dos ajustes, então a tela pode mexer nos controles enquanto ela é feita.
use jni::JNIEnv;
use jni::objects::{JByteArray, JClass, JDoubleArray, JString};
use jni::sys::{jboolean, jbyteArray, jdouble, jint, jlong, jstring};
use nucleo::filme::{Acao, Filme, Montagem, QUADROS};
use nucleo::pro::{self, AJUSTES_MASCARA, CONTROLES_PRO, CORES_MISTURA, ControlePro, FORMA_MASCARA, MODELOS, SECOES, TipoMascara};
use nucleo::{Ajustes, CONTROLES, Comando, FONTES, Presets, Filmes, Formato, Foto, Grupo, LOOKS, Lut, ModoApagar, PROPORCOES, Previa, Resultado, Sessao, Vista, escopo_da_foto};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

type Aberta = Arc<Mutex<Sessao>>;
static FOTOS: LazyLock<Mutex<HashMap<i64, Aberta>>> = LazyLock::new(Mutex::default);
static FILMES: LazyLock<Mutex<HashMap<i64, Montagem>>> = LazyLock::new(Mutex::default);
static NUMERO: AtomicI64 = AtomicI64::new(1);

fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn sessao(n: jlong) -> Resultado<Aberta> {
    trava(&FOTOS).get(&n).cloned().ok_or_else(|| "A foto foi fechada".into())
}

fn valores(a: &Ajustes) -> serde_json::Map<String, Value> {
    let mut v: serde_json::Map<String, Value> = CONTROLES.iter().map(|c| c.chave).chain(["look_forca", "angulo"]).map(|c| (c.to_string(), json!(a.valor(c)))).collect();
    // do modo Pro vai só o que saiu do valor de fábrica
    v.extend(a.pro.iter().map(|(k, v)| (k.clone(), json!(v))));
    v
}

fn ficha(c: &ControlePro) -> Value {
    json!({"chave": c.chave, "nome": c.nome, "secao": c.secao, "min": c.min, "max": c.max, "padrao": c.padrao, "divide": c.divide, "opcoes": c.opcoes})
}

/// O que a tela mostra das máscaras, da curva e dos textos.
fn estado_pro(s: &Sessao) -> Value {
    let a = &s.ajustes;
    let m: Vec<Value> = a
        .mascaras
        .iter()
        .enumerate()
        .map(|(i, m)| json!({"tipo": m.tipo.chave(), "nome": m.tipo.nome(), "visivel": m.visivel, "cheia": m.cheia(), "dona": pro::dona(&a.mascaras, i), "valores": m.valores}))
        .collect();
    let t: Vec<Value> = a
        .textos
        .iter()
        .map(|t| json!({"texto": t.texto, "x": t.x, "y": t.y, "tamanho": t.tamanho, "cor": t.cor, "fonte": t.fonte, "caixa": s.foto.caixa_texto(a, t)}))
        .collect();
    json!({"mascaras": m, "mascara": s.mascara(), "mostrar": s.mostrar, "pegas": s.pegas(), "curvas": a.curvas, "textos": t, "data": s.foto.data()})
}

fn filme<T>(n: jlong, f: impl FnOnce(&mut Montagem) -> Resultado<T>) -> Resultado<T> {
    trava(&FILMES).get_mut(&n).ok_or_else(|| "O projeto foi fechado".to_string()).and_then(f)
}

fn acao(env: &mut JNIEnv, s: &JString) -> Resultado<Acao> {
    serde_json::from_str(&texto(env, s)?).map_err(|e| format!("Edição inválida: {e}"))
}

/// Erro ou pânico do Rust vira exceção do Kotlin, com a frase para mostrar.
fn com<'l, T>(env: &mut JNIEnv<'l>, falha: T, f: impl FnOnce(&mut JNIEnv<'l>) -> Resultado<T>) -> T {
    let r = catch_unwind(AssertUnwindSafe(|| f(env))).unwrap_or_else(|_| Err("O motor falhou nessa operação".into()));
    r.unwrap_or_else(|e| {
        let _ = env.throw_new("java/lang/IllegalStateException", e);
        falha
    })
}

fn vista(v: jint) -> Vista {
    match v {
        1 => Vista::Original,
        2 => Vista::Inteira,
        3 => Vista::SemMoldura,
        _ => Vista::Editada,
    }
}

fn texto(env: &mut JNIEnv, s: &JString) -> Resultado<String> {
    env.get_string(s).map(Into::into).map_err(|e| e.to_string())
}

fn devolve(env: &JNIEnv, s: &str) -> Resultado<jstring> {
    env.new_string(s).map(|s| s.into_raw()).map_err(|e| e.to_string())
}

fn bytes(env: &JNIEnv, b: &[u8]) -> Resultado<jbyteArray> {
    env.byte_array_from_slice(b).map(|b| b.into_raw()).map_err(|_| "Faltou memória para essa foto".into())
}

/// Largura e altura (4 bytes cada) e depois os pixels RGBA.
fn pixels(p: &Previa, fora: &mut Vec<u8>) {
    fora.extend((p.largura as i32).to_le_bytes());
    fora.extend((p.altura as i32).to_le_bytes());
    fora.extend_from_slice(p.pixels.as_flattened());
}

macro_rules! ponte {
    ($($nome:ident($env:ident $(, $a:ident: $t:ty)*) -> $r:ty = $falha:expr; $corpo:block)*) => {$(
        #[unsafe(no_mangle)]
        pub extern "system" fn $nome<'l>(mut env: JNIEnv<'l>, _: JClass<'l> $(, $a: $t)*) -> $r {
            com(&mut env, $falha, |$env| $corpo)
        }
    )*};
}

mod mesa;

ponte! {
    // os controles, looks e proporções que existem, para o Kotlin não repetir as listas
    Java_com_estudio_yrrc_Motor_catalogo(env) -> jstring = std::ptr::null_mut(); {
        let grupo = |g| match g { Grupo::Luz => "Luz", Grupo::Cor => "Cor", Grupo::Detalhes => "Detalhes" };
        let c: Vec<Value> = CONTROLES.iter().map(|c| json!({"chave": c.chave, "nome": c.nome, "grupo": grupo(c.grupo), "min": c.min})).collect();
        let secoes: Vec<Value> = SECOES.iter().map(|s| json!({"nome": s.0, "simples": s.1})).collect();
        let tipos: Vec<Value> = TipoMascara::TODOS
            .iter()
            .map(|t| json!({"chave": t.1, "nome": t.2, "procura": t.0.procura(), "forma": FORMA_MASCARA.iter().map(|c| c.chave).filter(|c| t.0.usa(c)).collect::<Vec<_>>()}))
            .collect();
        let fichas = |l: &[ControlePro]| l.iter().map(ficha).collect::<Vec<_>>();
        let pro = json!({"secoes": secoes, "controles": fichas(CONTROLES_PRO), "tipos": tipos, "forma": fichas(FORMA_MASCARA), "ajustes": fichas(AJUSTES_MASCARA),
            "cores": CORES_MISTURA, "modelos": MODELOS.iter().map(|m| m.0).collect::<Vec<_>>(), "fontes": FONTES});
        let l: Vec<&str> = LOOKS.iter().map(|l| l.0).collect();
        let p: Vec<Value> = PROPORCOES.iter().map(|p| json!({"nome": p.0, "razao": p.1})).collect();
        devolve(env, &json!({"controles": c, "looks": l, "proporcoes": p, "quadros": QUADROS.iter().map(|q| q.0).collect::<Vec<_>>(), "pro": pro}).to_string())
    }

    Java_com_estudio_yrrc_Motor_abrir(env, dados: JByteArray<'l>, lado: jint, ajustes: JString<'l>) -> jlong = 0; {
        let b = env.convert_byte_array(&dados).map_err(|_| "Faltou memória para essa foto".to_string())?;
        let t = texto(env, &ajustes)?;
        // uma edição guardada com defeito não impede de abrir a foto
        let a = if t.is_empty() { Ajustes::default() } else { Sessao::ler(&t).unwrap_or_default() };
        let s = Sessao::com(Foto::abrir(b, lado.max(0) as usize)?, a);
        let n = NUMERO.fetch_add(1, Ordering::Relaxed);
        trava(&FOTOS).insert(n, Arc::new(Mutex::new(s)));
        Ok(n)
    }

    Java_com_estudio_yrrc_Motor_fechar(_env, n: jlong) -> () = (); {
        trava(&FOTOS).remove(&n);
        Ok(())
    }

    // `escopo`: 1 põe o histograma como segunda imagem, 2 a forma de onda. `marca`: desenha a máscara aberta
    Java_com_estudio_yrrc_Motor_previa(env, n: jlong, v: jint, w: jint, h: jint, rascunho: jboolean, marca: jboolean, qual: jint) -> jbyteArray = std::ptr::null_mut(); {
        let s = sessao(n)?;
        let (foto, a, m) = { let s = trava(&s); (s.foto.clone(), s.ajustes.clone(), s.marca()) };
        let p = foto.previa_com(&a, vista(v), w.max(1) as usize, h.max(1) as usize, rascunho != 0, m.filter(|_| marca != 0));
        let mut b = Vec::with_capacity(8 + p.pixels.len() * 4);
        pixels(&p, &mut b);
        if qual > 0 {
            pixels(&escopo_da_foto(&foto, &a, &p, vista(v), qual == 2), &mut b);
        }
        bytes(env, &b)
    }

    // uma miniatura por look, uma atrás da outra
    Java_com_estudio_yrrc_Motor_looks(env, n: jlong, lado: jint) -> jbyteArray = std::ptr::null_mut(); {
        let s = sessao(n)?;
        let (foto, a) = { let s = trava(&s); (s.foto.clone(), s.ajustes.clone()) };
        let mut b = Vec::new();
        for look in 0..LOOKS.len() {
            pixels(&foto.miniatura(&Ajustes { look, ..a.clone() }, lado.max(16) as usize), &mut b);
        }
        bytes(env, &b)
    }

    Java_com_estudio_yrrc_Motor_capa(env, n: jlong, lado: jint) -> jbyteArray = std::ptr::null_mut(); {
        let s = sessao(n)?;
        let (foto, a) = { let s = trava(&s); (s.foto.clone(), s.ajustes.clone()) };
        bytes(env, &foto.capa(&a, lado.max(16) as usize)?)
    }

    Java_com_estudio_yrrc_Motor_exportar(env, n: jlong, png: jboolean, qualidade: jint, lado: jint) -> jbyteArray = std::ptr::null_mut(); {
        let s = sessao(n)?;
        let (foto, a) = { let s = trava(&s); (s.foto.clone(), s.ajustes.clone()) };
        let f = if png != 0 { Formato::Png } else { Formato::Jpeg };
        bytes(env, &foto.exportar(&a, f, qualidade.clamp(1, 100) as u8, lado.max(0) as usize)?)
    }

    // o que a tela precisa saber: valores, se dá para desfazer e refazer, tamanho da foto pronta
    Java_com_estudio_yrrc_Motor_estado(env, n: jlong) -> jstring = std::ptr::null_mut(); {
        let s = sessao(n)?;
        let s = trava(&s);
        let a = &s.ajustes;
        let (w, h) = s.foto.tamanho_final(a);
        let e = json!({"valores": valores(a), "look": a.look, "proporcao": a.proporcao, "apagados": a.apagados.len(), "desfaz": s.pode_desfazer(), "refaz": s.pode_refazer(),
            "mudou": *a != Ajustes::default(), "largura": w, "altura": h, "original": [s.foto.largura, s.foto.altura], "ajustes": s.guardar(), "pro": estado_pro(&s)});
        devolve(env, &e.to_string())
    }

    Java_com_estudio_yrrc_Motor_definir(env, n: jlong, chave: JString<'l>, v: jdouble) -> () = (); {
        let c = texto(env, &chave)?;
        trava(&*sessao(n)?).definir(&c, v);
        Ok(())
    }

    // ações sem número: o nome diz tudo
    Java_com_estudio_yrrc_Motor_acao(env, n: jlong, nome: JString<'l>, i: jint) -> () = (); {
        let nome = texto(env, &nome)?;
        let s = sessao(n)?;
        let mut s = trava(&s);
        match nome.as_str() {
            "confirmar" => s.confirmar(),
            "desfazer" => s.desfazer(),
            "refazer" => s.refazer(),
            "reverter" => s.reverter(),
            "girar" => s.girar(),
            "espelhar" => s.espelhar(),
            "look" => s.escolher_look(i.max(0) as usize),
            "proporcao" => s.proporcao(i.max(0) as usize),
            _ => return Err(format!("ação desconhecida: {nome}")),
        }
        Ok(())
    }

    // os pedidos do modo Pro, em JSON (a lista está em nucleo/src/pro.rs)
    Java_com_estudio_yrrc_Motor_pro(env, n: jlong, pedido: JString<'l>) -> () = (); {
        let c: Comando = serde_json::from_str(&texto(env, &pedido)?).map_err(|e| format!("Pedido inválido: {e}"))?;
        let s = sessao(n)?;
        let (foto, a) = { let s = trava(&s); (s.foto.clone(), s.ajustes.clone()) };
        // a procura demora: a sessão fica livre enquanto isso
        let achado = Sessao::procurar(&foto, &a, &c)?;
        trava(&s).fazer(c, achado)
    }

    Java_com_estudio_yrrc_Motor_presets(env, pasta: JString<'l>) -> jstring = std::ptr::null_mut(); {
        let l: Vec<String> = Presets::em(texto(env, &pasta)?).lista().into_iter().map(|p| p.nome).collect();
        devolve(env, &json!(l).to_string())
    }

    // esta foto com cada preset, uma miniatura atrás da outra
    Java_com_estudio_yrrc_Motor_presetsMiniaturas(env, pasta: JString<'l>, n: jlong, lado: jint) -> jbyteArray = std::ptr::null_mut(); {
        let s = sessao(n)?;
        let l = Presets::em(texto(env, &pasta)?).lista();
        let (foto, a) = { let s = trava(&s); (s.foto.clone(), s.ajustes.clone()) };
        let mut b = Vec::new();
        for p in l {
            pixels(&foto.miniatura(&Ajustes { giro: a.giro, espelho: a.espelho, corte: a.corte, ..p.ajustes }, lado.max(16) as usize), &mut b);
        }
        bytes(env, &b)
    }

    Java_com_estudio_yrrc_Motor_presetGuardar(env, pasta: JString<'l>, n: jlong, nome: JString<'l>) -> () = (); {
        let a = trava(&*sessao(n)?).ajustes.clone();
        Presets::em(texto(env, &pasta)?).guardar(&texto(env, &nome)?, &a)
    }

    Java_com_estudio_yrrc_Motor_presetAplicar(env, pasta: JString<'l>, n: jlong, nome: JString<'l>) -> () = (); {
        let nome = texto(env, &nome)?;
        let p = Presets::em(texto(env, &pasta)?).lista().into_iter().find(|p| p.nome == nome).ok_or("Esse preset não existe mais")?;
        let s = sessao(n)?;
        let foto = trava(&s).foto.clone();
        let p = Sessao::preparar_preset(&foto, p.ajustes);
        trava(&s).aplicar_preset(p);
        Ok(())
    }

    Java_com_estudio_yrrc_Motor_presetTirar(env, pasta: JString<'l>, nome: JString<'l>) -> () = (); {
        Presets::em(texto(env, &pasta)?).tirar(&texto(env, &nome)?)
    }

    Java_com_estudio_yrrc_Motor_moverCorte(_env, n: jlong, dx: jdouble, dy: jdouble, zoom: jdouble) -> () = (); {
        trava(&*sessao(n)?).mover_corte(dx, dy, zoom);
        Ok(())
    }

    Java_com_estudio_yrrc_Motor_puxarCorte(_env, n: jlong, x0: jdouble, y0: jdouble, x1: jdouble, y1: jdouble) -> () = (); {
        trava(&*sessao(n)?).puxar_corte([x0, y0, x1, y1]);
        Ok(())
    }

    // pontos: x, y, x, y… de 0 a 1 na foto inteira; raio em fração do lado maior
    Java_com_estudio_yrrc_Motor_apagar(env, n: jlong, modo: jint, pontos: JDoubleArray<'l>, raio: jdouble) -> jboolean = 0; {
        let t = env.get_array_length(&pontos).map_err(|e| e.to_string())? as usize;
        let mut v = vec![0f64; t];
        env.get_double_array_region(&pontos, 0, &mut v).map_err(|e| e.to_string())?;
        let p: Vec<[f64; 2]> = v.as_chunks::<2>().0.to_vec();
        let m = match modo { 1 => ModoApagar::Contorno, 2 => ModoApagar::Linha, _ => ModoApagar::Pincel };
        Ok(trava(&*sessao(n)?).apagar(m, Vista::Inteira, &p, raio) as jboolean)
    }

    // ---- vídeo ----

    // a tabela de cor de um clipe: lado³ cores RGB, vermelho variando primeiro; vazio se a cor não muda
    Java_com_estudio_yrrc_Motor_lut(env, ajustes: JString<'l>, lado: jint) -> jbyteArray = std::ptr::null_mut(); {
        let t = texto(env, &ajustes)?;
        let a = if t.is_empty() { Ajustes::default() } else { Sessao::ler(&t)? };
        let l = Lut::nova(&a, lado.clamp(2, 65) as usize).map(|l| l.cores).unwrap_or_default();
        bytes(env, l.as_flattened())
    }

    Java_com_estudio_yrrc_Motor_filmeAbrir(env, json: JString<'l>) -> jlong = 0; {
        let m = Montagem::abrir(&texto(env, &json)?)?;
        let n = NUMERO.fetch_add(1, Ordering::Relaxed);
        trava(&FILMES).insert(n, m);
        Ok(n)
    }

    Java_com_estudio_yrrc_Motor_filmeFechar(_env, n: jlong) -> () = (); {
        trava(&FILMES).remove(&n);
        Ok(())
    }

    // devolve o item que deve ficar escolhido, ou 0
    Java_com_estudio_yrrc_Motor_filmeFazer(env, n: jlong, a: JString<'l>) -> jlong = 0; {
        let a = acao(env, &a)?;
        filme(n, |m| Ok(m.fazer(&a)?.unwrap_or(0) as jlong))
    }

    Java_com_estudio_yrrc_Motor_filmeArrastar(env, n: jlong, a: JString<'l>) -> () = (); {
        let a = acao(env, &a)?;
        filme(n, |m| m.arrastar(&a))
    }

    // 0 solta o arrasto, 1 desfaz, 2 refaz
    Java_com_estudio_yrrc_Motor_filmeHistorico(_env, n: jlong, o_que: jint) -> () = (); {
        filme(n, |m| {
            match o_que { 1 => m.desfazer(), 2 => m.refazer(), _ => m.soltar() }
            Ok(())
        })
    }

    // o filme e as contas que a tela e o tocador usam
    Java_com_estudio_yrrc_Motor_filmeEstado(env, n: jlong) -> jstring = std::ptr::null_mut(); {
        let e = filme(n, |m| {
            let f = m.filme();
            let e: Vec<Value> = (0..f.clipes.len()).map(|i| { let e = f.escurece(i); json!([e.0, e.1]) }).collect();
            let tamanhos: Vec<Value> = [720, 1080, 2160].iter().map(|m| json!(f.tamanho(*m))).collect();
            Ok(json!({"filme": f, "inicios": f.inicios(), "duracao": f.duracao(), "escurece": e, "valores": f.clipes.iter().map(|c| valores(&c.cor)).collect::<Vec<_>>(),
                "tamanhos": tamanhos, "aspecto": f.aspecto(), "quadros": f.quadros(),
                "desfaz": m.desfaz(), "refaz": m.refaz()}))
        })?;
        devolve(env, &e.to_string())
    }

    // ponto de encaixe perto de t, ou -1
    Java_com_estudio_yrrc_Motor_filmeIma(_env, n: jlong, t: jlong, id: jlong, alcance: jlong) -> jlong = -1; {
        filme(n, |m| Ok(m.filme().ima(t, id.max(0) as u64, alcance).unwrap_or(-1)))
    }

    Java_com_estudio_yrrc_Motor_filmes(env, pasta: JString<'l>) -> jstring = std::ptr::null_mut(); {
        let l: Vec<Value> = Filmes::em(texto(env, &pasta)?).lista().into_iter()
            .map(|f| json!({"id": f.id, "nome": f.nome, "quando": f.quando, "duracao": f.duracao})).collect();
        devolve(env, &Value::from(l).to_string())
    }

    Java_com_estudio_yrrc_Motor_filmesNovo(env, pasta: JString<'l>) -> jstring = std::ptr::null_mut(); {
        let id = Filmes::em(texto(env, &pasta)?).novo_id();
        devolve(env, &id)
    }

    Java_com_estudio_yrrc_Motor_filmesLer(env, pasta: JString<'l>, id: JString<'l>) -> jstring = std::ptr::null_mut(); {
        let f = Filmes::em(texto(env, &pasta)?).abrir(&texto(env, &id)?)?;
        devolve(env, &json!({"nome": f.nome, "filme": f.filme}).to_string())
    }

    // capa: JPEG, ou vazio para manter a que havia
    Java_com_estudio_yrrc_Motor_filmesGuardar(env, pasta: JString<'l>, id: JString<'l>, nome: JString<'l>, json: JString<'l>, capa: JByteArray<'l>) -> () = (); {
        let (pasta, id, nome, json) = (texto(env, &pasta)?, texto(env, &id)?, texto(env, &nome)?, texto(env, &json)?);
        let f: Filme = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        let c = env.convert_byte_array(&capa).map_err(|e| e.to_string())?;
        Filmes::em(pasta).guardar(&id, &nome, &f, (!c.is_empty()).then_some(&c))
    }

    Java_com_estudio_yrrc_Motor_filmesTirar(env, pasta: JString<'l>, id: JString<'l>) -> () = (); {
        let p = texto(env, &pasta)?;
        Filmes::em(p).tirar(&texto(env, &id)?)
    }
}
