//! Notas usam o documento de texto existente e um bitmap procedural compartilhado.
use super::*;
use crate::{model::Ink, rich::RichText};
pub(super) const PALETTE: [u32; 12] = [
    0xffed91, 0xffafc5, 0xb7eda4, 0x9edaff, 0xffbb79, 0xccaaff, 0xffffff, 0xffdbe5, 0xdaf6cc,
    0xd4ebff, 0xffdfbf, 0xeadcff,
];
// A textura conserva só o grão. O contorno vetorial recorta o papel depois da escala.
fn paper(base: u32) -> crate::media::Pixels {
    let mut bytes = Vec::with_capacity(384 * 480 * 4);
    let mut seed = 42u32;
    for _ in 0..480 {
        for _ in 0..384 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (seed >> 24) as f32 / 255.;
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
// Um único contorno evita emendas entre a faixa furada e o restante da folha.
fn contorno_papel(
    g: &Graphics, r: BoxF, margem: f32, centro: f32, alcance: f32,
) -> windows::core::Result<windows::Win32::Graphics::Direct2D::ID2D1PathGeometry> {
    use windows::Win32::Graphics::Direct2D::{Common::*, *};
    use windows_numerics::Vector2;
    let ponto = |x, y| Vector2 { X: x, Y: y };
    let raio = margem * 0.19;
    let (sen, cos) = crate::rich::ABERTURA_PAPEL.sin_cos();
    let boca = raio * sen as f32;
    let x = r.left + margem * 0.5 - raio * cos as f32;
    unsafe {
        let curva = g.context.GetFactory()?.CreatePathGeometry()?;
        let caneta = curva.Open()?;
        caneta.BeginFigure(ponto(r.left, r.top), D2D1_FIGURE_BEGIN_FILLED);
        for dy in crate::rich::furos_papel(
            margem as f64, (r.bottom - r.top) as f64,
            (centro - alcance - r.top) as f64, (centro + alcance - r.top) as f64,
        ) {
            let y = r.top + dy as f32;
            caneta.AddLine(ponto(r.left, y - boca * 1.65));
            caneta.AddLine(ponto(x, y - boca));
            caneta.AddArc(&D2D1_ARC_SEGMENT {
                point: ponto(x, y + boca),
                size: D2D_SIZE_F { width: raio, height: raio },
                rotationAngle: 0.,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_LARGE,
            });
            caneta.AddLine(ponto(r.left, y + boca * 1.65));
        }
        caneta.AddLine(ponto(r.left, r.bottom));
        caneta.AddLine(ponto(r.right, r.bottom));
        caneta.AddLine(ponto(r.right, r.top));
        caneta.EndFigure(D2D1_FIGURE_END_CLOSED);
        caneta.Close()?;
        Ok(curva)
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
        // Conserva a família padrão nos computadores sem Segoe Print.
        if self.typeset.resolve("Segoe Print") == "Segoe Print" {
            r.runs[0].style.family = "Segoe Print".into();
        }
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
    pub(super) fn draw_note_paper(&self, t: &RichText, r: BoxF, frame: Frame, z: f32, scroll: f32) {
        let g = &self.graphics;
        let mut c = rgb(t.background.rgb);
        c.a = t.background.alpha;
        if t.note == 3 {
            let w = r.right - r.left;
            let h = r.bottom - r.top;
            let (pitch, baseline) = typeset::ruling(t);
            let step = pitch * z;
            let half = self.view() / 2.;
            let center = frame.unproject(half).y as f32;
            let extent = (half.x * frame.sin.abs() + half.y * frame.cos.abs()) as f32;
            let inset = (14. * z).min(w * 0.35);
            // A sombra fica recuada em relação aos furos.
            for n in 1..=8 {
                let d = n as f32 * z;
                // A luz continua vindo de cima mesmo quando a folha gira.
                let delta = frame.undo(Point::new(0.05, 0.85)) * d as f64;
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
            if !cache.contains_key(&key) && let Ok(p) = g.upload(&paper(key.1)) {
                cache.insert(key, p);
            }
            if let Some(p) = cache.get(&key) {
                use windows::{core::Interface, Win32::Graphics::Direct2D::*};
                let tile = inset * 16.;
                if tile <= 0. { return; }
                unsafe {
                    if let Ok(source) = p.cast::<ID2D1Bitmap>() {
                        let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                            extendModeX: D2D1_EXTEND_MODE_CLAMP,
                            extendModeY: D2D1_EXTEND_MODE_WRAP,
                            interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
                        };
                        if let Ok(brush) = g.context.CreateBitmapBrush(&source, Some(&props), None) {
                            brush.SetOpacity(c.a);
                            brush.SetTransform(&windows_numerics::Matrix3x2 {
                                M11: w / 384., M22: tile / 480.,
                                M31: r.left, M32: r.top, ..Default::default()
                            });
                            // Furos subpixel não precisam de geometria nas miniaturas.
                            if inset >= 2. && let Ok(forma) = contorno_papel(g, r, inset, center, extent) {
                                g.context.FillGeometry(&forma, &brush, None);
                            } else {
                                g.context.FillRectangle(&r, &brush);
                            }
                        }
                    }
                }
            }
            {
                let mut y = r.top + (typeset::padding(t) + baseline + pitch / 15. - scroll) * z;
                let x = r.left + 34. * z;
                if x < r.right {
                    g.line(
                        Point::new(x as _, r.top as _),
                        Point::new(x as _, r.bottom as _),
                        color(0.93, 0.28, 0.34, 0.58 * c.a),
                        z,
                    );
                }
                y += (((center - extent).max(r.top) - y) / step).ceil().max(0.) * step;
                while y < r.bottom.min(center + extent) {
                    g.line(
                        Point::new((r.left + inset) as _, y as _),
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
    pub(super) fn note_bar(&self) -> Option<(BoxF, Ink)> {
        if self.gesture.is_some() {
            return None;
        }
        let Selection::Image(id) = self.selection? else {
            return None;
        };
        let i = self.board().image(id)?;
        let foto=i.asset!=0;
        let t=i.text.as_deref();
        if i.locked || (foto && (i.group!=0 || self.editing() || self.cropping())) || (!foto && t.is_none_or(|r|r.note==0)) || self.selected.len()!=1 {
            return None;
        }
        let (p, s) = self.controls_bounds(i);
        let v = self.view();
        let w=if foto && t.is_none(){48.}else{96.};
        let x = (p.x + s.x / 2. - w/2.).clamp(8., (v.x - 104.).max(8.));
        // Mantém a troca de estilo longe da alça de rotação.
        let y = if foto {
            (p.y+s.y+12.).clamp(70.,(v.y-54.).max(70.))
        } else if p.y + s.y + 104. < v.y {
            p.y + s.y + 60.
        } else {
            (p.y - 50.).clamp(70., (v.y - 60.).max(70.))
        };
        Some((rect(x as f32, y as f32, w as f32, 38.), t.map(|r|r.background).unwrap_or(Ink{rgb:0xffffff,alpha:1.})))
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
        if r.right-x>48. {g.divider(x + 48., y, 38.);g.dot(x+72.,y+19.,9.,t.rgb);}
        g.icon(x + 24., y + 19., 19, 0xffffff);

    }
    // Troca estilo com um clique, abre paleta ou aplica a cor personalizada.
    pub(super) fn note_click(&mut self, p: Point) -> bool {
        let Some((r, t)) = self.note_bar() else {
            return false;
        };
        let ink = t;
        let x = r.left;
        if !inside(p, r) {
            return false;
        }
        if p.x < x as f64 + 48. {
            if let Some(Selection::Image(id))=self.selection && self.board().image(id).is_some_and(|i|i.asset!=0){
                let before=self.board().clone();
                let i=self.editor.board.image_mut(id).unwrap();
                trocar_foto(i);
                self.commit(before,Assets::new());
                return true
            }
            self.change_note(trocar_nota);
        } else {
            self.open_picker(r, ink, picker::Target::Note);
        }
        true
    }
}

// A barra individual e a coletiva compartilham a conversão sem perda de cor ou legenda.
pub(super) fn trocar_foto(i:&mut Image){
    i.moldura(i.text.is_none());
    if i.text.is_some(){i.legenda_oculta=i.text.take();}
    else {
        i.text=Some(i.legenda_oculta.take().unwrap_or_else(||{
            let mut t=RichText::new("");
            t.align=1;
            t.background=Ink{rgb:0xffffff,alpha:1.};
            let estilo=&mut t.runs[0].style;
            estilo.family="Segoe Print".into();
            estilo.size=(i.altura_texto()*0.38).clamp(8.,48.) as u16;
            estilo.ink.rgb=0x242424;
            Arc::new(t)
        }));
    }
}
pub(super) fn trocar_nota(t:&mut RichText){
    let paper = t.note == 1;
    let old = t.other_background.replace(t.background);
    t.note = if paper { 3 } else { 1 };
    t.background = old.unwrap_or(Ink {
        rgb: if paper { 0xffffff } else { PALETTE[0] },
        alpha: 1.,
    });
}
