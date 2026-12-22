// Um painel atende aos padrões da ferramenta e à edição de um ou mais pinos.
use super::*;
use crate::model::Ink;

// Clareia o realce no fundo escuro sem perder o matiz do pino.
fn realce_pino(cor: u32, base: u32, peso: u32) -> u32 {
    let canal = |n: u32| (base + ((cor >> n) & 255) * peso / 255) << n;
    canal(16) | canal(8) | canal(0)
}


impl App {
    pub(super) fn switch_pin(&mut self, id: Id) {
        let fresh = self
            .board()
            .image(id)
            .is_some_and(|i| i.pin.is_none() && i.inactive_pin.is_none());
        self.editor.board.toggle_pin(id);
        if fresh && let Some(p) = self.editor.board.image_mut(id).and_then(|i| i.pin.as_mut()) {
            *p = self.settings.pin.clone();
        }
    }
    pub(super) fn open_pins(&mut self, p: Point, defaults: bool) {
        self.menu = false;
        self.cord_menu = false;
        self.pin_context_id = None;
        self.popup = if defaults { 2 } else { 1 };
        // Só a ferramenta lateral usa coordenadas fixas de tela.
        self.pin_origin = if defaults { p } else { self.world(p) };
    }
    pub fn context_at(&mut self, p: Point) {
        if self.modal() || self.home() || self.busy() || self.dragging() || self.focus {
            return;
        }
        if self.menu && inside(p / self.menu_factor(), self.settings_rect()) {
            return;
        }
        self.finish_edit();
        self.popup = 0;
        self.cursor = p;
        let y = self.sidebar() + 6.;
        let step = self.step_tool();
        if inside(p, rect(16., y, 54., step * 12.)) {
            let slot = ((p.y - y as f64) / step as f64) as usize;
            if slot == 2 {
                self.open_pins(Point::new(80., p.y - 24.), true)
            } else if matches!(slot, 3 | 6..=11) {
                self.controls(p);
            }
            return;
        }
        self.menu = false;
        self.cord_menu = false;
        let hit = self.pin_at(p).or_else(|| {
            self.board()
                .images
                .iter()
                .rev()
                .find(|i| {
                    let (a, s) = self.image_bounds(i);
                    self.vector_hit(i, p, a, s)
                })
                .map(|i| i.id)
        });
        self.tool = Tool::Select;
        // A corda pintada por cima também aceita o menu contextual.
        if self.pin_at(p).is_none()
            && !hit.is_some_and(|i| self.selected.contains(&i))
            && let Some(id) = self.cord_at(p)
        {
            self.selected.clear();
            self.selection = Some(Selection::Cord(id));
            return;
        }
        if let Some(id) = hit {
            if !self.selected.contains(&id) {
                self.pick_unit(id, false)
            }
            if self.pins_now().next().is_some() {
                self.open_pins(p, false);
                self.pin_context_id = Some(id);
            }
        }
    }
    fn pins_now(&self) -> impl Iterator<Item = &Pin> {
        self.board()
            .images
            .iter()
            .filter(|i| self.selected.contains(&i.id) && !i.locked)
            .filter_map(|i| i.pin.as_ref())
    }
    fn first_pin(&self) -> Option<&Pin> {
        if self.popup == 2 {
            Some(&self.settings.pin)
        } else {
            self.pins_now().next()
        }
    }
    pub(super) fn pins_box(&self) -> BoxF {
        let v = self.view();
        // Desenho e clique seguem a mesma projeção da câmera.
        // Centraliza sobre a cabeça do pino clicado, inclusive em seleção múltipla.
        if self.popup == 1 && let Some(id) = self.pin_context_id
            && let Some(anchor) = self.board().pin_position(id)
            && let Some(pin) = self.board().image(id).and_then(|i| i.pin.as_ref())
        {
            let tip = self.screen(anchor);
            let scale = pin.size * self.camera.zoom / self.ui_scale / Pin::WIDTH;
            let x = tip.x + (Pin::HEAD.x - Pin::TIP.x) * scale - 106.;
            let above = tip.y - Pin::TIP.y * scale - 258.;
            let y = if above >= 8. { above } else { tip.y + 12. };
            return rect(x.clamp(8., (v.x - 220.).max(8.)) as _,
                y.clamp(8., (v.y - 254.).max(8.)) as _, 212., 246.);
        }
        let origin = if self.popup == 1 { self.screen(self.pin_origin) } else { self.pin_origin };
        let mut y = origin.y;
        if y + 254. > v.y {
            y -= 254.
        }
        rect(
            origin.x.clamp(8., (v.x - 220.).max(8.)) as _,
            y.clamp(8., (v.y - 254.).max(8.)) as _,
            212.,
            246.,
        )
    }
    fn edit_pins(&mut self, op: impl Fn(&mut Pin, bool)) {
        if self.popup == 2 {
            op(&mut self.settings.pin, false);
            write_settings(&self.library.folder, &self.settings);
            return;
        }
        let before = self.board().clone();
        for i in &mut self.editor.board.images {
            if i.locked || !self.selected.contains(&i.id) {
                continue;
            }
            let loose = i.loose();
            if let Some(pin) = &mut i.pin {
                op(pin, loose);
                if loose {
                    let next = Point::new(pin.size, pin.size);
                    i.position = i.position + (i.size - next) / 2.;
                    i.size = next;
                }
            }
        }
        if self.board() != &before {
            self.commit(before, Assets::new())
        }
    }
    pub(super) fn tint_pins(&mut self, c: Ink, rgb: bool, alpha: bool) {
        self.edit_pins(|p, _| {
            if rgb {
                p.color = c.rgb
            }
            if alpha {
                p.opacity = c.alpha
            }
        })
    }
    fn grid_uv(k: usize) -> Point {
        Point::new((k % 3) as f64 / 2., (k / 3) as f64 / 2.)
    }
    pub(super) fn click_pins(&mut self, p: Point) {
        let r = self.pins_box();
        let Some(pin) = self.first_pin().cloned() else {
            self.popup = 0;
            return;
        };
        if !inside(p, r) {
            self.popup = 0;
            return;
        }
        let x = p.x as f32 - r.left;
        let y = p.y as f32 - r.top;
        if y < 44. {
            match ((x / 42.) as usize).min(4) {
                4 => self.open_picker(
                    r,
                    Ink {
                        rgb: pin.color,
                        alpha: pin.opacity,
                    },
                    picker::Target::Pins,
                ),
                k @ (1 | 3) => self.edit_pins(|v, _| {
                    v.size = (pin.size + if k == 1 { -4. } else { 4. }).clamp(4., 256.)
                }),
                0 => self.edit_pins(|v, loose| {
                    if !loose {
                        v.auto = true;
                        v.offset = crate::model::top()
                    }
                }),
                _ => {}
            }
        } else {
            let Some(k) = (0..9).find(|&k| inside(p, Self::pin_cell(r, k))) else {
                return;
            };
            self.edit_pins(|v, loose| {
                if !loose {
                    v.auto = false;
                    v.offset = Self::grid_uv(k)
                }
            });
            self.popup = 0;
        }
    }
    pub(super) fn draw_pins_panel(&self) {
        if self.popup == 0 {
            return;
        }
        let Some(pin) = self.first_pin() else { return };
        let mixed =
            |diff: fn(&Pin, &Pin) -> bool| self.popup == 1 && self.pins_now().any(|p| diff(pin, p));
        let pos = mixed(|a, b| a.offset != b.offset || a.auto != b.auto);
        let r = self.pins_box();
        let (x, y) = (r.left, r.top);
        let g = &self.graphics;
        g.panel(r, self.settings.grain);
        for (k, icon) in [(1, 8), (3, 7), (0, 0)] {
            let cell = rect(x + 42. * k as f32 + 3., y + 4., 36., 36.);
            if inside(self.cursor, cell) || k == 0 && pin.auto && !pos {
                g.round(cell, 10., 0x292929, 0);
            }
            g.icon(cell.left + 18., y + 22., icon, 0xffffff);
        }
        g.dot(x + 189., y + 22., 11., 0x686868);
        g.dot(x + 189., y + 22., 10., pin.color);
        let cores_mistas = mixed(|a, b| a.color != b.color);
        let destaque = if cores_mistas { 0xaaaaaa } else { pin.color };
        if cores_mistas {
            // Uma única amostra cromática, compartilhada com o seletor.
            if let Some(wheel) = self.color_disc() {
                g.bitmap(wheel, rect(x + 179., y + 12., 20., 20.), 1.);
            }
        }
        let size = if mixed(|a, b| a.size != b.size) {
            "≠".to_owned()
        } else {
            format!("{:.0}", pin.size)
        };
        self.theme
            .text(g, &size, rect(x + 84., y, 42., 44.), 6, 0xffffff);
        for k in 0..9 {
            let cell = Self::pin_cell(r, k);
            let on = !pos && !pin.auto && pin.offset == Self::grid_uv(k);
            g.round(
                cell,
                10.,
                if on {
                    realce_pino(destaque, if inside(self.cursor, cell) { 34 } else { 20 }, 24)
                } else if inside(self.cursor, cell) {
                    0x292929
                } else {
                    0x141414
                },
                if on { realce_pino(destaque, 72, 155) } else { 0x242424 },
            );
            let center = Point::new((cell.left + 30.) as _, (cell.top + 30.) as _);
            let tint = if on { realce_pino(destaque, 92, 163) } else { 0xe8e8e8 };
            // A seta do Nexo aponta para nordeste na orientação original.
            let angle = [-90., -45., 0., -135., 0., 45., 180., 135., 90.][k];
            let size = Point::new(28., 28.);
            g.oriented(Frame::new(center - size / 2., size, angle), || {
                g.icon(
                    center.x as _,
                    center.y as _,
                    if k == 4 { 9 } else { 15 },
                    tint,
                )
            });
        }
    }
    pub(super) fn pin_cell(b: BoxF, i: usize) -> BoxF {
        rect(
            b.left + 12. + (i % 3) as f32 * 64.,
            b.top + 48. + (i / 3) as f32 * 64.,
            60.,
            60.,
        )
    }
}
