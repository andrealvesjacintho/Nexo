//! Ferramentas vetoriais independentes de cordas. O quadro guarda a caixa e o estilo.
use super::*;
use crate::model::{Ink, Kind, Shape};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows_numerics::Vector2;
// Converte coordenadas do quadro para Direct2D.
fn vec2(p: Point) -> Vector2 {
    Vector2 {
        X: p.x as _,
        Y: p.y as _,
    }
}
// Constrói e fecha o contorno antes de aplicar os dois canais de cor.
fn polygon(
    g: &Graphics,
    points: &[Point],
    fill: D2D1_COLOR_F,
    stroke: D2D1_COLOR_F,
    width: f32,
) -> windows::core::Result<()> {
    unsafe {
        let path = g.context.GetFactory()?.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.BeginFigure(vec2(points[0]), D2D1_FIGURE_BEGIN_FILLED);
        for &p in &points[1..] {
            sink.AddLine(vec2(p));
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        g.brush.SetColor(&fill);
        g.context.FillGeometry(&path, &g.brush, None);
        if width > 0. {
            g.brush.SetColor(&stroke);
            g.context.DrawGeometry(&path, &g.brush, width, None);
        }
    }
    Ok(())
}
impl App {
    // Inicia criação reversível. O gesto conserva a versão anterior até soltar.
    pub(super) fn start_vector(&mut self, p: Point) {
        let fixed = self.world(p);
        let before = self.board().clone();
        let id = self.editor.board.add_image(fixed, Point::new(2., 2.));
        let i = self.editor.board.image_mut(id).unwrap();
        i.asset = 0;
        i.shape = Some(Shape::new(Kind::Line, self.tool == Tool::Arrow));
        self.select_only(id);
        self.tool = Tool::Select;
        self.gesture = Some(Gesture::Vector {
            before,
            id,
            fixed,
            from: false,
        });
    }
    // Obtém as duas alças de uma linha selecionada, em tela.
    pub(super) fn selected_line(&self) -> Option<(Id, Point, Point)> {
        let Selection::Image(id) = self.selection? else {
            return None;
        };
        if self.selected.len() != 1 {
            return None;
        }
        let i = self.board().image(id)?;
        let f = i.shape?;
        if i.locked || f.kind != Kind::Line {
            return None;
        }
        let (p, s) = self.image_bounds(i);
        let (a, b) = f.ends(p, s);
        Some((id, a, b))
    }
    // Arrasta somente uma ponta preservando o sentido da seta.
    pub(super) fn start_endpoint(&mut self, p: Point) -> bool {
        let Some((id, a, b)) = self.selected_line() else {
            return false;
        };
        let from = (p - a).length() <= (p - b).length();
        if (p - if from { a } else { b }).length() > 8. || self.pin_at(p).is_some() {
            return false;
        }
        self.gesture = Some(Gesture::Vector {
            before: self.board().clone(),
            id,
            fixed: self.world(if from { b } else { a }),
            from,
        });
        true
    }
    // A caixa vazia de uma diagonal ou de um polígono não intercepta itens ao fundo.
    pub(super) fn vector_hit(&self, i: &Image, q: Point, p: Point, s: Point) -> bool {
        if let Some(d) = &i.drawing {
            return d.touches(i, self.world(q), 5. / (self.camera.zoom / self.ui_scale));
        }
        let Some(f) = i.shape else {
            return Frame::new(p, s, i.angle()).inset(q) >= -1e-8;
        };
        let tol = 4. + f.width as f64 * (self.camera.zoom / self.ui_scale) / 2.;
        let (a, b) = f.ends(p, s);
        segment_distance(q, a, b) <= tol
    }
    // Desenha a figura na ordem do quadro, antes dos pinos e das conexões.
    pub(super) fn draw_vector(&self, f: Shape, p: Point, s: Point, opacity: f32, z: f64) {
        let g = &self.graphics;

        let tint = |ink: Ink| {
            let mut c = rgb(ink.rgb);
            c.a = ink.alpha * opacity;
            c
        };

        let edge = tint(f.stroke);
        let w = (f.width * z as f32).max(0.8);
        {
            let (a, b) = f.ends(p, s);
            let len = (b - a).length();
            if len < 0.001 {
                return;
            }
            let u = (b - a) / len;
            let head = (w as f64 * 4. + 5. * z).min(len * 0.42);
            let cap = |tip: Point, dir: Point| {
                let back = tip - dir * head;
                let wing = Point::new(dir.y, -dir.x) * (head * 0.42);
                let _ = polygon(g, &[tip, back + wing, back - wing], edge, edge, 0.);
            };
            let mut start = a;
            let mut end = b;
            if f.heads > 0 {
                cap(b, u);
                end = b - u * (head * 0.95);
            }
            if f.heads == 2 {
                cap(a, u * (-1.));
                start = a + u * (head * 0.95);
            }
            if f.dashed {
                // Só percorre o trecho próximo da janela, mesmo em uma reta muito longa.
                let step = (w as f64 * 6.).max(3.);
                let view = self.view();
                let mid = view / 2. - start;
                let dist = mid.x * u.x + mid.y * u.y;
                let radius = view.length() / 2. + w as f64;
                let limit = (end - start).length().min(dist + radius);
                let mut t = ((dist - radius) / step).floor().max(0.) * step;
                while t < limit {
                    g.line(
                        start + u * t,
                        start + u * (t + step * 0.6).min(limit),
                        edge,
                        w,
                    );
                    let next = t + step;
                    if next == t {
                        break;
                    }
                    t = next;
                }
            } else {
                g.line(start, end, edge, w);
            }
        }
    }
    // Painel complementar à barra do Nexo, com reposicionamento no rodapé.
    fn vector_bar(&self) -> Option<(BoxF, Shape)> {
        if self.protected() {
            return None;
        }
        if self.gesture.is_some() || self.selected.len() != 1 || self.popup != 0 {
            return None;
        }
        let Selection::Image(id) = self.selection? else {
            return None;
        };
        let i = self.board().image(id)?;
        let f = i.shape?;
        // A barra fica diretamente sob o vetor, inclusive após rotação.
        let (a, s) = self.controls_bounds(i);
        let v = self.view();
        let x = (a.x + s.x / 2. - 186.).clamp(8., (v.x - 380.).max(8.));
        let y = if a.y + s.y + 60. < v.y {
            a.y + s.y + 14.
        } else {
            a.y - 52.
        };
        Some((
            rect(x as _, y.clamp(70., (v.y - 46.).max(70.)) as _, 372., 38.),
            f,
        ))
    }
    // Mantém cores e espessura independentes e indica o tipo de ponta atual.
    pub(super) fn draw_vector_bar(&self) {
        let Some((r, f)) = self.vector_bar() else {
            return;
        };
        let g = &self.graphics;
        g.panel(r, self.settings.grain);
        for dx in [101., 156., 262.] {
            g.divider(r.left + dx, r.top, 38.);
        }
        // A amostra representa o tracejado e as pontas configuradas.
        let y = r.top + 19.;
        let p = |x: f32| Point::new((r.left + x) as _, y as _);
        for n in 0..5 {
            let x = 16. + n as f32 * 14.;
            g.line(
                p(x),
                p(x + if f.dashed { 8. } else { 14. }),
                rgb(0xffffff),
                1.6,
            );
        }
        // Eixo e intervalos idênticos para os dois sinais e o número.
        for x in [174., 244.] {
            g.line(p(x - 8.), p(x + 8.), rgb(0xffffff), 1.5);
        }
        g.line(
            p(244.) - Point::new(0., 8.),
            p(244.) + Point::new(0., 8.),
            rgb(0xffffff),
            1.5,
        );
        g.line(p(279.), p(341.), rgb(0xffffff), 1.6);
        for (x, d) in [(341., -8.), (279., 8.)].into_iter().take(f.heads as usize) {
            for dy in [-6., 6.] {
                g.line(p(x), p(x + d) + Point::new(0., dy), rgb(0xffffff), 1.6);
            }
        }
        self.theme.text(
            g,
            &format!("{}", f.width),
            rect(r.left + 191., r.top, 36., 38.),
            6,
            0xffffff,
        );

        g.dot(r.left + 130., r.top + 19., 8., f.stroke.rgb);
    }
    // Uma alteração da barra equivale a uma ação de histórico.
    pub(super) fn change_vector(&mut self, op: impl FnOnce(&mut Shape)) {
        let Some(Selection::Image(id)) = self.selection else {
            return;
        };
        let before = self.board().clone();
        if let Some(f) = self
            .editor
            .board
            .image_mut(id)
            .and_then(|i| i.shape.as_mut())
        {
            op(f);
            self.commit(before, Assets::new());
        }
    }
    // Encaminha cores ao seletor HEX comum, que também controla a opacidade.
    pub(super) fn vector_click(&mut self, p: Point) -> bool {
        let Some((r, f)) = self.vector_bar() else {
            return false;
        };
        if !inside(p, r) {
            return false;
        }
        let x = p.x - r.left as f64;
        if x < 101. && f.kind == Kind::Line {
            self.change_vector(|f| f.dashed = !f.dashed);
        } else if x < 156. {
            self.open_picker(r, f.stroke, picker::Target::Vector);
        } else if x < 262. {
            if !(191.0..227.).contains(&x) {
                self.change_vector(|f| {
                    f.width = (f.width + if x < 191. { -1. } else { 1. }).clamp(1., 64.)
                });
            }
        } else if f.kind == Kind::Line {
            self.change_vector(|f| f.heads = (f.heads + 1) % 3);
        }
        true
    }
}
