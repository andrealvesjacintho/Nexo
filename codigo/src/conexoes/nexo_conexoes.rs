// Ancoragem, estilos e edição das cordas.
use super::*;
use crate::model::{Cord, pin_red};
const POS: [(f64, f64); 6] = [
    (0.5, 0.),
    (0.5, 1.),
    (0., 0.5),
    (1., 0.5),
    (0.5, 0.5),
    (0.5, 0.),
];
// Ajusta o número de segmentos à curvatura.
fn curve_segments(bend: Point) -> usize {
    if bend.length() < 0.01 {
        1
    } else {
        ((bend.length().sqrt() * 3.).ceil() as usize)
            .clamp(8, 128)
            .next_multiple_of(2)
    }
}
// Amostra a curva no buffer reutilizável.
fn fill_path(buf: &mut [Point; 129], a: Point, b: Point, bend: Point, n: usize) -> &[Point] {
    buf[0] = a;
    buf[n] = b;
    for (i, p) in buf.iter_mut().enumerate().take(n).skip(1) {
        let t = i as f64 / n as f64;
        *p = a + (b - a) * t + bend * (4. * t * (1. - t));
    }
    &buf[..=n]
}
// Amostra a curva a partir dos extremos e desvio.
pub(super) fn curve(a: Point, b: Point, bend: Point) -> Vec<Point> {
    fill_path(
        &mut [Point::default(); 129],
        a,
        b,
        bend,
        curve_segments(bend),
    )
    .to_vec()
}
impl App {
    // Indexa as posições das conexões para o desenho.
    pub(super) fn anchors(&self) -> std::cell::RefMut<'_, HashMap<Id, Point>> {
        let mut cache = self.anchor_cache.borrow_mut();
        cache.clear();
        cache.extend(
            self.board()
                .images
                .iter()
                .filter_map(|i| Some((i.id, self.screen(self.board().knot(i)?)))),
        );
        cache
    }
    // Teste de regressão de ancoragem, estilos e edição das cordas com verificação das condições esperadas.
    pub(super) fn tinted_pin(&self, c: u32) -> ID2D1Bitmap1 {
        if c == pin_red() {
            return self.pin.clone();
        }
        if let Some(pic) = self.tints.borrow().get(&c) {
            return pic.clone();
        }
        let Ok(mut p) =
            crate::media::decode(include_bytes!("../../../recursos/nexo_pino.png"), 640)
        else {
            return self.pin.clone();
        };
        for bgra in p.bytes.chunks_exact_mut(4) {
            let r = bgra[2] as f32;
            let g = bgra[1] as f32;
            let b = bgra[0] as f32;
            if r > g && r > b {
                let spec = g.min(b);
                for (i, v) in bgra[..3].iter_mut().enumerate() {
                    *v = (spec + (r - spec) * ((c >> (8 * i)) & 255) as f32 / 255.) as u8;
                }
            }
        }
        let pic = self
            .graphics
            .upload(&p)
            .unwrap_or_else(|_| self.pin.clone());
        self.tints.borrow_mut().insert(c, pic.clone());
        pic
    }
    // Calcula o traçado visível da ligação.
    fn path_points<'a>(
        &self,
        c: &Cord,
        anchors: &HashMap<Id, Point>,
        buf: &'a mut [Point; 129],
    ) -> Option<&'a [Point]> {
        let (mut a, mut b) = (*anchors.get(&c.from)?, *anchors.get(&c.to)?);
        if let Some(Gesture::Relink { id, from_end }) = self.gesture
            && id == c.id
        {
            if from_end {
                a = self
                    .pin_at(self.cursor)
                    .and_then(|id| anchors.get(&id).copied())
                    .unwrap_or(self.cursor)
            } else {
                b = self
                    .pin_at(self.cursor)
                    .and_then(|id| anchors.get(&id).copied())
                    .unwrap_or(self.cursor)
            }
        }
        let d = if c.rope {
            Point::new(0., crate::rope::sag(a, b).min(164. * (self.camera.zoom / self.ui_scale)))
        } else {
            c.bend * (self.camera.zoom / self.ui_scale)
        };
        let margin = 12. + c.width * (self.camera.zoom / self.ui_scale);
        let v = self.view();
        if a.x.max(b.x) + d.x.abs() < -margin
            || a.y.max(b.y) + d.y.abs() < -margin
            || a.x.min(b.x) - d.x.abs() > v.x + margin
            || a.y.min(b.y) - d.y.abs() > v.y + margin
        {
            return None;
        }
        if c.rope {
            let n = crate::rope::detail(a, b, 1.);
            if self.settings.physics
                && let Some(r) = self.ropes.get(&c.id)
                && !matches!(self.gesture,Some(Gesture::Relink{id,..}) if id==c.id)
            {
                let n = r.points.len() - 1;
                for (i, p) in buf.iter_mut().take(n + 1).enumerate() {
                    *p = self.screen(r.sample(i, self.acc / crate::rope::STEP));
                }
                buf[0] = a;
                buf[n] = b;
                return Some(&buf[..=n]);
            }
            let depth = crate::rope::sag(self.world(a), self.world(b)) * (self.camera.zoom / self.ui_scale);
            return Some(fill_path(buf, a, b, Point::new(0., depth), n));
        }
        Some(fill_path(buf, a, b, d, curve_segments(d)))
    }
    // Identifica a conexão sob o ponteiro.
    pub(super) fn cord_at(&self, p: Point) -> Option<Id> {
        let anchors = self.anchors();
        let mut buf = [Point::default(); 129];
        self.board().cords.iter().rev().find_map(|c| {
            self.path_points(c, &anchors, &mut buf)?
                .windows(2)
                .any(|w| {
                    segment_distance(p, w[0], w[1])
                        <= (c.width * (self.camera.zoom / self.ui_scale) / 2. + 3.).max(6.)
                })
                .then_some(c.id)
        })
    }
    // Desenha as ligações a partir das âncoras visíveis.
    pub(super) fn draw_connections(&self, anchors: &HashMap<Id, Point>) {
        let hovered = self
            .gesture
            .is_none()
            .then(|| self.pin_at(self.cursor))
            .flatten();
        let g = &self.graphics;
        let mut buf = [Point::default(); 129];
        for c in &self.board().cords {
            let Some(path) = self.path_points(c, anchors, &mut buf) else {
                continue;
            };
            // Compartilha a máscara do elemento com a região entre a ponta e o pescoço.
            let ends = [c.from, c.to].map(|id| {
                let i = self.board().image(id).unwrap();
                let pin = i.pin.as_ref().unwrap();
                let tip = self.screen(self.board().anchor(i).unwrap());
                let alpha = if hovered == Some(id) {
                    0.25
                } else {
                    self.hover.borrow().pin_alpha(id, tip)
                };
                hover::End {
                    center: anchors[&id],
                    size: pin.size * (self.camera.zoom / self.ui_scale),
                    alpha: pin.opacity * alpha,
                }
            });
            let masked = self.hover.borrow_mut().begin(g, c.id, c.opacity, ends);
            let selected = self.selection == Some(Selection::Cord(c.id));
            let width = (c.width * (self.camera.zoom / self.ui_scale)) as f32;
            if selected {
                for w in path.windows(2) {
                    g.line(w[0], w[1], rgb(0xffffff), width + 2.);
                }
            }
            if c.rope {
                self.fiber(path, width, c.color);
            } else {
                for w in path.windows(2) {
                    g.line(w[0], w[1], rgb(c.color), width);
                    if width >= 1. && w[0] != path[0] {
                        g.dot(w[0].x as f32, w[0].y as f32, width / 2., c.color);
                    }
                }
            }
            if masked {
                unsafe {
                    g.context.PopLayer();
                }
            }
            if selected && !c.rope {
                let p = (path[0] + path.last().copied().unwrap()) / 2. + c.bend * (self.camera.zoom / self.ui_scale);
                g.dot(p.x as f32, p.y as f32, 6., 0xffffff);
                g.dot(p.x as f32, p.y as f32, 3.5, 0x202020);
            }
        }
    }
    // Posiciona a barra contextual da seleção.
    pub(super) fn bar(&self) -> Option<(BoxF, u32, f64, bool, bool)> {
        let (loc, c, size, cord, loose) = match self.selection? {
            Selection::Image(id) if self.selected.len() == 1 => {
                let i = self.board().image(id)?;
                if i.shape.is_some_and(|s| s.kind == crate::model::Kind::Line) {
                    return None;
                }
                let (a, s) = self.controls_bounds(i);
                (
                    a + Point::new(s.x / 2., s.y + 14.),
                    i.pin.as_ref().map_or(0, |p| p.color),
                    i.pin.as_ref().map_or(0., |p| p.size),
                    false,
                    i.loose(),
                )
            }
            Selection::Cord(id) => {
                let c = self.board().cords.iter().find(|c| c.id == id)?;
                let (a, b) = self.endpoints(id)?;
                (
                    (a + b) / 2.
                        + if c.rope {
                            Point::new(
                                0.,
                                crate::rope::sag(self.world(a), self.world(b)) * (self.camera.zoom / self.ui_scale),
                            )
                        } else {
                            c.bend * (self.camera.zoom / self.ui_scale)
                        }
                        + Point::new(0., 34.),
                    c.color,
                    c.width,
                    true,
                    false,
                )
            }
            _ => return None,
        };
        let v = self.view();
        // Só linhas simples mantêm o menu para endireitar.
        let width = if cord || loose {
            if self.simple_line() { 248. } else { 208. }
        } else if matches!(self.selection,Some(Selection::Image(id)) if self.pin_target==Some(id))
            && self.pin_slide.open == (size > 0.)
        {
            48. + 200. * self.pin_slide.amount() as f64
        } else if size > 0. {
            248.
        } else {
            48.
        };
        let x = (loc.x - width / 2.).clamp(8., (v.x - width - 8.).max(8.));
        let y = loc.y.clamp(70., (v.y - 106.).max(70.));
        Some((
            rect(x as f32, y as f32, width as _, 40.),
            c,
            size,
            cord,
            loose,
        ))
    }
    // Guarda a amostra apenas para o recolhimento visual.
    fn animate_pin(&mut self, id: Id, open: bool) {
        if open && let Some(pin) = self.board().image(id).and_then(|i| i.pin.as_ref()) {
            self.pin_sample = (pin.color, pin.size);
        }
        if self.pin_target != Some(id) || self.pin_slide.open != open {
            self.pin_slide = Slide {
                open,
                ..Default::default()
            };
        }
        self.pin_target = Some(id);
        self.pin_slide.flip();
    }
    // Mantém o menu dentro do monitor.
    fn simple_line(&self) -> bool {
        matches!(self.selection,Some(Selection::Cord(id)) if self.board().cords.iter().any(|c|c.id==id&&!c.rope))
    }
    fn popup_rect(&self, r: BoxF) -> BoxF {
        let h = if self.popup == 1 { 54. } else { 44. };
        let y = if r.bottom + h + 8. < self.view().y as f32 {
            r.bottom + 6.
        } else {
            (r.top - h - 6.).max(64.)
        };
        let width = 296.;
        rect(
            ((r.left + r.right) / 2. - width / 2.)
                .clamp(8., (self.view().x as f32 - width - 8.).max(8.)),
            y,
            width,
            h,
        )
    }
    // Exibe os ajustes de pinos e cordas.
    pub(super) fn draw_styles(&self) {
        if self.gesture.is_some() {
            return;
        }
        let Some((r, c, size, cord, loose)) = self.bar() else {
            return;
        };
        let g = &self.graphics;
        let t = &self.theme;
        let x = r.left;
        let y = r.top;
        let grain = self.settings.grain;
        g.panel(r, grain);
        let id = if cord {
            3
        } else if loose {
            2
        } else if size > 0. {
            25
        } else {
            24
        };
        // Revela cada botão quando há espaço entre as extremidades.
        g.icon(x + 24., y + 20., id, 0xffffff);
        // Arredondamento evita perder o último botão com coordenadas fracionárias.
        let w = (r.right - x).round();
        if w >= 88. {
            g.divider(x + 44., y, 40.);
        }
        let (c, shown) = if size == 0. && w > 48. {
            self.pin_sample
        } else {
            (c, size)
        };
        if shown > 0. {
            if w >= 88. {
                g.dot(x + 64., y + 20., 10., 0x707070);
                g.dot(x + 64., y + 20., 9., c);
            }
            if w >= 128. {
                g.icon(x + 104., y + 20., 8, 0xffffff);
            }
            if w >= 168. {
                t.text(
                    g,
                    &format!("{shown:.0}"),
                    rect(x + 136., y, 32., 40.),
                    0,
                    0xffffff,
                );
            }
            if w >= 208. {
                g.icon(x + 184., y + 20., 7, 0xffffff);
            }
            if w >= 248. {
                g.divider(x + 204., y, 40.);
                if !cord && !loose {
                    g.icon(x + 224., y + 20., 2, 0xffffff);
                }
            }
        }
        if self.simple_line() {
            g.icon(r.right - 24., y + 20., 10, 0xffffff);
        }
        if self.popup == 0 {
            return;
        }
        let pr = self.popup_rect(r);
        let y = pr.top;
        g.panel(pr, grain);
        let x = pr.left; // A seta original aponta na diagonal superior direita.
        if self.popup == 1 && !cord && !loose && size > 0. {
            if let Some(Selection::Image(id)) = self.selection
                && let Some(pin) = self.board().image(id).and_then(|i| i.pin.as_ref())
            {
                let current = if self.tool == Tool::Pin {
                    POS.len()
                } else if pin.auto {
                    5
                } else {
                    POS[..5]
                        .iter()
                        .position(|&(a, b)| pin.offset == Point::new(a, b))
                        .unwrap_or(6)
                };
                for n in 0..=POS.len() {
                    let cx = x + 28. + 40. * n as f32;
                    let cy = y + 27.;
                    let cell = rect(cx - 18., cy - 18., 36., 36.);
                    if current == n || inside(self.cursor, cell) {
                        g.round(cell, 6., if current == n { 0x505050 } else { 0x282828 }, 0);
                    }
                    if n < 4 {
                        g.oriented(
                            Frame::new(
                                Point::new((cx - 14.) as _, (cy - 14.) as _),
                                Point::new(28., 28.),
                                [-45., 135., -135., 45.][n],
                            ),
                            || g.icon(cx, cy, 15, 0xffffff),
                        );
                    } else {
                        g.icon(cx, cy, [9, 0, 1][n - 4], 0xffffff);
                    }
                }
            }
            return;
        }
        {
            let choices = ["Endireitar linha"];
            for (i, name) in choices.iter().enumerate() {
                let row = rect(x + 6., y + 7. + i as f32 * 30., 284., 30.);
                if inside(self.cursor, row) {
                    g.round(row, 5., 0x282828, 0);
                }
                t.text(g, name, rect(x + 16., row.top, 264., 30.), 0, 0xfafafa);
            }
        }
    }
    // Altera cor ou dimensão da seleção.
    pub(super) fn set_style(&mut self, color: Option<u32>, delta: f64) {
        self.update_style(color, None, delta);
    }
    // Confirma cor e opacidade na mesma ação.
    pub(super) fn update_style(&mut self, color: Option<u32>, alpha: Option<f32>, delta: f64) {
        let before = self.board().clone();
        match self.selection {
            Some(Selection::Image(id)) => {
                if let Some(i) = self.editor.board.image_mut(id)
                    && !(i.loose() && i.locked)
                    && let Some(pin) = i.pin.as_mut()
                {
                    pin.opacity = alpha.unwrap_or(pin.opacity);
                    pin.color = color.unwrap_or(pin.color);
                    pin.size = (pin.size + 4. * delta).clamp(4., 256.);
                    if i.asset == 0 && i.text.is_none() && i.shape.is_none() {
                        let size = Point::new(pin.size, pin.size);
                        i.position = i.position + (i.size - size) / 2.;
                        i.size = size;
                    }
                }
            }
            Some(Selection::Cord(id)) => {
                if let Some(c) = self.editor.board.cords.iter_mut().find(|c| c.id == id) {
                    c.opacity = alpha.unwrap_or(c.opacity);
                    c.color = color.unwrap_or(c.color);
                    c.width = (c.width + delta).clamp(1., 80.);
                }
            }
            _ => {}
        }
        self.commit(before, Assets::new());
    }
    // Aplica o controle contextual acionado.
    pub(super) fn style_click(&mut self, p: Point) -> bool {
        let Some((r, c, size, cord, loose)) = self.bar() else {
            self.popup = 0;
            return false;
        };
        let x = p.x - r.left as f64;
        if self.popup != 0 {
            let pr = self.popup_rect(r);

            self.popup = 0;
            if inside(p, pr) {
                let y = p.y - pr.top as f64;
                {
                    if y < 7. || y >= (pr.bottom - pr.top - 7.) as f64 {
                        return true;
                    }
                    let idx = if !cord && !loose && size > 0. {
                        (((p.x - pr.left as f64 - 8.) / 40.) as usize).min(POS.len())
                    } else {
                        ((y - 7.) / 30.) as usize
                    };
                    // A última opção ativa o posicionamento livre sem mover a ponta antes do clique.
                    if !cord && !loose && size > 0. && idx == POS.len() {
                        self.tool_key(80);
                        return true;
                    }
                    if !cord && self.tool == Tool::Pin {
                        self.tool_key(86);
                    }
                    let before = self.board().clone();
                    match self.selection {
                        Some(Selection::Cord(id)) => {
                            if idx == 0 && self.simple_line() {
                                if let Some(c) =
                                    self.editor.board.cords.iter_mut().find(|c| c.id == id)
                                {
                                    c.bend = Point::default();
                                }
                            }
                        }
                        Some(Selection::Image(id)) => {
                            if !loose
                                && size > 0.
                                && let Some(&(x, y)) = POS.get(idx)
                                && let Some(pin) =
                                    self.editor.board.image_mut(id).and_then(|i| i.pin.as_mut())
                            {
                                pin.offset = Point::new(x, y);
                                pin.auto = idx == 5;
                            }
                        }
                        _ => {}
                    }
                    self.commit(before, Assets::new());
                }
            }
            return true;
        }
        if !inside(p, r) {
            return false;
        }
        if self.simple_line() && x >= 204. {
            self.popup = 2;
        } else if (x < 44. || size == 0.) && !cord && !loose {
            if let Some(Selection::Image(id)) = self.selection {
                let before = self.board().clone();
                self.animate_pin(id, size > 0.);
                self.editor.board.toggle_pin(id);
                self.commit(before, Assets::new());
            }
        } else if size > 0. && x >= 44. && (cord || loose || (r.right - r.left).round() >= 248.) {
            if x < 84. {
                self.open_connection_color(r, c);
            } else if x < 124. {
                self.set_style(None, -1.);
            } else if (164.0..204.0).contains(&x) {
                self.set_style(None, 1.);
            } else if x >= 204. && !cord && !loose {
                self.popup = 1;
            }
        }
        true
    }
}
#[test]
// Teste de regressão de ancoragem, estilos e edição das cordas com verificação das condições esperadas.
fn control_moves_midpoint() {
    let p = curve(Point::default(), Point::new(100., 0.), Point::new(0., 64.));
    assert_eq!(p[p.len() / 2], Point::new(50., 64.));
}
