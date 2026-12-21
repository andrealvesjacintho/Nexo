// Fibras procedurais sem textura externa.
use super::*;
use crate::{
    media::Pixels,
    rope::{self, Rope},
};
use windows::Win32::Graphics::Direct2D::*;
use windows_numerics::{Matrix3x2, Vector2};
/// Textura contínua de fio trançado com reflexos e fibras soltas.
// Teste de regressão de fibras procedurais sem textura externa com verificação das condições esperadas.
fn tile(c: u32) -> Pixels {
    let (w, h) = (512, 48);
    let mut bytes = vec![0; w * h * 4];
    let mut seed = 43u32;
    for y in 0..h {
        for x in 0..w {
            let v = (y as f64 + 0.5) / 24. - 1.;
            let u = std::f64::consts::TAU * x as f64 / 512.;
            let phase = 12. * u + 3.2 * v + 0.11 * (u * 24. + v * 4.).sin();
            let strand = 0.5 + 0.5 * phase.cos();
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let fuzz = (seed >> 16) as f64 / 65535. - 0.5;
            let edge = 0.78 + 0.082 * strand + 0.035 * (u * 17. + v * 76.).cos() + 0.07 * fuzz;
            let fibers = 0.05 * (phase * 7. + v * 56.).cos() + 0.06 * (phase * 4. + v * 35.).sin();
            let alpha = ((edge - v.abs()) * 19.).clamp(0., 1.);
            let light =
                (0.55 + 0.47 * strand + fibers - v * 0.18 - v * v * 0.35 + 0.15 * fuzz).max(0.12);
            let glint = (1. - ((v + 0.29) * 4.).abs()).max(0.) * strand * 55.;
            let pix = &mut bytes[(y * w + x) * 4..][..4];
            for (i, b) in pix[..3].iter_mut().enumerate() {
                *b = ((light * ((c >> (8 * i)) & 255) as f64 + glint).min(255.) * alpha) as u8;
            }
            pix[3] = (alpha * 255.) as u8;
        }
    }
    Pixels {
        bytes,
        w: w as u32,
        h: h as u32,
        original: Point::new(w as f64, h as f64),
    }
}
impl App {
    // Aplica a textura ao longo dos segmentos.
    pub(super) fn fiber(&self, path: &[Point], width: f32, c: u32) {
        let g = &self.graphics;
        if width < 1.6 {
            for w in path.windows(2) {
                g.line(w[0], w[1], rgb(c), width);
            }
            return;
        }
        let mut cache = self.rope_brushes.borrow_mut();
        unsafe {
            let brush = match cache.entry(c) {
                std::collections::hash_map::Entry::Occupied(v) => v.into_mut(),
                std::collections::hash_map::Entry::Vacant(v) => {
                    let Ok(b) = g.upload(&tile(c)) else {
                        return;
                    };
                    let props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
                        extendModeX: D2D1_EXTEND_MODE_WRAP,
                        extendModeY: D2D1_EXTEND_MODE_CLAMP,
                        interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
                    };
                    let Ok(brush) = g.context.CreateBitmapBrush(&b, Some(&props), None) else {
                        return;
                    };
                    v.insert(brush)
                }
            };
            let scale = width / 40.;
            let mut offset = 0.;
            // Agrupa curvas quase retas apenas na passagem de textura.
            let mut start = 0;
            while start + 1 < path.len() {
                let mut end = start + 1;
                while end + 1 < path.len() && end - start < 5 {
                    let a = path[start];
                    let d = path[end + 1] - a;
                    let limit = 0.45_f64.powi(2) * (d.x * d.x + d.y * d.y);
                    if limit == 0.
                        || path[start + 1..=end].iter().any(|&p| {
                            let v = p - a;
                            (d.x * v.y - d.y * v.x).powi(2) > limit
                                || v.x * d.x + v.y * d.y < 0.
                                || v.x * d.x + v.y * d.y > d.x * d.x + d.y * d.y
                        })
                    {
                        break;
                    }
                    end += 1;
                }
                let w = [path[start], path[end]];
                start = end;
                let d = w[1] - w[0];
                let len = d.length() as f32;
                if len < 0.001 {
                    continue;
                }
                let (cos, sin) = (d.x as f32 / len, d.y as f32 / len);
                let x = w[0].x as f32;
                let y = w[0].y as f32;
                brush.SetTransform(&Matrix3x2 {
                    M11: cos * scale,
                    M12: sin * scale,
                    M21: -sin * scale,
                    M22: cos * scale,
                    M31: x - cos * offset + sin * 24. * scale,
                    M32: y - sin * offset - cos * 24. * scale,
                });
                let extra = (width * 0.10).max(0.4);
                g.context.DrawLine(
                    Vector2 {
                        X: x - extra * cos,
                        Y: y - extra * sin,
                    },
                    Vector2 {
                        X: w[1].x as f32 + extra * cos,
                        Y: w[1].y as f32 + extra * sin,
                    },
                    &*brush,
                    48. * scale,
                    None,
                );
                offset = (offset + len) % (scale * 512.);
            }
        }
    }
    // Ajusta as simulações às ligações atuais.
    pub(super) fn sync_ropes(&mut self) {
        if !self.settings.physics {
            self.ropes.clear();
            self.active = false;
            return;
        }
        let board = &self.editor.board;
        let mut anchors = self.anchor_cache.borrow_mut();
        anchors.clear();
        anchors.extend(
            board
                .images
                .iter()
                .filter_map(|i| Some((i.id, board.knot(i)?))),
        );
        for r in self.ropes.values_mut() {
            r.visible = false;
        }
        let zoom = self.camera.zoom / self.ui_scale;
        for c in board.cords.iter().filter(|c| c.rope) {
            let (Some(&a), Some(&b)) = (anchors.get(&c.from), anchors.get(&c.to)) else {
                continue;
            };
            let p = self.screen(a);
            let q = self.screen(b);
            let v = self.view();
            let m = (rope::sag(a, b) + c.width) * zoom + 40.;
            if p.x.min(q.x) > v.x + m
                || p.y.min(q.y) > v.y + m
                || p.x.max(q.x) < -m
                || p.y.max(q.y) < -m
            {
                continue;
            }
            let n = rope::detail(a, b, zoom);
            let r = self.ropes.entry(c.id).or_insert_with(|| Rope::new(a, b, n));
            if n.abs_diff(r.points.len() - 1) > 5 && r.asleep {
                *r = Rope::new(a, b, n);
            }
            r.visible = true;
            r.anchor(a, b);
            if !r.asleep && !self.active {
                self.active = true;
                self.clock = Instant::now();
                self.acc = 0.;
            }
        }
        self.ropes.retain(|_, r| r.visible);
    }
    // Avança a física pelo relógio até o repouso.
    pub(super) fn animate(&mut self) -> bool {
        if !self.active {
            return false;
        }
        let now = Instant::now();
        self.acc += (now - self.clock).as_secs_f64().min(rope::STEP * 6.);
        self.clock = now;
        if self.acc < rope::STEP {
            return false;
        }
        while self.acc >= rope::STEP {
            for r in self.ropes.values_mut() {
                r.step();
            }
            self.acc -= rope::STEP;
        }
        self.active = self.ropes.values().any(|r| !r.asleep);
        true
    }
}
#[test]
// Teste de regressão de fibras procedurais sem textura externa com verificação das condições esperadas.
fn texture_has_transparent_edges() {
    let data = tile(0xdc2427);
    assert!(data.bytes[..2048].iter().all(|&c| c == 0));
    assert!(data.bytes[2048 * 24..2048 * 25].iter().any(|&c| c == 255));
}
