//! O que o Kotlin chama (classe `com.estudio.yrrc.Motor`). Cada foto aberta tem um número; o desenho
//! da prévia usa uma cópia dos ajustes, então a tela pode mexer nos controles enquanto ela é feita.
use jni::JNIEnv;
use jni::objects::{JByteArray, JClass, JDoubleArray, JString};
use jni::sys::{jboolean, jbyteArray, jdouble, jint, jlong, jstring};
use nucleo::{Ajustes, CONTROLES, Formato, Foto, Grupo, LOOKS, ModoApagar, PROPORCOES, Previa, Resultado, Sessao, Vista};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

type Aberta = Arc<Mutex<Sessao>>;
static FOTOS: LazyLock<Mutex<HashMap<i64, Aberta>>> = LazyLock::new(Mutex::default);
static NUMERO: AtomicI64 = AtomicI64::new(1);

fn trava<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn sessao(n: jlong) -> Resultado<Aberta> {
    trava(&FOTOS).get(&n).cloned().ok_or_else(|| "A foto foi fechada".into())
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

ponte! {
    // os controles, looks e proporções que existem, para o Kotlin não repetir as listas
    Java_com_estudio_yrrc_Motor_catalogo(env) -> jstring = std::ptr::null_mut(); {
        let grupo = |g| match g { Grupo::Luz => "Luz", Grupo::Cor => "Cor", Grupo::Detalhes => "Detalhes" };
        let c: Vec<Value> = CONTROLES.iter().map(|c| json!({"chave": c.chave, "nome": c.nome, "grupo": grupo(c.grupo), "min": c.min})).collect();
        let l: Vec<&str> = LOOKS.iter().map(|l| l.0).collect();
        let p: Vec<Value> = PROPORCOES.iter().map(|p| json!({"nome": p.0, "razao": p.1})).collect();
        devolve(env, &json!({"controles": c, "looks": l, "proporcoes": p}).to_string())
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

    Java_com_estudio_yrrc_Motor_previa(env, n: jlong, v: jint, w: jint, h: jint, rascunho: jboolean) -> jbyteArray = std::ptr::null_mut(); {
        let s = sessao(n)?;
        let (foto, a) = { let s = trava(&s); (s.foto.clone(), s.ajustes.clone()) };
        let p = foto.previa(&a, vista(v), w.max(1) as usize, h.max(1) as usize, rascunho != 0);
        let mut b = Vec::with_capacity(8 + p.pixels.len() * 4);
        pixels(&p, &mut b);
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
        let valores: serde_json::Map<String, Value> = CONTROLES.iter().map(|c| c.chave).chain(["look_forca", "angulo"]).map(|c| (c.to_string(), json!(a.valor(c)))).collect();
        let (w, h) = s.foto.tamanho_final(a);
        let e = json!({"valores": valores, "look": a.look, "proporcao": a.proporcao, "apagados": a.apagados.len(), "desfaz": s.pode_desfazer(), "refaz": s.pode_refazer(),
            "mudou": *a != Ajustes::default(), "largura": w, "altura": h, "original": [s.foto.largura, s.foto.altura], "ajustes": s.guardar()});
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
}
