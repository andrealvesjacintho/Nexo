// Desenho das camadas do quadro.
use super::*;
use windows_numerics::Matrix3x2;
impl Graphics {
    // Transforma só o conteúdo local. Pinos, cordas e barras voltam aos eixos da tela.
    pub(super) fn oriented(&self, f: Frame, draw: impl FnOnce()) {
        if f.sin == 0. && f.cos == 1. {
            draw();
            return;
        }
        let offset = f.center - f.turn(f.center);
        unsafe {
            let mut old = Matrix3x2::default();
            self.context.GetTransform(&mut old);
            self.context.SetTransform(&Matrix3x2 {
                M11: f.cos as _,
                M12: f.sin as _,
                M21: -f.sin as _,
                M22: f.cos as _,
                M31: offset.x as _,
                M32: offset.y as _,
            });
            draw();
            self.context.SetTransform(&old);
        }
    }
}
impl App {
    // Dicas com doze pontos de margem por lado, sempre dentro da janela.
    pub(super) fn draw_hint(&self, label: &str, anchor: BoxF, top: f32) {
        self.draw_hint_panel(label, anchor, top, self.settings.grain);
    }

    fn draw_hint_panel(&self, label: &str, anchor: BoxF, top: f32, grain: bool) {
        if !self.settings.tips {return}
        let view = self.view();
        let width = self.theme.hint_width(label).unwrap_or(304.)
            .min((view.x as f32 - 16.).max(1.));
        let left = if anchor.right == anchor.left {
            anchor.left
        } else {
            (anchor.left + anchor.right - width) / 2.
        };
        let x = left.clamp(8., (view.x as f32 - width - 8.).max(8.));
        let y = if top + 40. > view.y as f32 { anchor.top - 40. } else { top };
        // Alinha o centro da dica à grade de pixels da interface.
        let scale = self.graphics.scale;
        let bounds = rect((x * scale).round() / scale, (y.max(8.) * scale).round() / scale, width, 32.);
        self.graphics.panel(bounds, grain);
        self.theme.text(&self.graphics, label, bounds, 6, 0xffffff);
    }

    // Desenha o quadro ou a biblioteca e apresenta a cena.
    pub fn draw(&self) {
        let g = &self.graphics;
        let v = self.view();
        if v.x <= 0.0 || v.y <= 0.0 {
            return;
        }
        let white = color(0.96, 0.96, 0.96, 1.0);

        if self.home() && self.path.as_os_str().is_empty() {
            self.draw_library();
            return;
        }
        g.begin();
        if self.settings.grid {
            let mut step = 28. * (self.camera.zoom / self.ui_scale);
            while step < 16. {
                step *= 2.;
            }
            while step > 42. {
                step /= 2.;
            }
            let o = self.screen(Point::default());
            let mut y = o.y.rem_euclid(step);
            while y < v.y {
                let mut x = o.x.rem_euclid(step);
                while x < v.x {
                    g.fill(
                        rect(x.floor() as f32, y.floor() as f32, 2., 2.),
                        rgb(0x191919),
                    );
                    x += step;
                }
                y += step;
            }
        }
        let group_frame = groups::frame(self.board(), &self.selected);
        for image in &self.board().images {
            if self.cropper.is_some_and(|c| c.id == image.id) {
                continue;
            }
            let (p, s) = self.image_bounds(image);
            let frame = Frame::new(p, s, image.angle());
            if !image.shape.is_some_and(|s| self.offscreen || s.bend.is_some()) && !frame.intersects(Point::default(), v)
            {
                continue;
            }
            let bounds = rect(p.x as f32, p.y as f32, s.x as f32, s.y as f32);
            g.oriented(frame, || {
                if let Some(d) = &image.drawing {
                    let _ = d.render(g, p, s, image.opacity);
                } else if let Some(f) = image.shape {
                    self.draw_vector(f, p, s, image.opacity, self.camera.zoom / self.ui_scale);
                } else if image.text.is_some() {
                    self.draw_text_box(image, bounds);
                } else if let Some(bitmap) = self.bitmaps.get(&image.asset) {
                    // A exportação e o recorte trabalham sempre com a imagem de origem.
                    let pic = if self.offscreen { bitmap }
                    else if self.tween.is_some() { self.detail.durante_zoom(image, s*g.scale as f64, bitmap) }
                    else { self.detail.choose(image, s*g.scale as f64, bitmap) };
                    g.photo(pic, bounds, image.opacity, image.crop, image.corner_radius);
                }
                if self.selected.contains(&image.id)
                    && self.selected_line().is_none()
                    && group_frame.is_none()
                {
                    g.outline(bounds, rgb(0xa8c7ed), 1.);
                }
            });
        }
        // Prévia no mesmo plano do elemento definitivo, antes das conexões.
        if let Some(Gesture::Draw { points, ink, width }) = &self.gesture {
            let (p, s, d) = crate::model::Drawing::build(points, *ink, *width);
            let _ = d.render(g, self.screen(p), s * (self.camera.zoom / self.ui_scale), 1.);
        }
        if let Some(Gesture::TextBox(start)) = self.gesture {
            g.outline(area(start, self.cursor), rgb(0xa8c7ed), 1.);
        }
        if let Some(Gesture::Marquee { start, .. }) = self.gesture {
            let r = area(start, self.cursor);
            g.fill(r, color(0.4, 0.65, 1., 0.11));
            g.outline(r, rgb(0xb4d6ff), 1.);
        }
        if self.cropping() {
            self.crop_overlay();
        } else if let Some((id, a, b)) = self.selected_line() {
            let m = self.line_middle(id,a,b);
            g.dot(m.x as _, m.y as _, 6., 0xffffff);
            g.dot(m.x as _, m.y as _, 3.5, 0x202020);
            for q in [a, b] {
                g.dot(q.x as _, q.y as _, 5., 0xffffff);
            }
        } else if let Some(r) = self.selection_rect() {
            let frame = self.single_frame().map(|(_, f)| f).unwrap_or(Frame::new(
                Point::default(),
                Point::default(),
                0.,
            ));
            g.oriented(frame, || {
                g.outline(r, white, 1.3);
                if self.frozen_size() {
                    return;
                }
                if self.selected.len() == 1
                    && self
                        .selected
                        .first()
                        .and_then(|id| self.board().image(*id))
                        .and_then(|i| i.text.as_ref())
                        .is_some_and(|t| t.auto_size != 0)
                {
                    for x in [r.left, r.right] {
                        g.round(
                            rect(x - 3., (r.top + r.bottom) / 2. - 6., 6., 12.),
                            2.,
                            0xffffff,
                            0x405066,
                        );
                    }
                }
                for q in corners(r) {
                    g.round(
                        rect(q.x as f32 - 4., q.y as f32 - 4., 8., 8.),
                        2.,
                        0xffffff,
                        0x405066,
                    );
                }
            });
            if let Some((_, _, knob)) = self.radius_handle() {
                g.dot(knob.x as _, knob.y as _, 6., 0xffffff);
                g.dot(knob.x as _, knob.y as _, 3.5, 0x202020);
            }
            if let Some((_, top, knob)) = self.rotation_handle() {
                g.line(top, knob, white, 1.25);
                g.dot(knob.x as _, knob.y as _, 6., 0xffffff);
                g.dot(knob.x as _, knob.y as _, 4., 0x171717);
            }
        }
        let anchors = self.anchors();
        self.draw_connections(&anchors);
        if let Some(Gesture::Connect(id)) = self.gesture
            && let Some(&anchor) = anchors.get(&id)
        {
            let target = self
                .pin_at(self.cursor)
                .and_then(|id| anchors.get(&id).copied())
                .unwrap_or(self.cursor);
            // Mostra cada ligação antes de soltar o botão.
            if self.selected.len() > 1 {
                for origem in &self.selected {
                    if let Some(&inicio) = anchors.get(origem) {
                        g.line(inicio, target, white, 1.5);
                    }
                }
            } else {
                g.line(anchor, target, white, 1.5);
            }
        }
        let hovered = self.hover_pin();
        for image in &self.board().images {
            if let Some(pin) = &image.pin {
                let anchor = anchors[&image.id];
                let size = pin.size * (self.camera.zoom / self.ui_scale);
                if !hit(anchor, -size, -size, v.x + size * 2.0, v.y + size * 2.0) {
                    continue;
                }
                let scale = size / Pin::WIDTH;
                let origin = anchor - Pin::NECK * scale;
                let tip = origin + Pin::TIP * scale;
                let opacity = pin.opacity
                    * if hovered == Some(image.id) {
                        1.-self.settings.intensity.min(100) as f32/100.
                    } else {
                        self.hover.borrow().pin_alpha(image.id, tip)
                    };
                // O PNG contém a sombra, sem ponta metálica visível.
                let delta = anchor - tip;
                let metal = color(0.82, 0.84, 0.87, opacity);
                if size < 84. || opacity < 1. {
                    g.line(tip, anchor, metal, (size * 0.025) as f32);
                } else {
                    // A ponta e o brilho ficam sob a imagem original.
                    for j in 0..7 {
                        let u = j as f64 / 7.;
                        g.line(
                            tip + delta * (0.105 * u),
                            anchor,
                            metal,
                            (size * (0.003 + u * 0.028)) as f32,
                        );
                    }
                    let edge = Point::new(size * 0.004, size * 0.004);
                    g.line(
                        tip + delta * 0.105 - edge,
                        anchor - edge,
                        color(1., 1., 1., opacity),
                        (size * 0.007) as f32,
                    );
                }
                let bounds = rect(
                    origin.x as f32,
                    origin.y as f32,
                    size as f32,
                    (Pin::HEIGHT * scale) as f32,
                );
                g.bitmap(&self.tinted_pin(pin.color), bounds, opacity);
            }
        }
        if self.offscreen {
            return;
        }
        if let Some(Selection::Cord(id)) = self.selection
            && let Some((a, b)) = self.endpoints(id)
        {
            for p in [a, b] {
                g.outline(
                    rect((p.x - 6.0) as f32, (p.y - 6.0) as f32, 12.0, 12.0),
                    white,
                    1.5,
                );
            }
        }
        // Identifica a proteção na seleção e oferece desbloqueio ao lado da barra.
        if let Some(b) = self.unlock_box() {
            g.panel(b, self.settings.grain);
            g.icon(b.left + 20., b.top + 20., 21, 0xffffff);
            for i in self
                .board()
                .images
                .iter()
                .filter(|i| i.locked && self.selected.contains(&i.id))
            {
                let f = self.screen_frame(i);
                let p = f.center + f.turn(Point::new(f.half.x, -f.half.y));
                g.round(
                    rect(p.x as f32 - 14., p.y as f32 - 14., 28., 28.),
                    6.,
                    0x242424,
                    0x555555,
                );
                g.icon(p.x as _, p.y as _, 21, 0xffffff);
            }
        }
        self.draw_vector_bar();
        self.draw_vector_color();
        self.draw_note_bar();
        if !self.cropping() {
            self.draw_styles();
        }
        if !self.focus && !self.cropping() {
            self.draw_top();
            let y = self.sidebar();
            let grain = self.settings.grain;
            g.panel(rect(16., y, 54., self.step_tool() * 12. + 14.), grain);
            self.pen_panel();
            for i in 0..12 {
                let cell = y + 6. + i as f32 * self.step_tool();
                let top = cell + self.step_tool() / 2. - 21.;
                let r = rect(23., cell, 40., self.step_tool() - 2.);
                let hover = inside(self.cursor, r);
                if i == self.tool as usize || i == 11 && self.menu || hover {
                    g.round(r, 7., if hover { 0x242424 } else { 0x313131 }, 0);
                }
                // Mesma grade e espessura para os contornos laterais.
                if i == 9 || i == 10 {
                    g.chalk(43., top + 20., if i == 9 { 26 } else { 23 }, 0xf5f5f5);
                } else {
                    g.icon(
                        43.,
                        top + 20.,
                        [0, 1, 2, 3, 13, 12, 14, 15, 23, 0, 0, 10][i],
                        0xf5f5f5,
                    );
                }
                if hover && self.tip.visible && !self.menu && self.popup==0 && !self.modal() {
                    let key = ["Selecionar · V", "Mover quadro · H", "Pino · P · botão direito para configurar", "Conectar pinos · C", "Texto · T", "Nota · N", "Linha · L", "Seta · A", "Caneta · B", "Marca-texto · Shift+B", "Borracha · E", "Configurações"][i];
                    // A dica de atalho acompanha o acabamento da barra lateral.
                    self.draw_hint_panel(key, rect(79., top, 0., 40.), top + 4., self.settings.grain);
                }
            }
            let x = v.x as f32 - 224.;
            let h = v.y as f32 - 62.;
            g.panel(rect(x, h, 205., 44.), grain);
            g.icon(x + 24., h + 22., 9, 0xffffff);
            g.fill(rect(x + 49., h + 10., 1., 24.), rgb(0x333333));
            g.icon(x + 76., h + 22., 8, 0xffffff);
            g.icon(x + 181., h + 22., 7, 0xffffff);
            self.theme.text(
                g,
                &format!("{:.0}%", self.camera.zoom * 100.),
                rect(x + 106., h, 54., 44.),
                1,
                0xffffff,
            );
        }
        let x = v.x as f32 - 224.;
        let h = v.y as f32 - 62.;
        let y = self.sidebar();
        let grain = self.settings.grain;
        if let Some(m) = self.message.as_ref().or(self.missing.as_ref()) {
            self.theme
                .text(g, m, rect(24., h, x - 25., 44.), 0, 0xf3bf89);
        }
        if self.menu {
            let r = self.settings_rect();
            let k = self.menu_factor() as f32;
            let mut old = Matrix3x2::default();
            unsafe {
                g.context.GetTransform(&mut old);
                g.context.SetTransform(&Matrix3x2 { M11: k, M22: k, ..Default::default() });
            }
            g.panel(r, grain);
            let tint = if self.board().images.is_empty() {
                0x676767
            } else {
                0xffffff
            };
            let hover=self.cursor/self.menu_factor();
            if inside(hover,r) && hover.y>=r.top as f64+38. {
                let row=((hover.y as f32-r.top)/38.).floor();
                if row<=11. {
                    let (x,width)=if row==8. || row==10. {
                        if hover.x<200. {(0.,0.)} else if hover.x<229. {(200.,29.)} else if hover.x<275. {(229.,46.)} else {(275.,30.)}
                    } else {(86.,218.)};
                    if width>0. {g.round(rect(x,r.top+row*38.+2.,width,34.),6.,0x282828,0);}
                }
            }
            let strength=self.settings.intensity.min(100);
            let cy=r.top+380.;
            self.theme.text(g,"Intensidade",rect(96.,cy,102.,38.),0,0xffffff);
            g.icon(214.5,cy+19.,8,if strength>0 {0xffffff}else{0x696969});
            g.icon(289.5,cy+19.,7,if strength<100 {0xffffff}else{0x696969});
            self.theme.text(g,&format!("{strength}%"),rect(229.,cy,46.,38.),6,0xffffff);
            // O percentual central restaura a escala padrão.
            let y = r.top + 304.;
            let percent = (self.ui_scale * 100.).round() as u32;
            self.theme.text(g, "Zoom da interface", rect(96., y, 104., 38.), 4, 0xffffff);
            // Reutiliza os PNGs de menos e mais, centralizados nas áreas de clique.
            for (x, icon, enabled) in [(214.5, 8, percent > 80), (289.5, 7, percent < self.ui_limit())] {
                g.icon(x, y + 19., icon, if enabled { 0xffffff } else { 0x676767 });
            }
            self.theme.text(g, &format!("{percent}%"), rect(229., y, 46., 38.), 6, 0xffffff);
            g.icon(110., r.top + 285., 16, tint);
            self.theme.text(
                g,
                "Exportar imagem",
                rect(134., r.top + 266., 160., 38.),
                0,
                tint,
            );
            self.theme
                .text(g, "Configurações", rect(96., r.top, 180., 38.), 1, 0xffffff);
            for (i, (name, on)) in [
                ("Grade de pontos", self.settings.grid),
                ("Granulação", self.settings.grain),
                ("Física do barbante", self.settings.physics),
                ("Discord Rich Presence", self.settings.discord),
                ("Mostrar nome no Discord", self.settings.discord_title),
                ("Associar arquivos .nexo", self.associated),
                ("Transparência ao passar",self.settings.fade),
                ("Dicas dos controles",self.settings.tips),
            ]
            .iter()
            .enumerate()
            {
                let ty = r.top + 38. + 38. * (if i==6 {8} else if i==7 {10} else {i}) as f32;
                self.theme
                    .text(g, name, rect(96., ty, 160., 38.), 0, 0xe5e5e5);
                g.round(
                    rect(258., ty + 10., 36., 18.),
                    9.,
                    if *on { 0xf0f0f0 } else { 0x353535 },
                    0,
                );
                g.dot(
                    if *on { 285. } else { 267. },
                    ty + 19.,
                    6.,
                    if *on { 0x161616 } else { 0xbdbdbd },
                );
            }
            unsafe { g.context.SetTransform(&old); }
        }

        if self.cord_menu {
            // Alterna o tipo de corda.
            let top = y + 108.;
            g.panel(rect(80., top, 195., 92.), grain);
            for (i, title) in ["Barbante", "Linha simples"].iter().enumerate() {
                let yy = top + 6. + i as f32 * 40.;
                if (i == 0) == self.settings.rope {
                    g.round(rect(86., yy, 183., 40.), 6., 0x2b2b2b, 0);
                }
                if i == 0 {
                    self.fiber(
                        &[
                            Point::new(98., yy as f64 + 17.),
                            Point::new(114., yy as f64 + 23.),
                            Point::new(130., yy as f64 + 17.),
                        ],
                        6.,
                        0xe2272b,
                    );
                } else {
                    g.fill(rect(98., yy + 19., 32., 2.), rgb(0xededed));
                }
                self.theme
                    .text(g, title, rect(146., yy, 121., 40.), 0, 0xffffff);
            }
        }
        if let Some(Gesture::Rotate { id, .. }) = self.gesture
            && let Some(i) = self.board().image(id)
        {
            let x = (self.cursor.x + 16.).clamp(0., (v.x - 74.).max(0.)) as f32;
            let y = (self.cursor.y - 40.).clamp(0., (v.y - 32.).max(0.)) as f32;
            g.round(rect(x, y, 70., 30.), 7., 0x191919, 0x444444);
            self.theme.text(
                g,
                &format!(
                    "{}°",
                    (if self.selected.len() > 1 {
                        i.group_angle
                    } else {
                        i.angle()
                    })
                    .round() as i32
                ),
                rect(x + 10., y, 60., 30.),
                1,
                0xffffff,
            );
        }
        self.draw_toolbar();
        self.overlay();
        self.draw_pins_panel();
        self.draw_picker();
        self.draw_feedback();
        if let Err(error) = g.finish() {
            eprintln!("{error:#}");
        }
    }
}
