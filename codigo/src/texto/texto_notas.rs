//! Notas usam o documento de texto existente e um bitmap procedural compartilhado.
use super::*;
use crate::{model::Ink, rich::RichText};
pub(super) const PALETTE: [u32; 12] = [
    0xffed91, 0xffafc5, 0xb7eda4, 0x9edaff, 0xffbb79, 0xccaaff, 0xffffff, 0xffdbe5, 0xdaf6cc,
    0xd4ebff, 0xffdfbf, 0xeadcff,
];
// Gera uma superfície por estilo e cor. Os furos têm alfa zero inclusive nas pontas rasgadas.
fn paper(base: u32) -> crate::media::Pixels {
    let mut bytes = Vec::with_capacity(384 * 480 * 4);
    let mut seed = 42u32;
    for y in 0..480i32 {
        for x in 0..384i32 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (seed >> 24) as f32 / 255.;
            let dy = (y % 32 - 16).abs();
            if (x - 15).pow(2) + dy * dy < 48
                || (x < 15 && dy <= 1 + (noise * 3.) as i32)
                || x < (noise * 4.) as i32
            {
                bytes.extend([0; 4]);
                continue;
            }
            let shade = noise * 0.023;
            for shift in [0, 8, 16] {
                let b = ((base >> shift) & 255) as f32;
                bytes.push((b * (1. - shade)).round() as u8);
            }
            bytes.push(255);
        }
    }
    crate::media::Pixels {
        bytes,
        w: 384,
        h: 480,
        original: Point::new(384., 480.),
    }
}
// Mantém dimensões personalizadas e alterna somente os tamanhos padrão.
pub(super) fn proporcao(size: &mut Point, kind: u8) {
    if kind != 0 && size.x == 220. && (size.y == 220. || size.y == 275.) {
        size.y = if kind == 3 { 275. } else { 220. };
    }
}
impl App {
    // Cria nota quadrada com fundo amarelo claro e texto escuro, e abre o editor.
    pub(super) fn create_note(&mut self, p: Point) {
        self.finish_edit();
        self.cancel_gesture();
        self.tool = Tool::Select;
        let before = self.board().clone();
        let mut r = RichText::new("");
        r.note = 1;
        r.background = Ink {
            rgb: PALETTE[0],
            alpha: 1.,
        };
        r.runs[0].style.ink.rgb = 0x292524;
        let id = self.editor.board.add_text(self.world(p), r);
        self.editor.board.image_mut(id).unwrap().size = Point::new(220., 220.);
        self.begin_edit(id);
        self.writing.as_mut().unwrap().before = before;
        self.persist(Assets::new());
    }
    // Aplica o estilo da nota como uma edição reversível.
    pub(super) fn change_note(&mut self, f: impl FnOnce(&mut RichText)) {
        if self.writing.is_some() {
            self.update_box(f);
            return;
        }
        let before = self.board().clone();
        if let Some(Selection::Image(id)) = self.selection
            && let Some(r) = self
                .editor
                .board
                .image_mut(id)
                .and_then(|i| i.text.as_mut())
        {
            f(Arc::make_mut(r));
            let kind = r.note;
            proporcao(&mut self.editor.board.image_mut(id).unwrap().size, kind);
            self.commit(before, Assets::new());
        }
    }
    // Desenha a superfície da nota antes do texto, com sombra e textura opcionais.
    pub(super) fn draw_note_paper(&self, t: &RichText, r: BoxF, frame: Frame) {
        let g = &self.graphics;
        let mut c = rgb(t.background.rgb);
        c.a = t.background.alpha;
        let z = (self.camera.zoom / self.ui_scale) as f32;
        if t.note == 3 {
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            // A sombra fica recuada em relação aos furos.
            for n in 1..=8 {
                let d = n as f32 * z;
                // A luz continua vindo de cima mesmo quando a folha gira.
                let delta = frame.undo(Point::new(0.05, 0.85)) * d as f64;
                let inset = w * 0.065;
                g.fill(
                    rect(
                        r.left + inset - d * 0.5 + delta.x as f32,
                        r.top - d * 0.25 + delta.y as f32,
                        w - inset + d,
                        h + d * 0.5,
                    ),
                    color(0., 0., 0., 0.035 * c.a),
                );
            }
            let mut cache = self.paper.borrow_mut();
            let key = (t.note, t.background.rgb);
            if !cache.contains_key(&key) && cache.len() >= 48 {
                let old = *cache.keys().next().unwrap();
                cache.remove(&old);
            }
            if let Some(p) = cache.get(&key) {
                g.bitmap(p, r, c.a);
            } else if let Ok(p) = g.upload(&paper(key.1)) {
                g.bitmap(&p, r, c.a);
                cache.insert(key, p);
            }
            if t.note == 3 {
                let mut y = r.top + 38. * z;
                let x = r.left + 34. * z;
                if x < r.right {
                    g.line(
                        Point::new(x as _, r.top as _),
                        Point::new(x as _, r.bottom as _),
                        color(0.93, 0.28, 0.34, 0.58 * c.a),
                        z,
                    );
                }
                let step = 30. * z;
                // Limita a pauta pela projeção da janela no eixo vertical do papel.
                let half = self.view() / 2.;
                let center = frame.unproject(half).y as f32;
                let extent = (half.x * frame.sin.abs() + half.y * frame.cos.abs()) as f32;
                y += (((center - extent - y) / step).ceil().max(0.)) * step;
                while y < r.bottom.min(center + extent) {
                    g.line(
                        Point::new((r.left + w * 0.065) as _, y as _),
                        Point::new(r.right as _, y as _),
                        color(0.18, 0.56, 0.88, 0.45 * c.a),
                        z,
                    );
                    if y + step == y {
                        break;
                    }
                    y += step;
                }
            }
        } else {
            use windows::Win32::Graphics::Direct2D::D2D1_ROUNDED_RECT;
            unsafe {
                g.brush.SetColor(&c);
                g.context.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r,
                        radiusX: 5. * z,
                        radiusY: 5. * z,
                    },
                    &g.brush,
                );
            }
        }
    }
    // Localiza a nota selecionada e a segunda barra contextual abaixo dos controles de Nexo.
    fn note_bar(&self) -> Option<(BoxF, &RichText)> {
        if self.gesture.is_some() {
            return None;
        }
        let Selection::Image(id) = self.selection? else {
            return None;
        };
        let i = self.board().image(id)?;
        let t = i.text.as_deref()?;
        if i.locked || t.note == 0 || self.selected.len() != 1 {
            return None;
        }
        let (p, s) = self.controls_bounds(i);
        let v = self.view();
        let x = (p.x + s.x / 2. - 48.).clamp(8., (v.x - 104.).max(8.));
        let y = if p.y + s.y + 104. < v.y {
            p.y + s.y + 60.
        } else {
            (p.y - 50.).clamp(70., (v.y - 60.).max(70.))
        };
        Some((rect(x as f32, y as f32, 96., 38.), t))
    }
    // Exibe os dois estilos, a grade de cores e o seletor reutilizável.
    pub(super) fn draw_note_bar(&self) {
        let Some((r, t)) = self.note_bar() else {
            return;
        };
        let g = &self.graphics;
        let x = r.left;
        let y = r.top;
        g.panel(r, self.settings.grain);
        g.divider(x + 48., y, 38.);
        g.icon(x + 24., y + 19., 19, 0xffffff);
        g.dot(x + 72., y + 19., 9., t.background.rgb);
    }
    // Troca estilo com um clique, abre paleta ou aplica a cor personalizada.
    pub(super) fn note_click(&mut self, p: Point) -> bool {
        let Some((r, t)) = self.note_bar() else {
            return false;
        };
        let ink = t.background;
        let x = r.left;
        if !inside(p, r) {
            return false;
        }
        if p.x < x as f64 + 48. {
            self.change_note(|t| {
                t.note = if t.note == 1 { 3 } else { 1 };
                if t.note == 3 {
                    t.background.rgb = 0xffffff;
                } else if t.note == 1 && t.background.rgb == 0xffffff {
                    t.background.rgb = PALETTE[0];
                }
            });
        } else {
            self.open_picker(r, ink, picker::Target::Note);
        }
        true
    }
}
