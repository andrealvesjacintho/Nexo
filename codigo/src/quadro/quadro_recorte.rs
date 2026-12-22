//! Recorte não destrutivo. A área de trabalho fica fora do quadro até a confirmação.
use super::*;
use crate::model::Crop;
#[derive(Clone, Copy)]
pub(super) struct Session {
    pub id: Id,
    pub area: Crop,
}
impl Graphics {
    // Converte as frações para a resolução real do bitmap, inclusive o reduzido da biblioteca.
    pub(super) fn photo(&self, pic: &ID2D1Bitmap1, b: BoxF, alpha: f32, crop: Option<Crop>, radius: f64) {
        use std::mem::ManuallyDrop;
        use windows::{core::Interface, Win32::Graphics::Direct2D::*};
        let radius = (radius as f32).clamp(0., 0.5) * (b.right-b.left).min(b.bottom-b.top);
        unsafe {
            let mask = (radius > 0.).then(|| {
                self.context.GetFactory()?.CreateRoundedRectangleGeometry(
                    &D2D1_ROUNDED_RECT { rect: b, radiusX: radius, radiusY: radius }
                )?.cast::<ID2D1Geometry>()
            }).and_then(Result::ok);
            if let Some(mask) = mask {
                let mut layer = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: b,
                    geometricMask: ManuallyDrop::new(Some(mask)),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: windows_numerics::Matrix3x2::identity(),
                    opacity: 1.,
                    ..Default::default()
                };
                self.context.PushLayer(&layer, None::<&ID2D1Layer>);
                ManuallyDrop::drop(&mut layer.geometricMask);
                self.photo_rect(pic, b, alpha, crop);
                self.context.PopLayer();
            } else {
                self.photo_rect(pic, b, alpha, crop);
            }
        }
    }
    fn photo_rect(&self, pic: &ID2D1Bitmap1, b: BoxF, alpha: f32, crop: Option<Crop>) {
        let Some(c) = crop else {
            return self.bitmap(pic, b, alpha);
        };
        unsafe {
            let size = pic.GetSize();
            let src = rect(
                c.a.x as f32 * size.width,
                c.a.y as f32 * size.height,
                (c.b.x - c.a.x) as f32 * size.width,
                (c.b.y - c.a.y) as f32 * size.height,
            );
            self.context.DrawBitmap(
                pic,
                Some(&b),
                alpha,
                windows::Win32::Graphics::Direct2D::D2D1_INTERPOLATION_MODE_LINEAR,
                Some(&src),
                None,
            );
        }
    }
}
impl App {
    // A alça nasce ao lado do canto superior esquerdo e segue a rotação.
    pub(super) fn radius_handle(&self) -> Option<(Id, Frame, Point)> {
        if self.selected.len() != 1 { return None; }
        let (id, frame) = self.single_frame()?;
        let i = self.board().image(id)?;
        if i.group != 0 { return None; }
        if self.tool != Tool::Select || self.frozen_size() || i.asset == 0
            || i.shape.is_some() || i.text.is_some() || i.drawing.is_some()
            || frame.half.x.min(frame.half.y) < 12. {
            return None;
        }
        let half = frame.half.x.min(frame.half.y);
        let inset = (i.corner_radius * half * 2.).max(11.);
        Some((id, frame, frame.corner(0) + frame.turn(Point::new(inset, inset))))
    }

    pub fn cropping(&self) -> bool {
        self.cropper.is_some()
    }
    // Guarda o enquadramento atual para que Esc não gere uma alteração.
    pub(super) fn start_crop(&mut self, id: Id) {
        self.finish_edit();
        self.cancel_gesture();
        self.select_only(id);
        self.cropper = Some(Session {
            id,
            area: self.board().image(id).unwrap().crop.unwrap_or_default(),
        });
    }
    pub fn end_crop(&mut self, confirm: bool) {
        let Some(session) = self.cropper.take() else {
            return;
        };
        self.gesture = None;
        if confirm
            && let Some(i) = self.board().image(session.id)
            && !i.locked
            && i.crop.unwrap_or_default() != session.area
        {
            let before = self.board().clone();
            self.editor
                .board
                .image_mut(session.id)
                .unwrap()
                .apply_crop(session.area);
            self.commit(before, Assets::new());
        }
    }
    // O bitmap inteiro e as oito alças compartilham a transformação da câmera.
    fn crop_frame(&self, id: Id) -> Frame {
        let mut f = self.board().image(id).unwrap().full_photo();
        f.center = self.screen(f.center);
        f.half = f.half * (self.camera.zoom / self.ui_scale);
        f
    }
    fn crop_actions(&self, f: Frame) -> BoxF {
        let (p, s) = f.bounds();
        let v = self.view();
        rect(
            (f.center.x - 46.).clamp(8., (v.x - 100.).max(8.)) as _,
            (p.y + s.y + 15.).clamp(70., (v.y - 68.).max(70.)) as _,
            92.,
            40.,
        )
    }
    pub(super) fn crop_press(&mut self, p: Point) -> bool {
        let session = self.cropper.unwrap();
        let f = self.crop_frame(session.id);
        let r = self.crop_actions(f);
        if inside(p, r) {
            self.end_crop(p.x > r.left as f64 + 46.);
            return false;
        }
        let q = f.unproject(p) - (f.center - f.half);
        if let Some(k) = session
            .area
            .handles()
            .iter()
            .position(|&h| (Crop::scale(h, f.half * 2.) - q).length() < 10.)
        {
            self.gesture = Some(Gesture::Crop {
                start: session.area,
                alca: Some(k),
                origem: q,
            });
            return true;
        }
        // Fora da área mantida, confirma o recorte após testar as alças.
        let a = Crop::scale(session.area.a, f.half * 2.);
        let b = Crop::scale(session.area.b, f.half * 2.);
        if q.x < a.x || q.y < a.y || q.x > b.x || q.y > b.y {
            self.end_crop(true);
            return false;
        }
        self.gesture = Some(Gesture::Crop { start: session.area, alca: None, origem: q });
        true
    }
    pub(super) fn crop_drag(&mut self, p: Point, shift: bool) {
        if let (Some(session), Some(Gesture::Crop { start, alca, origem })) = (self.cropper, &self.gesture) {
            let f = self.crop_frame(session.id);
            let v = f.unproject(p) - (f.center - f.half);
            let uv = Point::new(v.x / (2. * f.half.x), v.y / (2. * f.half.y));
            self.cropper.as_mut().unwrap().area = if let Some(k) = alca {
                start.drag(*k, uv, shift)
            } else {
                // Limita o deslocamento no espaço local, preservando largura e altura.
                let d = v - *origem;
                let delta = Point::new(
                    (d.x / (2.*f.half.x)).clamp(-start.a.x, 1.-start.b.x),
                    (d.y / (2.*f.half.y)).clamp(-start.a.y, 1.-start.b.y));
                Crop { a: start.a + delta, b: start.b + delta }
            };
        }
    }
    pub(super) fn crop_overlay(&self) {
        let Some(session) = self.cropper else { return };
        let i = self.board().image(session.id).unwrap();
        let Some(pic) = self.bitmaps.get(&i.asset) else {
            return;
        };
        let g = &self.graphics;
        let f = self.crop_frame(i.id);
        let origin = f.center - f.half;
        let size = f.half * 2.;
        let local = |v| origin + Crop::scale(v, size);
        g.oriented(f, || {
            let full = area(origin, origin + size);
            let b = area(local(session.area.a), local(session.area.b));
            g.bitmap(pic, full, i.opacity);
            let shade = color(0., 0., 0., 0.68);
            for (x, y, right, bottom) in [
                (full.left, full.top, full.right, b.top),
                (full.left, b.bottom, full.right, full.bottom),
                (full.left, b.top, b.left, b.bottom),
                (b.right, b.top, full.right, b.bottom),
            ] {
                if right > x && bottom > y {
                    g.fill(rect(x, y, right - x, bottom - y), shade);
                }
            }
            g.outline(full, rgb(0x686868), 1.);
            g.outline(b, rgb(0xffffff), 1.5);
            for h in session.area.handles() {
                let q = local(h);
                g.round(
                    rect(q.x as f32 - 4., q.y as f32 - 4., 8., 8.),
                    2.,
                    0xffffff,
                    0x303030,
                );
            }
        });
        let r = self.crop_actions(f);
        g.panel(r, self.settings.grain);
        g.icon(r.left + 23., r.top + 20., 20, 0xffffff);
        g.icon(r.left + 69., r.top + 20., 22, 0xffffff);
    }
}
