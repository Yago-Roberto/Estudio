use crate::{Ajustes, Apagado, Foto, ModoApagar, Resultado, Vista};
use std::sync::Arc;

/// Uma foto em edição: os ajustes de agora e o caminho para desfazer.
pub struct Sessao {
    pub foto: Arc<Foto>,
    pub ajustes: Ajustes,
    historico: Vec<Ajustes>,
    posicao: usize,
}

impl Sessao {
    pub fn nova(foto: Foto) -> Sessao {
        Sessao::com(foto, Ajustes::default())
    }

    /// Continua uma edição guardada.
    pub fn com(foto: Foto, ajustes: Ajustes) -> Sessao {
        Sessao { foto: Arc::new(foto), historico: vec![ajustes.clone()], ajustes, posicao: 0 }
    }

    /// Muda um controle na hora, sem criar passo de desfazer: chame [`Self::confirmar`] ao soltar.
    pub fn definir(&mut self, chave: &str, v: f64) -> bool {
        if chave == "angulo" {
            let (w, h) = self.foto.tamanho();
            self.ajustes.endireitar(v, w, h);
            return true;
        }
        self.ajustes.definir(chave, v)
    }

    pub fn confirmar(&mut self) {
        if self.ajustes != self.historico[self.posicao] {
            self.historico.truncate(self.posicao + 1);
            self.historico.push(self.ajustes.clone());
            self.posicao += 1;
        }
    }

    pub fn pode_desfazer(&self) -> bool {
        self.posicao > 0
    }

    pub fn pode_refazer(&self) -> bool {
        self.posicao + 1 < self.historico.len()
    }

    pub fn desfazer(&mut self) {
        self.confirmar();
        if self.pode_desfazer() {
            self.posicao -= 1;
            self.ajustes = self.historico[self.posicao].clone();
        }
    }

    pub fn refazer(&mut self) {
        if self.ajustes == self.historico[self.posicao] && self.pode_refazer() {
            self.posicao += 1;
            self.ajustes = self.historico[self.posicao].clone();
        }
    }

    pub fn escolher_look(&mut self, i: usize) {
        if i < crate::LOOKS.len() {
            self.ajustes.look = i;
            self.confirmar();
        }
    }

    pub fn girar(&mut self) {
        let (w, h) = self.foto.tamanho();
        self.ajustes.girar(w, h);
        self.confirmar();
    }

    pub fn espelhar(&mut self) {
        self.ajustes.espelho = !self.ajustes.espelho;
        self.confirmar();
    }

    pub fn proporcao(&mut self, i: usize) {
        let (w, h) = self.foto.tamanho();
        self.ajustes.definir_proporcao(i, w, h);
        self.confirmar();
    }

    pub fn mover_corte(&mut self, dx: f64, dy: f64, zoom: f64) {
        let (w, h) = self.foto.tamanho();
        self.ajustes.mover_corte(dx, dy, zoom, w, h);
    }

    pub fn puxar_corte(&mut self, p: [f64; 4]) {
        self.ajustes.puxar_corte(p);
        self.confirmar();
    }

    /// Volta a foto ao que era. Dá para desfazer.
    pub fn reverter(&mut self) {
        self.ajustes = Ajustes::default();
        self.confirmar();
    }

    /// Apaga o que foi marcado. Pontos de 0 a 1 na prévia `vista`; `raio` é fração do lado maior da prévia.
    pub fn apagar(&mut self, modo: ModoApagar, vista: Vista, pontos: &[[f64; 2]], raio: f64) -> bool {
        let (w, h) = self.foto.tamanho();
        let na_foto: Vec<[f64; 2]> = pontos.iter().map(|p| self.foto.ponto(&self.ajustes, vista, p[0], p[1])).collect();
        match Apagado::novo(modo, &na_foto, raio * self.foto.escala(&self.ajustes, vista), w, h) {
            Some(a) => {
                self.ajustes.apagados.push(a);
                self.confirmar();
                true
            }
            None => false,
        }
    }

    pub fn guardar(&self) -> String {
        serde_json::to_string(&self.ajustes).unwrap_or_default()
    }

    pub fn ler(texto: &str) -> Resultado<Ajustes> {
        serde_json::from_str(texto).map_err(|e| format!("Edição guardada com problema: {e}"))
    }
}
