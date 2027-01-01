//! Exporta a mistura num arquivo.
use crate::acervo::{Acervo, Progresso, Quadro};
use crate::efeitos::TipoEfeito;
use crate::mesa::Mesa;
use crate::mistura::Mistura;
use crate::{Resultado, TAXA};
use craft_audio::{BitDepth, EncodeFormat, EncodeOptions, FileEncoder};
use craft_audio_dsp::{LoudnessMeter, create_effect};
use serde::{Deserialize, Serialize};
use std::io::{Seek, Write};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatoSom {
    Mp3,
    M4a,
    Wav,
    Flac,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Exportar {
    pub formato: FormatoSom,
    /// Quilobits por segundo no MP3 e no M4A; bits por amostra no WAV e no FLAC.
    pub qualidade: u32,
    /// Volume final em LUFS, ou nada para deixar como está.
    #[serde(default)]
    pub volume: Option<f32>,
}

impl FormatoSom {
    pub fn extensao(self) -> &'static str {
        match self {
            FormatoSom::Mp3 => "mp3",
            FormatoSom::M4a => "m4a",
            FormatoSom::Wav => "wav",
            FormatoSom::Flac => "flac",
        }
    }

    pub fn qualidades(self) -> &'static [u32] {
        match self {
            FormatoSom::Mp3 => &[128, 192, 320],
            FormatoSom::M4a => &[128, 192, 256],
            _ => &[16, 24],
        }
    }
}

impl Exportar {
    /// Tamanho esperado em bytes. No FLAC é só uma ideia: depende do som.
    pub fn tamanho(&self, quadros: i64) -> u64 {
        let s = quadros as f64 / TAXA as f64;
        let bits = match self.formato {
            FormatoSom::Wav => (TAXA * 2 * self.qualidade) as f64,
            FormatoSom::Flac => (TAXA * 2 * self.qualidade) as f64 * 0.6,
            _ => self.qualidade as f64 * 1000.0,
        };
        (s * bits / 8.0) as u64
    }
}

/// Até onde vai o som: com reverb ou eco, um pouco além do último pedaço.
pub(crate) fn fim(m: &Mesa) -> i64 {
    let d = m.duracao();
    let sobra = |e: &crate::efeitos::Efeito| match e.tipo {
        _ if !e.ligado => 0.0,
        TipoEfeito::Sala => e.valor("duracao"),
        TipoEfeito::Eco => (e.valor("intervalo") / 1000.0) * 6.0 * (1.0 + e.valor("repete") / 30.0),
        _ => 0.0,
    };
    let s = m.faixas.iter().filter(|f| m.toca(f) && f.pedacos.last().is_some_and(|p| p.fim() + TAXA as i64 > d)).flat_map(|f| &f.efeitos).map(sobra).fold(0f32, f32::max);
    d + (s.min(8.0) * TAXA as f32) as i64
}

const BLOCO: usize = 16_384;

/// Volume percebido da mistura inteira, em LUFS.
pub fn medir(a: &Arc<Acervo>, m: &Mesa, p: &Progresso, passos: u64) -> Resultado<f64> {
    let fim = fim(m);
    let mut mis = Mistura::nova(a.clone(), 0, false);
    let mut med = LoudnessMeter::new(TAXA as f64, 2);
    let mut b = vec![[0f32; 2]; BLOCO];
    loop {
        let n = mis.ate(m, fim, &mut b);
        if n == 0 {
            return Ok(med.integrated());
        }
        let c: [Vec<f32>; 2] = [0, 1].map(|c| b[..n].iter().map(|q| q[c]).collect());
        med.process(&[&c[0], &c[1]]);
        p.em(mis.t as u64, fim as u64 * passos)?;
    }
}

pub fn exportar<W: Write + Seek>(a: &Arc<Acervo>, m: &Mesa, x: &Exportar, para: W, p: &Progresso) -> Resultado<W> {
    let fim = fim(m);
    if fim == 0 {
        return Err("Não há som para exportar".into());
    }
    // a primeira passada mede, a segunda grava
    let (ganho, passos) = match x.volume {
        Some(alvo) => {
            let v = medir(a, m, p, 2)?;
            (if v.is_finite() { 10f32.powf(((alvo as f64 - v).clamp(-40.0, 40.0) / 20.0) as f32) } else { 1.0 }, 2)
        }
        None => (1.0, 1),
    };
    let formato = match x.formato {
        FormatoSom::Mp3 => EncodeFormat::Mp3,
        FormatoSom::M4a => EncodeFormat::Aac,
        FormatoSom::Wav => EncodeFormat::Wav,
        FormatoSom::Flac => EncodeFormat::Flac,
    };
    let mut o = EncodeOptions::new(formato);
    match x.formato {
        FormatoSom::Mp3 | FormatoSom::M4a => o = o.with_bitrate(x.qualidade * 1000),
        _ if x.qualidade <= 16 => o = o.with_bit_depth(BitDepth::Int16).with_dither(true),
        _ => o = o.with_bit_depth(BitDepth::Int24),
    }
    let ruim = |e: craft_audio::AudioError| match e {
        craft_audio::AudioError::Io(e) if e.kind() == std::io::ErrorKind::StorageFull => "Faltou espaço no aparelho".to_string(),
        e => format!("Não deu para exportar: {e}"),
    };
    let mut enc = FileEncoder::new(para, &o, TAXA, 2).map_err(ruim)?;
    // com o volume mudado, o limitador vem depois dele: segura os picos em −1 dB
    let mut limite = (ganho != 1.0).then(|| create_effect("limiter", TAXA as f32, 2)).flatten();
    if let Some(l) = &mut limite {
        l.set_param("ceiling", -1.0);
        l.reset();
    }
    let mut pular = limite.as_ref().map_or(0, |l| l.latency());
    let mut falta = fim;
    let mut mis = Mistura::nova(a.clone(), 0, limite.is_none());
    let mut b: Vec<Quadro> = vec![[0f32; 2]; BLOCO];
    while falta > 0 {
        // passado o fim, o silêncio empurra para fora o que o limitador ainda guarda
        mis.ate(m, fim, &mut b);
        let mut c: [Vec<f32>; 2] = [0, 1].map(|c| b.iter().map(|q| q[c] * ganho).collect());
        let [e, d] = &mut c;
        if let Some(l) = &mut limite {
            l.process(&mut [e, d]);
        }
        let fora = pular.min(BLOCO);
        pular -= fora;
        let n = (BLOCO - fora).min(falta as usize);
        enc.write(&[&e[fora..fora + n], &d[fora..fora + n]], n).map_err(ruim)?;
        falta -= n as i64;
        p.em((fim * (passos - 1) + fim - falta) as u64, (fim * passos) as u64)?;
    }
    enc.finish().map_err(ruim)
}
