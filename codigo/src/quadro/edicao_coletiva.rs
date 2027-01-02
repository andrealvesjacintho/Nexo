//! A barra coletiva mostra só ações que se aplicam à seleção atual.
use super::*;
use crate::model::Ink;

#[derive(Clone, Copy, PartialEq)]
enum Tipo {
    Nota,
    Foto,
    Texto,
    Vetor,
    Traco,
    Pino,
    Misto,
}

fn tipo(i: &Image) -> Tipo {
    if i.asset != 0 {
        Tipo::Foto
    } else if let Some(t) = &i.text {
        if t.note == 0 { Tipo::Texto } else { Tipo::Nota }
    } else if i.shape.is_some() {
        Tipo::Vetor
    } else if i.drawing.is_some() {
        Tipo::Traco
    } else {
        Tipo::Pino
    }
}
fn tinta(i: &Image) -> Option<Ink> {
    if let Some(t) = &i.text {
        Some(if t.note != 0 || i.polaroid() {
            t.background
        } else {
            t.runs.first()?.style.ink
        })
    } else if let Some(f) = i.shape {
        Some(f.stroke)
    } else if let Some(d) = &i.drawing {
        Some(d.ink)
    } else if i.loose() {
        let p = i.pin.as_ref()?;
        Some(Ink {
            rgb: p.color,
            alpha: p.opacity,
        })
    } else {
        None
    }
}
#[derive(Clone, Copy)]
enum Acao {
    Trocar,
    Menos,
    Mais,
    Pinos,
    Cor,
}
struct Barra {
    b: BoxF,
    acoes: Vec<Acao>,
    tipo: Tipo,
    cor: Option<Ink>,
    mista: bool,
}
impl Barra {
    fn item(&self, p: Point) -> Option<(Acao, BoxF)> {
        if !inside(p, self.b) {
            return None;
        }
        let k = ((p.x as f32 - self.b.left) / 42.) as usize;
        Some((
            *self.acoes.get(k)?,
            rect(self.b.left + k as f32 * 42., self.b.top, 42., 40.),
        ))
    }
}
impl App {
    fn coletiva(&self) -> Option<Barra> {
        if self.selected.len() < 2
            || self.tool != Tool::Select
            || self.editing()
            || self.menu
            || self.popup != 0
            || self.gesture.is_some()
            || self.cropping()
            || self.focus
        {
            return None;
        }
        let mut itens = self
            .board()
            .images
            .iter()
            .filter(|i| self.selected.contains(&i.id) && !i.locked);
        let primeiro = itens.next()?;
        let mut comum = tipo(primeiro);
        let mut cor = tinta(primeiro);
        let mut mista = false;
        let mut pinos = primeiro.pin.is_some();
        for i in itens {
            if tipo(i) != comum {
                comum = Tipo::Misto;
            }
            if let Some(t) = tinta(i) {
                if let Some(c) = cor {
                    mista |= c != t;
                } else {
                    cor = Some(t);
                }
            }
            pinos |= i.pin.is_some();
        }
        if comum == Tipo::Vetor && !self.protected() {
            return None;
        }
        let mut acoes = Vec::with_capacity(4);
        if matches!(comum, Tipo::Foto | Tipo::Nota) {
            acoes.push(Acao::Trocar);
        }
        if matches!(comum, Tipo::Traco | Tipo::Texto) {
            acoes.extend([Acao::Menos, Acao::Mais]);
        }
        if pinos {
            acoes.push(Acao::Pinos);
        }
        if cor.is_some() {
            acoes.push(Acao::Cor);
        }
        if acoes.is_empty() {
            return None;
        }
        let b = self.bounds()?;
        let w = acoes.len() as f32 * 42.;
        let v = self.view();
        let x = ((b.left + b.right - w) * 0.5).clamp(8., (v.x as f32 - w - 8.).max(8.));
        let y = if b.bottom + 60. < v.y as f32 {
            b.bottom + 12.
        } else {
            b.top - 60.
        };
        Some(Barra {
            b: rect(x, y.clamp(72., (v.y as f32 - 48.).max(72.)), w, 40.),
            acoes,
            tipo: comum,
            cor,
            mista,
        })
    }
    pub(super) fn dica_coletiva(&self, p: Point) -> Option<(BoxF, &'static str)> {
        let barra = self.coletiva()?;
        let (acao, b) = barra.item(p)?;
        Some((
            b,
            match acao {
                Acao::Trocar if barra.tipo == Tipo::Foto => "Alternar Polaroid",
                Acao::Trocar => "Alternar nota e folha",
                Acao::Menos => "Diminuir",
                Acao::Mais => "Aumentar",
                Acao::Pinos => "Editar pinos da seleção",
                Acao::Cor => "Cor da seleção",
            },
        ))
    }
    pub(super) fn desenhar_coletiva(&self) {
        let Some(barra) = self.coletiva() else { return };
        let g = &self.graphics;
        g.panel(barra.b, self.settings.grain);
        for (n, a) in barra.acoes.iter().enumerate() {
            let x = barra.b.left + 21. + 42. * n as f32;
            let y = barra.b.top + 20.;
            let r = rect(x - 18., y - 17., 36., 34.);
            if !self.modal() && !self.busy() && inside(self.cursor, r) {
                g.round(r, 8., 0x292929, 0);
            }
            match a {
                Acao::Cor => {
                    if barra.mista
                        && let Some(roda) = self.color_disc()
                    {
                        g.bitmap(roda, rect(x - 10., y - 10., 20., 20.), 1.);
                    } else if let Some(c) = barra.cor {
                        g.dot(x, y, 10., 0x707070);
                        g.dot(x, y, 9., c.rgb);
                    }
                }
                Acao::Trocar => g.icon(x, y, 19, 0xffffff),
                Acao::Pinos => g.icon(x, y, 2, 0xffffff),
                Acao::Mais => g.icon(x, y, 7, 0xffffff),
                Acao::Menos => g.icon(x, y, 8, 0xffffff),
            }
        }
    }
    pub(super) fn clique_coletivo(&mut self, p: Point) -> bool {
        let Some(barra) = self.coletiva() else {
            return false;
        };
        let Some((a, b)) = barra.item(p) else {
            return false;
        };
        match a {
            Acao::Pinos => self.open_pins(p, false),
            Acao::Cor => self.open_picker(b, barra.cor.unwrap(), picker::Target::Coletivo),
            _ => {
                let antes = self.board().clone();
                let delta = if matches!(a, Acao::Mais) { 1 } else { -1 };
                let mut textos = vec![];
                for i in &mut self.editor.board.images {
                    if i.locked || !self.selected.contains(&i.id) {
                        continue;
                    }
                    match barra.tipo {
                        Tipo::Nota => {
                            let t = Arc::make_mut(i.text.as_mut().unwrap());
                            notes::trocar_nota(t);
                            notes::proporcao(&mut i.size, t.note);
                        }
                        Tipo::Foto => notes::trocar_foto(i),
                        Tipo::Traco => {
                            let d = Arc::make_mut(i.drawing.as_mut().unwrap());
                            let base = i.size.x.min(i.size.y);
                            d.width = ((d.width * base + delta as f64).max(0.25) / base).min(1.);
                        }
                        Tipo::Texto => {
                            for run in &mut Arc::make_mut(i.text.as_mut().unwrap()).runs {
                                run.style.size =
                                    (run.style.size as i32 + delta).clamp(1, 2048) as u16;
                            }
                            textos.push(i.id);
                        }
                        _ => (),
                    }
                }
                for id in textos {
                    self.fit_text(id);
                }
                self.commit(antes, Assets::new());
            }
        }
        true
    }
    // Altera apenas os canais tocados. Pinos anexos têm controle independente.
    pub(super) fn colorir_selecao(&mut self, c: Ink, canais: (bool, bool)) {
        let mudar = |v: &mut Ink| {
            if canais.0 {
                v.rgb = c.rgb;
            }
            if canais.1 {
                v.alpha = c.alpha;
            }
        };
        for i in &mut self.editor.board.images {
            if i.locked || !self.selected.contains(&i.id) {
                continue;
            }
            let foto = i.polaroid();
            if let Some(t) = &mut i.text {
                let t = Arc::make_mut(t);
                if foto || t.note != 0 {
                    mudar(&mut t.background);
                } else {
                    for run in &mut t.runs {
                        mudar(&mut run.style.ink);
                    }
                }
            } else if let Some(f) = &mut i.shape {
                mudar(&mut f.stroke);
            } else if let Some(d) = &mut i.drawing {
                mudar(&mut Arc::make_mut(d).ink);
            } else if i.loose()
                && let Some(p) = &mut i.pin
            {
                if canais.0 {
                    p.color = c.rgb;
                }
                if canais.1 {
                    p.opacity = c.alpha;
                }
            }
        }
    }
}
