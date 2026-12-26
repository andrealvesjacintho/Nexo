//! Ferramentas de desenho da versão 0.4.1. Cada gesto produz uma só entrada no histórico.
use super::*;
use crate::model::{Drawing, Ink, StrokePoint};
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows_numerics::Vector2;
// Peso dos vizinhos na interpolação de uma amostra interna.
const SUAVIZACAO: f64 = 0.25;
impl Drawing {
    // Pontos normalizados com margem de meia espessura, inclusive em traço horizontal ou ponto.
    pub(super) fn build(points: &[Point], ink: Ink, width: f64) -> (Point, Point, Self) {
        Self::amostrar(points, ink, width, SUAVIZACAO)
    }
    pub(super) fn amostrar(points: &[Point], ink: Ink, width: f64, peso: f64) -> (Point, Point, Self) {
        let (mut lo, mut hi) = (points[0], points[0]);
        for p in points {
            lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
        }
        let size = hi - lo + Point::new(width, width);
        let origin = lo - Point::new(width, width) / 2.;
        let samples = points
            .iter()
            .enumerate()
            .map(|(k, &p)| {
                let v = if k > 0 && k + 1 < points.len() {
                    p + (points[k - 1] - p + points[k + 1] - p) * peso
                } else {
                    p
                };
                let local = v - origin;
                StrokePoint {
                    position: Point::new(local.x / size.x, local.y / size.y),
                    pressure: 1.,
                    time_ms: 0,
                }
            })
            .collect();
        (
            origin,
            size,
            Self {
                points: samples,
                ink,
                width: width / size.x.min(size.y),
            },
        )
    }
    // Aplica escala sem perder os pontos de origem.
    fn at(&self, index: usize, p: Point, s: Point) -> Point {
        let v = self.points[index].position;
        p + Point::new(v.x * s.x, v.y * s.y)
    }
    pub(super) fn touches(&self, i: &Image, q: Point, tol: f64) -> bool {
        let q = i.frame().unproject(q);
        let t = tol + self.width * i.size.x.min(i.size.y) / 2.;
        let at = |k| self.at(k, i.position, i.size);
        (at(0) - q).length() <= t
            || (1..self.points.len()).any(|k| segment_distance(q, at(k - 1), at(k)) <= t)
    }
    // Desenha uma geometria única para não acumular opacidade nas junções do marca-texto.
    pub(super) fn render(
        &self,
        g: &Graphics,
        p: Point,
        s: Point,
        opacity: f32,
    ) -> windows::core::Result<()> {
        let at = |k| {
            let q = self.at(k, p, s);
            Vector2 {
                X: q.x as _,
                Y: q.y as _,
            }
        };
        let mut color = rgb(self.ink.rgb);
        color.a = opacity * self.ink.alpha;
        let width = (self.width * s.x.min(s.y)).max(0.45) as f32;
        unsafe {
            g.brush.SetColor(&color);
            if self.points.len() == 1 {
                g.context.FillEllipse(
                    &D2D1_ELLIPSE {
                        point: at(0),
                        radiusX: width / 2.,
                        radiusY: width / 2.,
                    },
                    &g.brush,
                );
                return Ok(());
            }
            let factory = g.context.GetFactory()?;
            let style = g.pen_style.get_or_init(|| {
                factory
                    .CreateStrokeStyle(
                        &D2D1_STROKE_STYLE_PROPERTIES {
                            startCap: D2D1_CAP_STYLE_ROUND,
                            endCap: D2D1_CAP_STYLE_ROUND,
                            lineJoin: D2D1_LINE_JOIN_ROUND,
                            miterLimit: 2.,
                            ..Default::default()
                        },
                        None,
                    )
                    .ok()
            });
            let path = factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(at(0), D2D1_FIGURE_BEGIN_HOLLOW);
            for k in 1..self.points.len() {
                sink.AddLine(at(k));
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            g.context
                .DrawGeometry(&path, &g.brush, width, style.as_ref());
        }
        Ok(())
    }
}
impl App {
    // A barra flutua ao lado da ferramenta escolhida.
    pub(super) fn pen_box(&self) -> BoxF {
        rect(
            80.,
            self.sidebar()
                + 2.
                + self.step_tool() * if self.tool == Tool::Marker { 9. } else { 8. },
            168.,
            40.,
        )
    }
    pub(super) fn pen_control(&mut self, p: Point) -> bool {
        if self.focus || !matches!(self.tool, Tool::Pen | Tool::Marker) {
            return false;
        }
        let b = self.pen_box();
        if !inside(p, b) {
            return false;
        }
        let k = usize::from(self.tool == Tool::Marker);
        let x = p.x - b.left as f64;
        if x < 62. {
            self.open_picker(b, self.pens[k].0, picker::Target::Pen(k));
        } else if x < 96. || x >= 126. {
            self.pens[k].1 = (self.pens[k].1 + if x < 96. { -1. } else { 1. }).clamp(1., 128.);
        }
        true
    }
    pub(super) fn pen_panel(&self) {
        if self.focus || self.menu || !matches!(self.tool, Tool::Pen | Tool::Marker) {
            return;
        }
        let k = usize::from(self.tool == Tool::Marker);
        let (ink, width) = self.pens[k];
        let b = self.pen_box();
        let g = &self.graphics;
        let x = b.left;
        let y = b.top + 20.;
        g.panel(b, self.settings.grain);
        g.divider(x + 49., b.top, 40.);
        g.dot(x + 23., y, 10., 0x858585);
        g.dot(x + 23., y, 9., ink.rgb);
        g.icon(x + 77., y, 8, 0xffffff);
        g.icon(x + 146., y, 7, 0xffffff);
        self.theme.text(
            g,
            &format!("{width:.0}"),
            rect(x + 99., b.top, 33., 40.),
            0,
            0xffffff,
        );
    }
    // A ferramenta permanece ativa para permitir uma sequência de traços.
    pub(super) fn begin_pen(&mut self, p: Point) {
        self.selection = None;
        self.selected.clear();
        let q = self.world(p);
        if self.tool == Tool::Eraser {
            let before = self.board().clone();
            self.erase(q, q);
            self.gesture = Some(Gesture::Erase { before, last: q });
        } else {
            let (ink, width) = self.pens[usize::from(self.tool == Tool::Marker)];
            self.gesture = Some(Gesture::Draw {
                points: vec![q],
                ink,
                width,
            });
        }
    }
    // Varre o deslocamento da borracha para alcançar também traços finos entre dois eventos.
    pub(super) fn erase(&mut self, a: Point, b: Point) {
        let tol = 5. / (self.camera.zoom / self.ui_scale);
        let steps = (((a - b).length() / tol).ceil() as usize).clamp(1, 4096);
        let ids: Vec<_> = self
            .board()
            .images
            .iter()
            .filter(|i| {
                !i.locked
                    && i.drawing.as_ref().is_some_and(|d| {
                        (0..=steps).any(|j| {
                            let q = a + (b - a) * (j as f64 / steps as f64);
                            i.frame().inset(q) >= -tol && d.touches(i, q, tol)
                        })
                    })
            })
            .map(|i| i.id)
            .collect();
        for id in ids {
            self.editor.board.delete_image(id);
        }
    }
    // Usa o mesmo filtro na prévia e no traço definitivo.
    pub(super) fn amostrar_traco(&self, points: &[Point], ink: Ink, width: f64) -> (Point, Point, Drawing) {
        if self.tool == Tool::Marker { Drawing::amostrar(points, ink, width, 0.18) }
        else { Drawing::build(points, ink, width) }
    }
    pub(super) fn finish_pen(&mut self, points: &[Point], ink: Ink, width: f64) {
        // Considera também laços que retornam ao ponto de partida.
        if !points.iter().any(|p| (*p-points[0]).length()*self.logical_camera().zoom >= 4.) { return; }
        let before = self.board().clone();
        let (p, s, d) = self.amostrar_traco(points, ink, width);
        let id = self.editor.board.add_image(p, s);
        let i = self.editor.board.image_mut(id).unwrap();
        i.asset = 0;
        i.drawing = Some(Arc::new(d));
        self.commit(before, Assets::new());
    }
}
