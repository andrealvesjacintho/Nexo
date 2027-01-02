use super::*;
#[derive(Default)]
pub(super) struct Painel {
    pub(super) aberto: bool,
    pub(super) arraste: u8,
    hsv: Option<(f32, f32, f32)>,
}
pub(super) fn readable_ink(tint: u32) -> u32 {
    let linear = |shift: u32| {
        let value = ((tint >> shift) & 255) as f32 / 255.;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    if 0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0) > 0.179 {
        0
    } else {
        0xffffff
    }
}
impl App {
    // Carrega máscaras e ícones antes do primeiro quadro visível.
    pub fn preparar_menus(&self) {
        let g = &self.graphics;
        g.begin();
        for (id, cor) in [
            (31, 0xbdbdbd),
            (37, 0xffffff),
            (7, 0xf5f5f5),
            (8, 0xf5f5f5),
            (21, 0xf5f5f5),
            (17, 0xf5f5f5),
            (33, 0xffffff),
        ] {
            g.chalk(24., 24., id, cor);
        }
        let _ = self.color_disc();
        for n in 0..12 {
            self.paint_pointer(24., 24., n, self.settings.cursor_cor, 1.36, 0x101010);
        }
        unsafe {
            let _ = g.context.EndDraw(None, None);
        }
    }
    pub fn custom_mouse(&self) -> bool {
        self.settings.cursor_personalizado && !self.offscreen
    }
    fn caixa_cursor(&self) -> BoxF {
        let mut b = self.settings_rect();
        b.top -= self.menu_scroll;
        b.bottom = b.top + 264.;
        b
    }
    fn wheel_center(b: BoxF) -> Point {
        Point::new(
            ((b.left + b.right) * 0.5 - 19.) as f64,
            (b.top + 182.) as f64,
        )
    }
    fn brightness(b: BoxF) -> BoxF {
        let c = Self::wheel_center(b);
        rect(c.x as f32 + 91., c.y as f32 - 68., 14., 136.)
    }
    fn brightness_track(bar: BoxF) -> (f32, f32) {
        (bar.top + 7., bar.bottom - bar.top - 14.)
    }
    fn cursor_hsv(&self) -> (f32, f32, f32) {
        self.ponteiro
            .hsv
            .unwrap_or_else(|| picker::channels(self.settings.cursor_cor))
    }
    pub(super) fn cursor_btn(b: BoxF, n: u8) -> BoxF {
        rect(
            (b.left + b.right) * 0.5 - 118.
                + 40. * (if n < 6 { (n + 1) % 6 } else { n - 6 }) as f32,
            b.top + 14. + 40. * (n / 6) as f32,
            36.,
            36.,
        )
    }
    pub(super) fn paint_pointer(
        &self,
        x: f32,
        y: f32,
        icon: u8,
        ink: u32,
        scale: f32,
        background: u32,
    ) {
        let art = if icon >= 5 {
            55 + icon.min(17) as usize
        } else {
            50 + icon.min(4) as usize
        };
        self.graphics.pointer_layers(
            x,
            y,
            art,
            scale,
            [readable_ink(background), readable_ink(ink), ink],
        );
    }
    pub(super) fn pointer_action(&self) -> u8 {
        if self.name_field_at(self.cursor) || self.hex_at(self.cursor) {
            return 1;
        }
        if self.home()
            || self.busy()
            || self.modal()
            || self.menu
            || self.popup != 0
            || self.cord_menu
        {
            return 0;
        }
        if matches!(self.gesture, Some(Gesture::TextWidth { .. })) {
            let turn = self.single_frame().map_or(0., |(_, f)| f.sin.atan2(f.cos));
            return 3 + ((turn / std::f64::consts::FRAC_PI_4).round() as i32).rem_euclid(4) as u8;
        }
        if let Some(Gesture::Resize { start, anchor, .. }) = &self.gesture {
            let d = *start - *anchor;
            let turn = self.single_frame().map_or(0., |(_, f)| f.sin.atan2(f.cos));
            return 3
                + ((turn / std::f64::consts::FRAC_PI_4).round() as i32
                    + if d.x * d.y > 0. { 1 } else { 3 })
                .rem_euclid(4) as u8;
        }
        match self.gesture {
            Some(Gesture::Pan(_)) => return 2,
            Some(Gesture::Move { .. } | Gesture::Duplicate { .. } | Gesture::Adjust { .. }) => {
                return 0;
            }
            _ => {}
        }
        if self.hint_at(self.cursor).is_some() {
            return 0;
        }
        if let Some(n) = self.cursor_canto(self.cursor) {
            return 3 + n as u8;
        }
        if self.tool == Tool::Hand {
            return 2;
        }
        if self.cursor_texto(self.cursor) {
            return 1;
        }
        0
    }
    pub(super) fn draw_local_pointer(&self) {
        if self.custom_mouse() {
            let (x, y) = (self.cursor.x as f32, self.cursor.y as f32);
            self.paint_pointer(
                x,
                y,
                match self.pointer_action() {
                    0 => self.settings.cursor_icone.min(11),
                    n => 11 + n,
                },
                self.settings.cursor_cor,
                1.65,
                if self.home() || self.modal() || self.menu {
                    self.graphics.ui(0x101010)
                } else {
                    self.fundo_salvo(&self.path).rgb
                },
            );
        }
    }

    pub(super) fn salvar_ponteiro(&mut self) {
        self.ponteiro.arraste = 0;
        write_settings(&self.library.folder, &self.settings);
    }
    pub(super) fn mover_ponteiro(&mut self, p: Point) {
        let (mut h, mut s, mut v) = self.cursor_hsv();
        if self.ponteiro.arraste == 1 {
            let d = p - Self::wheel_center(self.caixa_cursor());
            h = (d.y.atan2(d.x) / std::f64::consts::TAU) as f32;
            s = (d.length() / 68.).min(1.) as f32;
        } else {
            let bar = Self::brightness(self.caixa_cursor());
            let (top, length) = Self::brightness_track(bar);
            v = (1. - (p.y as f32 - top) / length).clamp(0., 1.);
        }
        self.ponteiro.hsv = Some((h, s, v));
        self.settings.cursor_cor = picker::hsv(h, s, v);
    }
    pub(super) fn clique_ponteiro(&mut self, pos: Point) -> bool {
        let p = self.local_config(pos);
        let b = self.caixa_cursor();
        if !inside(p, self.settings_rect()) {
            self.ponteiro.aberto = false;
            self.menu_scroll = 0.;
        } else if let Some(n) = (0..12).find(|&n| inside(p, Self::cursor_btn(b, n))) {
            self.settings.cursor_icone = n;
            self.salvar_ponteiro();
        } else {
            self.ponteiro.arraste = if (p - Self::wheel_center(b)).length() <= 70. {
                1
            } else if inside(p, Self::brightness(b)) {
                2
            } else {
                0
            };
            if self.ponteiro.arraste != 0 {
                self.mover_ponteiro(p);
            }
        }
        true
    }
    pub(super) fn desenhar_ponteiro(&self) {
        let g = &self.graphics;
        let t = &self.theme;
        let r = self.settings_rect();
        let b = self.caixa_cursor();
        let hover = self.local_config(self.cursor);
        let mut tip = None;
        g.panel(r, self.settings.grain);
        unsafe {
            g.context.PushAxisAlignedClip(
                &r,
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        for n in 0..12 {
            let btn = Self::cursor_btn(b, n);
            if self.settings.cursor_icone.min(11) == n {
                g.round(btn, 8., 0x202020, 0xbdbdbd);
            }
            if inside(hover, btn) {
                g.round(btn, 8., 0x303030, 0xbdbdbd);
                tip = Some((
                    btn,
                    [
                        "Seta",
                        "Coração",
                        "Pata",
                        "Espada",
                        "Agulino",
                        "Padrão",
                        "Simples",
                        "Pena",
                        "Folha",
                        "Pata 2",
                        "Lâmpada",
                        "Compasso",
                    ][n as usize],
                ));
            }
            self.paint_pointer(
                btn.left
                    + if n == 11 {
                        14.
                    } else if n == 5 {
                        12.
                    } else {
                        9.
                    },
                btn.top + if n == 11 { 10. } else { 9. },
                n,
                self.settings.cursor_cor,
                1.36,
                g.ui(if self.settings.cursor_icone.min(11) == n {
                    0x202020
                } else {
                    0x111111
                }),
            );
        }
        let c = Self::wheel_center(b);
        if let Some(img) = self.color_disc() {
            g.bitmap(
                img,
                rect(c.x as f32 - 68., c.y as f32 - 68., 136., 136.),
                1.,
            );
            let (h, s, v) = self.cursor_hsv();
            let bar = Self::brightness(b);
            let _ = g.gradient_capsule(bar, 7., true, rgb(picker::hsv(h, s, 1.)), rgb(0));
            let bx = bar.left + 7.;
            let (top, length) = Self::brightness_track(bar);
            let by = top + length * (1. - v.clamp(0., 1.));
            g.color_ring(bx, by);
            let angle = h * std::f32::consts::TAU;
            let x = c.x as f32 + 68. * s * angle.cos();
            let y = c.y as f32 + 68. * s * angle.sin();
            g.color_ring(x, y);
        }

        if let Some((btn, nome)) = tip {
            let w = t.hint_width(nome).unwrap_or(88.).min(230.);
            let x = ((btn.left + btn.right - w) / 2.).clamp(r.left + 4., r.right - w - 4.);
            let y = if btn.bottom + 36. <= r.bottom {
                btn.bottom + 3.
            } else {
                btn.top - 35.
            };
            let dica = rect(x, y, w, 32.);
            g.panel(dica, false);
            t.text(g, nome, dica, 6, 0xffffff);
        }
        unsafe {
            g.context.PopAxisAlignedClip();
        }
    }
}

#[test]
fn cursor_local_persiste_sem_alterar_o_quadro() -> Result<()> {
    crate::media::spawn(|| {
        let dir = tempfile::tempdir_in("target")?;
        let g = Graphics::new(Default::default(), 1920, 1080)?;
        let mut app = App::renderer(g, dir.path().to_owned(), true)?;
        app.menu = true;
        app.settings.categorias = [true; 3];
        assert!(!app.settings.cursor_personalizado);
        assert_eq!(
            (app.settings.cursor_icone, app.settings.cursor_cor),
            (5, 0xffffff)
        );
        let row = |app: &App, n| {
            Point::new(
                355.,
                (app.settings_rect().top + 24. + 36. * app.linha_menu(n).unwrap() as f32) as f64,
            ) * app.menu_factor()
        };
        let altura = app.altura_menu();
        app.clique_config(row(&app, 17));
        assert!(app.settings.cursor_personalizado);
        assert_eq!(app.altura_menu(), altura);
        let mut botao = row(&app, 17);
        botao.x = 311. * app.menu_factor();
        app.clique_config(botao);
        assert!(app.ponteiro.aberto);
        let b = app.caixa_cursor();
        for n in 0..12 {
            let btn = App::cursor_btn(b, n);
            app.clique_config(
                Point::new((btn.left + 15.) as f64, (btn.top + 15.) as f64) * app.menu_factor(),
            );
            assert_eq!(app.settings.cursor_icone, n);
        }
        let center = App::wheel_center(b);
        app.clique_config(center * app.menu_factor());
        app.finish_gesture(center);
        assert_eq!(app.settings.cursor_cor & 255, app.settings.cursor_cor >> 16);
        let bar = App::brightness(b);
        let p = Point::new((bar.left + 7.) as f64, (bar.top + 68.) as f64) * app.menu_factor();
        app.clique_config(p);
        app.finish_gesture(p);
        let saved = read_settings(dir.path());
        assert!(saved.cursor_personalizado);
        assert_eq!(saved.cursor_icone, 11);
        assert_eq!(saved.cursor_cor, 0x808080);
        app.clique_config(
            Point::new(((b.left + b.right) * 0.5) as f64, (b.bottom + 2.) as f64)
                * app.menu_factor(),
        );
        app.clique_config(row(&app, 17));
        assert!(!read_settings(dir.path()).cursor_personalizado);
        assert_eq!(read_settings(dir.path()).cursor_icone, 11);
        Ok(())
    })
    .recv()?
}

#[test]
fn renderiza_cursores_e_painel_nos_dois_temas() -> Result<()> {
    use windows::Win32::Graphics::{
        Direct2D::{Common::*, *},
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
    };
    crate::media::spawn(|| {
        let dir = tempfile::tempdir_in("target")?;
        let g = Graphics::new(Default::default(), 1184, 761)?;
        let mut app = App::renderer(g, dir.path().to_owned(), false)?;
        app.library.configurando = true;
        app.settings.categorias = [true; 3];
        app.settings.cursor_personalizado = true;
        let c = app.graphics.context.clone();
        unsafe {
            let size = D2D_SIZE_U {
                width: 1184,
                height: 761,
            };
            let props = |flags| D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96.,
                dpiY: 96.,
                bitmapOptions: flags,
                ..Default::default()
            };
            let target = c.CreateBitmap(
                size,
                None,
                0,
                &props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW),
            )?;
            c.SetTarget(&target);
            for claro in [false, true] {
                app.settings.claro = claro;
                for aberto in [false, true] {
                    app.ponteiro.aberto = aberto;
                    app.atualizar_abertura();
                    for animar in [true, false] {
                        if !animar {
                            app.abertura = Default::default();
                        }
                        app.graphics.begin();
                        app.graphics.claro.set(claro);
                        app.desenhar_configuracoes();
                        for n in 0..18 {
                            app.paint_pointer(
                                40. + n as f32 * 38.,
                                50.,
                                n,
                                0x59baff,
                                1.3,
                                0x111111,
                            );
                        }
                        if animar {
                            app.transicao_saida();
                        }
                        c.EndDraw(None, None)?;
                        if animar {
                            app.library.configurando = false;
                            app.atualizar_abertura();
                            assert!(app.abertura.ativa());
                            app.graphics.begin();
                            app.transicao_saida();
                            c.EndDraw(None, None)?;
                            app.settings.animacoes = false;
                            app.atualizar_abertura();
                            assert!(!app.abertura.ativa());
                            app.settings.animacoes = true;
                            app.library.configurando = true;
                        }
                    }
                }
            }
            assert!(
                app.graphics
                    .chalk_cache
                    .borrow()
                    .keys()
                    .filter(|(k, _)| *k >= 100)
                    .count()
                    >= 54
            );
        }
        Ok(())
    })
    .recv()?
}
