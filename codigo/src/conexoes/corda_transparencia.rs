//! Mascara só os pixels da conexão. A geometria continua disponível para a seleção.
use super::*;
use std::mem::ManuallyDrop;
use windows::{
    Win32::Graphics::Direct2D::{Common::*, *},
    core::Interface,
};
use windows_numerics::Vector2;

const RADIUS_PX: f32 = 80.;
const EDGE_PX: f32 = 12.;
// Cada ponta acompanha apenas a opacidade de seu próprio pino.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct End {
    pub center: Point,
    pub size: f64,
    pub alpha: f32,
}
impl End {
    fn at(self, p: Point, scale: f32) -> f32 {
        let u = (((p - self.center).length() - self.size) as f32 * scale / EDGE_PX).clamp(0., 1.);
        self.alpha + (1. - self.alpha) * u * u * (3. - 2. * u)
    }
}
const MIN_ALPHA: f32 = 0.25;
const IN_SECONDS: f32 = 0.085;
const OUT_SECONDS: f32 = 0.14;
const LEVELS: usize = 24;

// Calcula a transparência local pela distância ao cursor.
fn opacity(distance: f32, amount: f32) -> f32 {
    let u = (distance / RADIUS_PX).clamp(0., 1.);
    let smooth = u * u * (3. - 2. * u);
    1. - (1. - MIN_ALPHA) * amount * (1. - smooth)
}
// Uma amostra extra evita que a interpolação traga pixels opacos para dentro do papel.
const PASSO_MASCARA: u32 = 4;
const FOLGA_PX: f32 = EDGE_PX + PASSO_MASCARA as f32;
#[derive(Clone, Copy, PartialEq)]
struct Area {
    id: Id,
    frame: Frame,
    amount: f32,
}
impl Area {
    fn alpha(&self, p: Point, scale: f32) -> f32 {
        let d = self.frame.inset(p) as f32;
        let u = ((d * scale + FOLGA_PX) / EDGE_PX).clamp(0., 1.);
        1. - (1. - MIN_ALPHA) * self.amount * u * u * (3. - 2. * u)
    }
}
#[derive(Default)]
struct Spot {
    center: Point,
    amount: f32,
}
#[derive(Default)]
pub(super) struct Hover {
    strength: f32,
    areas: Vec<Area>,
    masks: HashMap<Id, ID2D1Brush>,
    spots: HashMap<Id, Spot>,
    brushes: HashMap<usize, ID2D1RadialGradientBrush>,
    last: Option<Instant>,
    pub animating: bool,
}
impl Hover {
    // Descarta dados transitórios para evitar reutilização indevida.
    pub fn clear(&mut self) {
        self.areas.clear();
        self.masks.clear();
        self.spots.clear();
        self.last = None;
        self.animating = false;
    }
    // Atualiza a transição de transparência pelo tempo decorrido.
    fn advance(&mut self, target: Option<Id>, pos: Point, dt: f32) {
        if let Some(id) = target {
            self.spots.entry(id).or_default().center = pos;
        }
        self.animating = false;
        self.spots.retain(|&id, spot| {
            if Some(id) == target {
                spot.amount = (spot.amount + dt / IN_SECONDS).min(1.);
            } else {
                spot.amount = (spot.amount - dt / OUT_SECONDS).max(0.);
            }
            self.animating |= spot.amount > 0. && spot.amount < 1.;
            spot.amount > 0.
        });
    }
    // A ponta do próprio pino pode ficar exatamente sobre a borda.
    pub fn pin_alpha(&self, id: Id, tip: Point) -> f32 {
        self.areas
            .iter()
            .filter(|r| r.id == id || r.frame.inset(tip) >= 0.)
            .map(|r| 1. - self.strength * r.amount)
            .fold(1., f32::min)
    }
    // Combina os dois efeitos pelo mínimo para não escurecer duas vezes a mesma fibra.
    // Uma máscara compartilhada cobre todas as cordas sem foco radial.
    fn area_mask(&mut self, g: &Graphics, id: Id, ends: &[End; 2]) -> Option<ID2D1Brush> {
        let spot = self.spots.get(&id);
        let key = if spot.is_some() || ends.iter().any(|e| e.alpha < 1.) {
            id
        } else {
            0
        };
        if let Some(m) = self.masks.get(&key) {
            return Some(m.clone());
        }
        let step = PASSO_MASCARA as f32 / g.scale;
        let w = g.width.div_ceil(PASSO_MASCARA) + 1;
        let h = g.height.div_ceil(PASSO_MASCARA) + 1;
        let mut bytes = vec![255; (w * h * 4) as usize];
        let mut paint = |a: Point, b: Point, f: &dyn Fn(Point) -> f32| {
            for y in (a.y / step as f64) as u32..h.min((b.y / step as f64).ceil() as u32) {
                for x in (a.x / step as f64) as u32..w.min((b.x / step as f64).ceil() as u32) {
                    let p = Point::new(
                        (x as f64 + 0.5) * step as f64,
                        (y as f64 + 0.5) * step as f64,
                    );
                    let i = ((y * w + x) * 4) as usize;
                    let c = bytes[i].min((f(p) * 255.).round() as u8);
                    bytes[i..i + 4].fill(c);
                }
            }
        };
        for r in &self.areas {
            let (a, s) = r.frame.bounds();
            let folga = (FOLGA_PX / g.scale) as f64;
            let pad = Point::new(folga, folga);
            paint(a - pad, a + s + pad, &|p| 1.-(1.-r.alpha(p, g.scale))*self.strength/(1.-MIN_ALPHA));
        }
        for e in ends.iter().filter(|e| e.alpha < 1.) {
            let d = e.size + (EDGE_PX / g.scale) as f64;
            let pad = Point::new(d, d);
            paint(e.center - pad, e.center + pad, &|p| e.at(p, g.scale));
        }
        if let Some(s) = spot {
            let d = (RADIUS_PX / g.scale) as f64;
            let pad = Point::new(d, d);
            paint(s.center - pad, s.center + pad, &|p| {
                opacity((p - s.center).length() as f32 * g.scale, s.amount*self.strength/(1.-MIN_ALPHA))
            });
        }
        let bitmap = g
            .upload(&crate::media::Pixels {
                bytes,
                w,
                h,
                original: Point::new(w as _, h as _),
            })
            .ok()?;
        unsafe {
            let brush = g.context.CreateBitmapBrush(&bitmap, None, None).ok()?;
            brush.SetTransform(&windows_numerics::Matrix3x2 {
                M11: step,
                M22: step,
                ..Default::default()
            });
            let mask = brush.cast::<ID2D1Brush>().ok()?;
            self.masks.insert(key, mask.clone());
            Some(mask)
        }
    }
    // Prepara o contexto gráfico para a próxima camada.
    // Só cria uma camada quando a corda pode cruzar a região esmaecida.
    // Usa todos os pontos para incluir curvas e o balanço do barbante.
    fn cruza_area(&self, caminho: &[Point], margem: f64) -> bool {
        if self.areas.is_empty() { return false; }
        let mut min = caminho[0];
        let mut max = min;
        for p in &caminho[1..] {
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x);
            max.y = max.y.max(p.y);
        }
        self.areas.iter().any(|area| {
            let (a,s) = area.frame.bounds();
            min.x <= a.x+s.x+margem && max.x >= a.x-margem &&
            min.y <= a.y+s.y+margem && max.y >= a.y-margem
        })
    }
    pub fn begin(&mut self, g: &Graphics, id: Id, alpha: f32, ends: [End; 2], caminho: &[Point], largura: f64) -> bool {
        // Folga para o filtro da máscara, antialiasing e contorno da seleção.
        let margem = largura + 2. + (FOLGA_PX + PASSO_MASCARA as f32) as f64 / g.scale as f64;
        if (ends.iter().any(|e| e.alpha < 1.) || self.cruza_area(caminho, margem)
            || (!self.areas.is_empty() && self.spots.contains_key(&id)))
            && let Some(mask) = self.area_mask(g, id, &ends)
        {
            unsafe {
                let mut params = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: rect(
                        0.,
                        0.,
                        g.width as f32 / g.scale,
                        g.height as f32 / g.scale,
                    ),
                    opacity: alpha,
                    opacityBrush: ManuallyDrop::new(Some(mask)),
                    ..Default::default()
                };
                g.context.PushLayer(&params, None);
                ManuallyDrop::drop(&mut params.opacityBrush);
            }
            return true;
        }
        if !self.spots.contains_key(&id) && alpha < 1. {
            unsafe {
                g.context.PushLayer(
                    &D2D1_LAYER_PARAMETERS1 {
                        contentBounds: rect(
                            0.,
                            0.,
                            g.width as f32 / g.scale,
                            g.height as f32 / g.scale,
                        ),
                        opacity: alpha,
                        ..Default::default()
                    },
                    None,
                );
            }
            return true;
        }
        let Some(spot) = self.spots.get(&id) else {
            return false;
        };
        let level = (spot.amount * LEVELS as f32).round() as usize;
        if level == 0 && alpha == 1. {
            return false;
        }
        unsafe {
            let brush = match self.brushes.entry(level) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let stops: [D2D1_GRADIENT_STOP; 17] = std::array::from_fn(|i| {
                        let t = i as f32 / 16.;
                        D2D1_GRADIENT_STOP {
                            position: t,
                            color: color(
                                1.,
                                1.,
                                1.,
                                opacity(t * RADIUS_PX, level as f32 / LEVELS as f32*self.strength/(1.-MIN_ALPHA)),
                            ),
                        }
                    });
                    let target: &ID2D1RenderTarget = &g.context;
                    let Ok(colors) = target.CreateGradientStopCollection(
                        &stops,
                        D2D1_GAMMA_1_0,
                        D2D1_EXTEND_MODE_CLAMP,
                    ) else {
                        return false;
                    };
                    let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        radiusX: RADIUS_PX,
                        radiusY: RADIUS_PX,
                        ..Default::default()
                    };
                    let Ok(b) = target.CreateRadialGradientBrush(&props, None, &colors) else {
                        return false;
                    };
                    e.insert(b)
                }
            };
            brush.SetRadiusX(RADIUS_PX / g.scale);
            brush.SetRadiusY(RADIUS_PX / g.scale);
            brush.SetCenter(Vector2 {
                X: spot.center.x as f32,
                Y: spot.center.y as f32,
            });
            let Ok(mask) = brush.cast::<ID2D1Brush>() else {
                return false;
            };
            let mut params = D2D1_LAYER_PARAMETERS1 {
                contentBounds: rect(0., 0., g.width as f32 / g.scale, g.height as f32 / g.scale),
                opacity: alpha,
                opacityBrush: ManuallyDrop::new(Some(mask)),
                ..Default::default()
            };
            g.context.PushLayer(&params, None);
            ManuallyDrop::drop(&mut params.opacityBrush);
        }
        true
    }
}
impl App {
    // Anima a área do elemento superior e o foco radial independente.
    pub(super) fn update_hover(&mut self) {
        let strength=if self.settings.fade {self.settings.intensity.min(100) as f32/100.} else {0.};
        let h=self.hover.get_mut();
        if h.strength!=strength {
            h.strength=strength;
            h.masks.clear();
            h.brushes.clear();
        }
        if self.offscreen || strength==0. || self.home()
            || self.modal()
            || matches!(
                self.gesture,
                Some(
                    Gesture::Rotate { .. }
                        | Gesture::Vector { .. }
                        | Gesture::Connect(_)
                        | Gesture::Relink { .. }
                        | Gesture::Move { .. }
                        | Gesture::Duplicate { .. }
                        | Gesture::Adjust { .. }
                        | Gesture::Resize { .. }
                )
            )
        {
            self.hover.get_mut().clear();
            return;
        }
        let hit = if self.gesture.is_none()
            && !self.menu
            && !self.cord_menu
            && self.popup == 0
            && self.cursor.x >= 0.
        {
            self.cord_near(self.cursor,8.)
        } else {
            None
        };
        // A ordem inversa segue a pintura, inclusive com o editor de texto aberto.
        // Mantém a máscara sobre o texto enquanto o ponteiro estiver fora.
        let target = if let Some(i)=self.writing.as_ref().and_then(|e|self.board().image(e.id)) {
            let (a,s)=self.image_bounds(i);
            Some(Area{id:i.id,frame:Frame::new(a,s,i.angle()),amount:0.})
        } else if self.gesture.is_none()
            && !self.menu
            && !self.cord_menu
            && self.popup == 0
            && self.cursor.x >= 0.
        {
            self.board()
                .images
                .iter()
                .rev()
                .filter(|i| !i.loose())
                .find_map(|i| {
                    let (a, s) = self.image_bounds(i);
                    self.vector_hit(i, self.cursor, a, s).then_some(Area {
                        id: i.id,
                        frame: Frame::new(a, s, i.angle()),
                        amount: 0.,
                    })
                })
                .filter(|r| self.board().image(r.id).is_some_and(|i| i.shape.is_none()))
        } else {
            None
        };
        let camera = self.logical_camera();
        let vista = self.view();
        let quadro = &self.editor.board;
        let h = self.hover.get_mut();
        let now = Instant::now();
        let dt = h
            .last
            .replace(now)
            .map_or(0.008, |t| (now - t).as_secs_f32().clamp(0.0001, 0.016));
        let old = h.areas.clone();
        h.advance(hit, self.cursor, dt);
        if let Some(t) = target
            && !h.areas.iter().any(|r| r.id == t.id)
        {
            h.areas.push(t);
        }
        h.areas.retain_mut(|r| {
            if let Some(t) = target.filter(|t| t.id == r.id) {
                r.frame = t.frame;
                r.amount = (r.amount + dt / IN_SECONDS).min(1.);
            } else {
                // A área que desaparece também acompanha a câmera. Uma área antiga
                // em pixels de tela poderia cobrir centenas de pinos ao afastar.
                let Some(i) = quadro.image(r.id) else { return false };
                r.frame = Frame::new(camera.screen(i.position, vista), i.size * camera.zoom, i.angle());
                r.amount = (r.amount - dt / OUT_SECONDS).max(0.);
            }
            h.animating |= r.amount > 0. && r.amount < 1.;
            r.amount > 0.
        });
        if old != h.areas {
            h.masks.clear();
        } else {
            h.masks.retain(|&id, _| id == 0);
        }
    }
}

#[test]
// Teste de regressão de transparência radial das cordas com verificação das condições esperadas.
fn smooth_radius_and_fade() {
    assert_eq!(opacity(0., 1.), 0.25);
    assert_eq!(opacity(40., 1.), 0.625);
    assert_eq!(opacity(80., 1.), 1.);
    assert_eq!(opacity(200., 1.), 1.);
    assert_eq!(opacity(0., 0.), 1.);
    let mut h = Hover::default();
    let p = Point::new(101., 300.);
    h.advance(Some(2), p, IN_SECONDS / 2.);
    assert_eq!(h.spots[&2].amount, 0.5);
    assert!(h.animating);
    h.advance(Some(2), p * 2., IN_SECONDS);
    assert_eq!(h.spots[&2].center, p * 2.);
    assert!(!h.animating);
    h.advance(None, Point::default(), OUT_SECONDS / 2.);
    assert_eq!(h.spots[&2].amount, 0.5);
    h.advance(None, p, OUT_SECONDS);
    assert!(!h.animating && h.spots.is_empty());
}

// Amostra uma corda cruzando os dois limites e o centro da nota.
#[test]
fn trecho_na_area() {
    let a = Area {
        id: 1,
        frame: Frame::new(Point::new(10., 20.), Point::new(80., 60.), 0.),
        amount: 1.,
    };
    assert_eq!(
        [-6., 0., 10., 16., 50., 84., 90., 100., 110.].map(|x| a.alpha(Point::new(x, 40.), 1.)),
        [1., 0.625, 0.25, 0.25, 0.25, 0.25, 0.25, 0.625, 1.]
    );
    assert_eq!(a.alpha(Point::new(5., 40.), 2.), 0.625);
}

// O trecho visível segue a diagonal, sem esmaecer os cantos vazios da envolvente.
#[test]
fn barbante_rente_ao_papel() {
    for giro in [0., 37., 90.] {
        let a = Area { id: 1, frame: Frame::new(Point::default(), Point::new(300., 200.), giro), amount: 1. };
        for escala in [1., 1.25, 1.5, 2.] {
            for x in -140..=140 {
                let local = Point::new(x as f64, -100. + (x+140) as f64 * 0.03);
                assert_eq!(a.alpha(a.frame.center + a.frame.turn(local), escala), MIN_ALPHA);
            }
        }
    }
}

#[test]
fn giro_mascara() {
    let a = Area {
        id: 1,
        frame: Frame::new(Point::new(-90., -20.), Point::new(180., 40.), 45.),
        amount: 1.,
    };
    assert_eq!(a.alpha(Point::new(44., 44.), 1.), MIN_ALPHA);
    assert_eq!(a.alpha(Point::new(44., -44.), 1.), 1.);
    assert!((a.alpha(a.frame.turn(Point::new(12., 30.)), 1.) - 0.625).abs() < 1e-5);
}

// Raio em tela, transição em pixels físicos, sem influência da outra extremidade.
#[test]
fn ponta06() {
    let e = End {
        center: Point::new(140., 90.),
        size: 36.,
        alpha: 0.25,
    };
    for scale in [1., 1.25, 1.5] {
        for (d, expected) in [(0., 0.25), (6., 0.625), (12., 1.)] {
            assert!(
                (e.at(e.center + Point::new(0., 36. + d / scale as f64), scale) - expected).abs()
                    < 1e-5
            );
        }
    }
    assert_eq!(e.at(e.center, 1.), 0.25);
}

// Uma curva pode entrar na área pelo meio mesmo com as duas pontas fora.
#[test]
fn mascara_local_da_corda() {
    let p = Point::new;
    let mut h = Hover::default();
    h.areas.push(Area { id:1, frame:Frame::new(p(100.,100.),p(60.,60.),30.), amount:1. });
    assert!(!h.cruza_area(&[p(0.,0.),p(200.,0.)],10.));
    assert!(h.cruza_area(&[p(0.,0.),p(130.,130.),p(200.,0.)],10.));
    assert!(h.cruza_area(&[p(0.,80.),p(200.,80.)],12.));
}
