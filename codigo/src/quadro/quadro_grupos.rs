//! Geometria coletiva calculada a partir do estado inicial do gesto.
use super::*;

// Mede as pontas e os cantos nos eixos do grupo, sem acumular caixas alinhadas à tela.
pub(super) fn frame(b: &Board, ids: &BTreeSet<Id>) -> Option<Frame> {
    if ids.len() < 2 {
        return None;
    }
    let first = b.image(*ids.first()?)?;
    if first.group == 0 {
        return None;
    }
    let axis = Frame::new(Point::default(), Point::default(), first.group_angle);
    let mut lo = Point::new(f64::INFINITY, f64::INFINITY);
    let mut hi = lo * (-1.);
    let mut include = |q: Point| {
        let p = axis.undo(q - first.position);
        lo.x = lo.x.min(p.x);
        lo.y = lo.y.min(p.y);
        hi.x = hi.x.max(p.x);
        hi.y = hi.y.max(p.y);
    };
    for i in &b.images {
        if ids.contains(&i.id) != (i.group == first.group) {
            return None;
        }
        if i.group != first.group {
            continue;
        }
        let f = i.frame();
        if let Some(s) = i.shape {
            let (a, b) = s.ends(i.position, i.size);
            include(a);
            include(b);
            if let Some(bend) = s.bend {
                for p in connections::curve(a,b,bend) { include(p); }
            }
        } else if i.loose() {
            include(f.center);
        } else {
            for x in [-f.half.x, f.half.x] {
                for y in [-f.half.y, f.half.y] {
                    include(f.center + f.turn(Point::new(x, y)));
                }
            }
        }
    }
    let h = (hi - lo) / 2.;
    Some(Frame {
        center: first.position + axis.turn((hi + lo) / 2.),
        half: Point::new(h.x.max(0.001), h.y.max(0.001)),
        ..axis
    })
}
// Recalcula a partir do começo do gesto para não acumular arredondamento.
pub(super) fn escala_pino(i:&mut Image, old:&Image, escala:f64) {
    if let (Some(pin),Some(base))=(&mut i.pin,&old.pin) {
        pin.size=(base.size*escala).clamp(4.,256.);
    }
    for ((_, pin), (_, base)) in i.pinos_extras.iter_mut().zip(&old.pinos_extras) {
        pin.size = (base.size * escala).clamp(4., 256.);
    }
    if i.loose() && let Some(pin)=&i.pin {
        let lado=Point::new(pin.size,pin.size);
        i.position=i.position+(i.size-lado)/2.;
        i.size=lado;
    }
}
fn wrap(a: f64) -> f64 {
    (a + 180.).rem_euclid(360.) - 180.
}
// A geometria dos desenhos é local à caixa. Escala e giro da caixa levam os pontos e a espessura juntos.
fn apply(out: &mut Board, b: &Board, ids: &BTreeSet<Id>, pivot: Point, scale: f64, angle: f64) {
    let mut axis = Frame::new(Point::default(), Point::default(), angle);
    if angle % 90. == 0. {
        axis.sin = axis.sin.round();
        axis.cos = axis.cos.round();
    }
    let point = |p: Point| pivot + axis.turn(p - pivot) * scale;
    for (i, old) in out.images.iter_mut().zip(&b.images) {
        if !ids.contains(&i.id) {
            continue;
        }
        *i = old.clone();
        if angle == 0. && scale == 1. {
            continue;
        }
        i.group_angle = wrap(old.group_angle + angle);
        for (_, a) in &mut i.inner {
            *a = wrap(*a + angle);
        }
        if let Some(s) = old.shape {
            let (a, b) = s.ends(old.position, old.size);
            i.stretch(point(a), point(b), false, false);
            i.shape.as_mut().unwrap().bend = s.bend.map(|d| axis.turn(d) * scale);
        } else {
            if !old.loose() {
                i.size = old.size * scale;
                i.rotation = wrap(old.angle() + angle);
            }
            i.position = point(old.frame().center) - i.size / 2.;
            if angle == 0. { escala_pino(i,old,scale); }
            if scale != 1.
                && let Some(t) = &mut i.text
            {
                for run in &mut Arc::make_mut(t).runs {
                    run.style.size = (run.style.size as f64 * scale + 1e-10)
                        .round()
                        .clamp(1., 2048.) as u16;
                }
            }
        }
    }
    let pontas = b.pontas(ids);
    for (c, old) in out.cords.iter_mut().zip(&b.cords) {
        if pontas.contains(&c.from) && pontas.contains(&c.to) {
            c.bend = axis.turn(old.bend) * scale;
            if angle == 0. { c.width=(old.width*scale).clamp(1.,80.); }
        }
    }
}
impl App {
    // Usa o mesmo histórico dos gestos individuais. O canto oposto permanece fixo no mundo.
    pub(super) fn drag_group(&mut self, world: Point, shift: bool) -> bool {
        let Some(gesture) = &self.gesture else {
            return false;
        };
        let (Gesture::Rotate { before, .. } | Gesture::Resize { before, .. }) = gesture else {
            return false;
        };
        let Some(f) = frame(before, &self.selected) else {
            return false;
        };
        match gesture {
            Gesture::Rotate { start, id, .. } => {
                let d = world - f.center;
                if d.length() * (self.camera.zoom / self.ui_scale) < 2. {
                    return true;
                }
                let base = before.image(*id).unwrap().group_angle;
                let mut angle = base + (d.y.atan2(d.x) - start).to_degrees();
                if shift {
                    angle = (angle / 15.).round() * 15.;
                }
                apply(
                    &mut self.editor.board,
                    before,
                    &self.selected,
                    f.center,
                    1.,
                    wrap(angle - base),
                );
            }
            Gesture::Resize { start, anchor, .. } => {
                // As alças de tela são f32. Só usamos o sinal para obter os cantos exatos em f64.
                let sign = *start - *anchor;
                let half = Point::new(f.half.x.copysign(sign.x), f.half.y.copysign(sign.y));
                let v = half * 2.;
                let pivot = f.center - f.turn(half);
                let d = f.undo(world - pivot);
                let len = v.x * v.x + v.y * v.y;
                if len > 0. {
                    let k = ((d.x * v.x + d.y * v.y) / len).max(2. / len.sqrt());
                    if k.is_finite() {
                        apply(&mut self.editor.board, before, &self.selected, pivot, k, 0.);
                    }
                }
            }
            _ => unreachable!(),
        }
        true
    }
}
