use crate::pro::{Comando, MODELOS, Mascara, Texto, TipoMascara, Traco};
use crate::{Ajustes, Apagado, Foto, Marca, ModoApagar, Resultado, Vista, recorte};
use lightcraft_develop::SegMask;
use std::sync::Arc;

/// Uma foto em edição: os ajustes de agora e o caminho para desfazer.
pub struct Sessao {
    pub foto: Arc<Foto>,
    pub ajustes: Ajustes,
    historico: Vec<Ajustes>,
    posicao: usize,
    /// A máscara aberta na tela.
    mascara: Option<usize>,
    /// Como a máscara aberta aparece: 0 não aparece.
    pub mostrar: u8,
}

impl Sessao {
    pub fn nova(foto: Foto) -> Sessao {
        Sessao::com(foto, Ajustes::default())
    }

    /// Continua uma edição guardada.
    pub fn com(foto: Foto, ajustes: Ajustes) -> Sessao {
        Sessao { foto: Arc::new(foto), historico: vec![ajustes.clone()], ajustes, posicao: 0, mascara: None, mostrar: 1 }
    }

    /// Muda um controle na hora, sem criar passo de desfazer: chame [`Self::confirmar`] ao soltar.
    pub fn definir(&mut self, chave: &str, v: f64) -> bool {
        if chave == "angulo" {
            let (w, h) = self.foto.tamanho();
            self.ajustes.endireitar(v, w, h);
            return true;
        }
        if chave == "p_auto" {
            self.ajustes.perspectiva = self.foto.perspectiva(&self.ajustes, v);
        }
        // "m:" fala da máscara aberta
        if let Some(k) = chave.strip_prefix("m:") {
            return self.mascara_aberta().is_some_and(|m| m.definir(k, v));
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

    pub fn mascara(&self) -> Option<usize> {
        self.mascara.filter(|i| *i < self.ajustes.mascaras.len())
    }

    fn mascara_aberta(&mut self) -> Option<&mut Mascara> {
        let i = self.mascara()?;
        self.ajustes.mascaras.get_mut(i)
    }

    pub fn marca(&self) -> Option<Marca> {
        self.mascara().filter(|_| self.mostrar > 0).map(|mascara| Marca { mascara, modo: self.mostrar })
    }

    /// As alças da máscara aberta, de 0 a 1 na prévia sem moldura. Linear: começo e fim. Radial: centro e a ponta de cada raio.
    pub fn pegas(&self) -> Vec<[f64; 2]> {
        let Some(m) = self.mascara().map(|i| &self.ajustes.mascaras[i]) else { return Vec::new() };
        let na = |p| self.foto.na_previa(&self.ajustes, Vista::SemMoldura, p);
        let (w, h) = self.foto.tamanho();
        let l = w.max(h);
        match m.tipo {
            TipoMascara::Linear => m.pontos.map(na).to_vec(),
            TipoMascara::Radial => {
                let ([cx, cy], [rx, ry, g]) = (m.pontos[0], m.raios);
                let (s, c) = g.to_radians().sin_cos();
                vec![na([cx, cy]), na([cx + rx * c * l / w, cy + rx * s * l / h]), na([cx - ry * s * l / w, cy + ry * c * l / h])]
            }
            _ => Vec::new(),
        }
    }

    /// A parte demorada de um pedido, que não mexe na sessão: pode rodar enquanto a tela continua viva.
    pub fn procurar(foto: &Foto, a: &Ajustes, c: &Comando) -> Resultado<Option<SegMask>> {
        let achou = |s: Option<SegMask>, falta: &str| s.map(Some).ok_or_else(|| falta.to_string());
        match c {
            Comando::MascaraNova { tipo: TipoMascara::Assunto | TipoMascara::Fundo } => achou(recorte::assunto(foto), "Não achei um assunto claro nesta foto. Use Objeto ou Pincel."),
            Comando::MascaraNova { tipo: TipoMascara::Ceu } => achou(recorte::ceu(foto), "Não achei céu nesta foto"),
            Comando::MascaraNova { tipo: TipoMascara::Pele } => achou(recorte::pele(foto), "Não achei pele nesta foto"),
            Comando::MascaraVolta { pontos } => {
                let p: Vec<[f64; 2]> = pontos.iter().map(|p| foto.ponto(a, Vista::SemMoldura, p[0], p[1])).collect();
                achou(recorte::objeto(foto, &p), "Desenhe uma volta maior em torno do objeto")
            }
            _ => Ok(None),
        }
    }

    /// Procura nesta foto o assunto, o céu e a pele que o preset pede. O que não existe aqui fica de fora.
    pub fn preparar_preset(foto: &Foto, mut p: Ajustes) -> Ajustes {
        for m in p.mascaras.iter_mut().filter(|m| m.tipo.procura()) {
            m.achado = Self::procurar(foto, &Ajustes::default(), &Comando::MascaraNova { tipo: m.tipo }).ok().flatten();
        }
        let donas: Vec<bool> = (0..p.mascaras.len()).map(|i| p.mascaras[crate::pro::dona(&p.mascaras, i)].cheia()).collect();
        let mut i = donas.iter();
        p.mascaras.retain(|m| i.next() == Some(&true) && m.cheia());
        p
    }

    /// Troca os ajustes pelos do preset, já preparado. O corte, o giro, a perspectiva e os trechos apagados ficam.
    pub fn aplicar_preset(&mut self, p: Ajustes) {
        let a = &mut self.ajustes;
        let mut novo = Ajustes { giro: a.giro, espelho: a.espelho, proporcao: a.proporcao, corte: a.corte, apagados: std::mem::take(&mut a.apagados), perspectiva: a.perspectiva, ..p };
        for k in ["p_auto", "p_vertical", "p_horizontal", "espelho_v"] {
            if let Some(v) = a.pro.get(k) {
                novo.pro.insert(k.into(), *v);
            }
        }
        *a = novo;
        self.mascara = None;
        self.confirmar();
    }

    /// Faz o pedido e guarda o passo, menos nas alças, que mexem enquanto o dedo arrasta. `achado` vem de [`Self::procurar`].
    pub fn fazer(&mut self, c: Comando, achado: Option<SegMask>) -> Resultado<()> {
        match c {
            Comando::MascaraNova { tipo } => {
                let mut m = Mascara::nova(tipo);
                m.achado = achado;
                let p = |x, y| self.foto.ponto(&self.ajustes, Vista::SemMoldura, x, y);
                m.pontos = if tipo == TipoMascara::Radial { [p(0.5, 0.5), p(0.5, 0.5)] } else { [p(0.5, 0.15), p(0.5, 0.55)] };
                let e = self.foto.escala(&self.ajustes, Vista::SemMoldura);
                m.raios = [0.22 * e, 0.22 * e, 0.0];
                self.ajustes.mascaras.push(m);
                self.mascara = Some(self.ajustes.mascaras.len() - 1);
                self.mostrar = self.mostrar.max(1);
            }
            Comando::MascaraEscolher { i } => {
                self.mascara = i;
                return Ok(());
            }
            Comando::MascaraTirar { i } => {
                if i < self.ajustes.mascaras.len() {
                    self.ajustes.mascaras.remove(i);
                    self.mascara = None;
                }
            }
            Comando::MascaraVer { i } => {
                if let Some(m) = self.ajustes.mascaras.get_mut(i) {
                    m.visivel = !m.visivel;
                }
            }
            Comando::MascaraMostrar { modo } => {
                self.mostrar = modo.min(3);
                return Ok(());
            }
            Comando::MascaraTraco { pontos, raio, apaga } => {
                let pontos: Vec<[f64; 2]> = pontos.iter().map(|p| self.foto.ponto(&self.ajustes, Vista::SemMoldura, p[0], p[1])).collect();
                let raio = (raio * self.foto.escala(&self.ajustes, Vista::SemMoldura)).clamp(0.001, 0.5);
                if let Some(m) = self.mascara_aberta().filter(|_| !pontos.is_empty()) {
                    let v = |k| m.valor(k).unwrap_or(0.0);
                    let t = Traco { pontos, raio, suave: v("p_suave"), fluxo: v("p_fluxo"), apaga };
                    m.tracos.push(t);
                }
            }
            Comando::MascaraPega { i, x, y } => {
                let p = self.foto.ponto(&self.ajustes, Vista::SemMoldura, x, y);
                let (w, h) = self.foto.tamanho();
                let l = w.max(h);
                if let Some(m) = self.mascara_aberta() {
                    match m.tipo {
                        TipoMascara::Linear => m.pontos[i.min(1)] = p,
                        TipoMascara::Radial if i == 0 => m.pontos[0] = p,
                        TipoMascara::Radial => {
                            let (dx, dy) = ((p[0] - m.pontos[0][0]) * w / l, (p[1] - m.pontos[0][1]) * h / l);
                            m.raios[i.min(2) - 1] = dx.hypot(dy).max(0.01);
                            m.raios[2] = dy.atan2(dx).to_degrees() - if i == 1 { 0.0 } else { 90.0 };
                        }
                        _ => {}
                    }
                }
                return Ok(());
            }
            Comando::MascaraVolta { .. } => {
                if let Some(m) = self.mascara_aberta() {
                    m.achado = achado;
                }
            }
            Comando::MascaraCor { x, y } => {
                let cor = self.foto.cor_em(&self.ajustes, x, y).ok_or("Toque dentro da foto")?;
                if let Some(m) = self.mascara_aberta() {
                    // cada toque soma uma cor, até seis
                    if m.cores.len() >= 6 {
                        m.cores.remove(0);
                    }
                    m.cores.push(cor);
                }
            }
            Comando::Curva { canal, pontos } => {
                let c = self.ajustes.curvas.get_mut(canal).ok_or("Canal desconhecido")?;
                let mut p: Vec<[f64; 2]> = pontos.into_iter().filter(|p| p[0].is_finite() && p[1].is_finite()).map(|p| p.map(|v| v.clamp(0.0, 1.0))).collect();
                p.sort_by(|a, b| a[0].total_cmp(&b[0]));
                // reta de ponta a ponta é a mesma coisa que não ter curva
                *c = if p == [[0.0, 0.0], [1.0, 1.0]] { Vec::new() } else { p };
                return Ok(());
            }
            Comando::Neutro { x, y } => {
                let [t, m] = self.foto.neutro(&self.ajustes, x, y).ok_or("Esse ponto é escuro demais para medir a cor")?;
                (self.ajustes.temperatura, self.ajustes.matiz) = (t, m);
            }
            Comando::Nivelar => {
                let g = self.foto.nivel(&self.ajustes).ok_or("Não achei um horizonte nem linhas retas nesta foto")?;
                self.definir("angulo", g);
            }
            Comando::Sortear => {
                let n = self.ajustes.valor("acaso").unwrap_or(0.0);
                self.ajustes.definir("acaso", (n + 1.0) % 9999.0);
            }
            Comando::Modelo { i } => {
                let (nome, valores) = MODELOS.get(i).ok_or("Modelo desconhecido")?;
                for k in ["m_tipo", "m_formato", "m_largura", "m_data"] {
                    self.ajustes.pro.remove(k);
                }
                valores.iter().for_each(|(k, v)| {
                    self.ajustes.definir(k, *v);
                });
                let t = |texto: &str, x, y, tamanho, cor, fonte| Texto { texto: texto.into(), x, y, tamanho, cor, fonte };
                self.ajustes.textos = match *nome {
                    "Capa" => vec![t("TÍTULO", 0.5, 0.11, 0.17, 0xFFFFFF, 1), t("edição especial", 0.5, 0.94, 0.04, 0xFFFFFF, 0)],
                    "Ingresso" => vec![t("ENTRADA", 0.66, 0.92, 0.055, 0x3A342C, 2)],
                    "Instantânea" => vec![t("um dia bom", 0.5, 0.92, 0.055, 0x3A3A3A, 1)],
                    _ => Vec::new(),
                };
            }
            Comando::TextoNovo { texto } => {
                self.ajustes.textos.push(Texto { texto: limpo(&texto), x: 0.5, y: 0.5, tamanho: 0.09, cor: 0xFFFFFF, fonte: 0 });
            }
            Comando::TextoMudar { i, texto } => {
                if let Some(t) = self.ajustes.textos.get_mut(i) {
                    let ok = |v: f64, a: f64, b: f64, antes: f64| if v.is_finite() { v.clamp(a, b) } else { antes };
                    *t = Texto { texto: limpo(&texto.texto), x: ok(texto.x, 0.0, 1.0, t.x), y: ok(texto.y, 0.0, 1.0, t.y), tamanho: ok(texto.tamanho, 0.01, 0.6, t.tamanho), ..texto };
                }
                return Ok(());
            }
            Comando::TextoTirar { i } => {
                if i < self.ajustes.textos.len() {
                    self.ajustes.textos.remove(i);
                }
            }
        }
        self.confirmar();
        Ok(())
    }

    pub fn guardar(&self) -> String {
        serde_json::to_string(&self.ajustes).unwrap_or_default()
    }

    pub fn ler(texto: &str) -> Resultado<Ajustes> {
        serde_json::from_str(texto).map_err(|e| format!("Edição guardada com problema: {e}"))
    }
}

/// Texto curto, sem caracteres de controle além da quebra de linha.
fn limpo(t: &str) -> String {
    t.chars().filter(|c| *c == '\n' || !c.is_control()).take(200).collect()
}
