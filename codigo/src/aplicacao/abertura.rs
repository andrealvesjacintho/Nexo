use super::*;
use windows::Win32::Graphics::Direct2D::{
    D2D1_TEXT_ANTIALIAS_MODE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Painel {
    #[default]
    Nenhum,
    Config,
    Cursor,
    Dialogo,
    Menu,
    Cores,
    Ajuda,
    Backup,
    Copias,
    Cordas,
    Pinos,
    Exportar,
}
#[derive(Default)]
pub(super) struct Abertura {
    painel: Painel,
    movimento: Slide,
    foto: std::cell::RefCell<Option<ID2D1Bitmap1>>,
    ultima: std::cell::Cell<Option<(BoxF, bool, bool)>>,
    saida: Option<Instant>,
}
impl Abertura {
    pub(super) fn ativa(&self) -> bool {
        self.movimento.start.is_some() || self.saida.is_some()
    }
    fn atualizar(&mut self, painel: Painel) {
        if self.saida.is_some_and(|t| t.elapsed().as_millis() >= 160) {
            self.saida = None;
            self.foto.get_mut().take();
            self.ultima.set(None);
        }
        if painel != self.painel {
            self.saida = if painel == Painel::Nenhum && self.foto.get_mut().is_some() {
                Some(Instant::now())
            } else {
                None
            };
            if painel != Painel::Nenhum {
                self.ultima.set(None);
                self.foto.get_mut().take();
            }
            let retorno = self.painel == Painel::Cores && painel == Painel::Config;
            self.painel = painel;
            self.movimento = Slide::default();
            if painel != Painel::Nenhum && !retorno {
                self.movimento.duration_ms = Some(
                    if matches!(
                        painel,
                        Painel::Dialogo | Painel::Backup | Painel::Ajuda | Painel::Exportar
                    ) {
                        180
                    } else {
                        250
                    },
                );
                self.movimento.flip();
            }
        }
        self.movimento.tick();
    }
}
// Restaura o recorte mesmo quando um diálogo termina o desenho antes do fim.
pub(super) struct Recorte<'a>(&'a Graphics, bool, Option<D2D1_TEXT_ANTIALIAS_MODE>);
impl Drop for Recorte<'_> {
    fn drop(&mut self) {
        unsafe {
            if let Some(modo) = self.2 {
                self.0.context.SetTextAntialiasMode(modo);
            } else if self.1 {
                self.0.context.PopLayer();
            } else {
                self.0.context.PopAxisAlignedClip();
            }
        }
    }
}
impl App {
    pub(super) fn atualizar_abertura(&mut self) {
        let painel = if self.offscreen {
            Painel::Nenhum
        } else {
            self.painel_atual()
        };
        if !self.settings.animacoes || self.offscreen {
            self.abertura = Abertura {
                painel,
                ..Default::default()
            };
        } else {
            self.abertura.atualizar(painel);
        }
    }
    // Guarda na GPU a última cena do menu. Ao fechar, o estado de interação
    // já foi descartado, portanto nenhum botão invisível continua clicável.
    pub(super) fn transicao_saida(&self) {
        use windows::Win32::Graphics::Direct2D::{Common::D2D_SIZE_U, D2D1_BITMAP_PROPERTIES1};
        let a = &self.abertura;
        let g = &self.graphics;
        if self.offscreen
            || !self.settings.animacoes
            || g.width as u64 * g.height as u64 > 16_800_000
        {
            return;
        }
        let v = self.view();
        let tela = rect(0., 0., v.x as f32, v.y as f32);
        if let Some(at) = a.saida {
            if let Some((r, baixo, inicio)) = a.ultima.get()
                && inicio == self.home()
                && let Some(foto) = a.foto.borrow().as_ref()
            {
                let size = unsafe { foto.GetPixelSize() };
                if size.width != g.width || size.height != g.height {
                    return;
                }
                let t = (at.elapsed().as_secs_f32() / 0.16).min(1.);
                let restante = 1. - t * t * (3. - 2. * t);
                let _clip = if r.right > r.left {
                    self.recortar_abertura(r, restante, baixo)
                } else {
                    None
                };
                g.bitmap(foto, tela, restante);
            }
        } else if a.painel != Painel::Nenhum {
            let config = matches!(a.painel, Painel::Config | Painel::Cursor);
            let r = if config {
                let b = self.settings_rect();
                let k = self.menu_factor() as f32;
                rect(
                    self.deslocamento_config() + b.left * k,
                    b.top * k,
                    (b.right - b.left) * k,
                    (b.bottom - b.top) * k,
                )
            } else {
                BoxF::default()
            };
            a.ultima.set(Some((r, !self.config_inicio(), self.home())));
            let mut cache = a.foto.borrow_mut();
            unsafe {
                if cache.as_ref().is_none_or(|b| {
                    let s = b.GetPixelSize();
                    s.width != g.width || s.height != g.height
                }) {
                    *cache = g
                        .context
                        .CreateBitmap(
                            D2D_SIZE_U {
                                width: g.width,
                                height: g.height,
                            },
                            None,
                            0,
                            &D2D1_BITMAP_PROPERTIES1 {
                                pixelFormat: g.context.GetPixelFormat(),
                                dpiX: 96. * g.scale,
                                dpiY: 96. * g.scale,
                                ..Default::default()
                            },
                        )
                        .ok();
                }
                if let Some(b) = cache.as_ref()
                    && b.CopyFromRenderTarget(None, &g.context, None).is_err()
                {
                    cache.take();
                }
            }
        }
    }
    pub(super) fn expandir(&self, painel: Painel, r: BoxF) -> Option<Recorte<'_>> {
        if self.abertura.painel != painel || !self.abertura.ativa() {
            return self.texto_painel();
        }
        let t = self.abertura.movimento.amount();
        if matches!(
            painel,
            Painel::Dialogo | Painel::Backup | Painel::Ajuda | Painel::Exportar
        ) {
            let v = self.view();
            unsafe {
                self.graphics.context.PushLayer(
                    &windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS1 {
                        contentBounds: rect(0., 0., v.x as f32, v.y as f32),
                        opacity: t,
                        ..Default::default()
                    },
                    None,
                );
            }
            return Some(Recorte(&self.graphics, true, None));
        }
        let t = 1. - (1. - t).powf(1.6);
        let de_baixo = matches!(painel, Painel::Config | Painel::Cursor) && !self.config_inicio();
        self.recortar_abertura(r, t, de_baixo)
    }

    // As camadas transparentes do Direct2D usam tons de cinza. Mantém o mesmo
    // antialiasing depois da animação sem alterar o restante da janela.
    fn texto_painel(&self) -> Option<Recorte<'_>> {
        let g = &self.graphics;
        unsafe {
            let anterior = g.context.GetTextAntialiasMode();
            g.context
                .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Some(Recorte(g, false, Some(anterior)))
        }
    }

    // Só a borda horizontal se desloca. O conteúdo mantém a matriz do painel.
    fn recortar_abertura(&self, r: BoxF, t: f32, de_baixo: bool) -> Option<Recorte<'_>> {
        if t >= 1. {
            return self.texto_painel();
        }
        let altura = (r.bottom - r.top + 2.) * t;
        let topo = if de_baixo {
            r.bottom + 1. - altura
        } else {
            r.top - 1.
        };
        let g = &self.graphics;
        unsafe {
            use std::mem::ManuallyDrop;
            use windows::{Win32::Graphics::Direct2D::*, core::Interface};
            use windows_numerics::Vector2;
            // A faixa de transição suaviza só a borda que passa pelos rótulos.
            let faixa = 24.;
            let deslocamento = (r.bottom - r.top + 2. + faixa) * t;
            let borda = if de_baixo {
                r.bottom + 1. - deslocamento
            } else {
                r.top - 1. + deslocamento
            };
            let inicio = borda + if de_baixo { faixa } else { -faixa };
            if let Ok(target) = g.context.cast::<ID2D1RenderTarget>()
                && let Ok(stops) = target.CreateGradientStopCollection(
                    &[
                        Common::D2D1_GRADIENT_STOP {
                            position: 0.,
                            color: color(1., 1., 1., 1.),
                        },
                        Common::D2D1_GRADIENT_STOP {
                            position: 1.,
                            color: color(1., 1., 1., 0.),
                        },
                    ],
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                )
                && let Ok(brush) = target.CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: Vector2 { X: 0., Y: inicio },
                        endPoint: Vector2 { X: 0., Y: borda },
                    },
                    None,
                    &stops,
                )
            {
                let mut params = D2D1_LAYER_PARAMETERS1 {
                    contentBounds: rect(
                        r.left - 4.,
                        r.top - 4.,
                        r.right - r.left + 8.,
                        r.bottom - r.top + 8.,
                    ),
                    opacity: 1.,
                    opacityBrush: ManuallyDrop::new(Some(brush.cast().unwrap())),
                    ..Default::default()
                };
                g.context.PushLayer(&params, None);
                ManuallyDrop::drop(&mut params.opacityBrush);
                return Some(Recorte(g, true, None));
            }
            g.context.PushAxisAlignedClip(
                &rect(r.left - 1., topo, r.right - r.left + 2., altura),
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        Some(Recorte(g, false, None))
    }
}

#[test]
fn abertura_reinicia_so_ao_trocar_de_painel() {
    let mut a = Abertura::default();
    a.atualizar(Painel::Config);
    assert!(a.ativa());
    let inicio = a.movimento.start;
    a.atualizar(Painel::Config);
    assert_eq!(a.movimento.start, inicio);
    a.atualizar(Painel::Cursor);
    assert!(a.ativa());
    a.atualizar(Painel::Nenhum);
    assert!(!a.ativa());
}

#[test]
fn revelacao_preserva_pixels_e_posicao() -> Result<()> {
    use windows::Win32::Graphics::{
        Direct2D::{Common::*, *},
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
    };
    crate::media::spawn(|| {
        let dir = tempfile::tempdir_in("target")?;
        let app = App::renderer(
            Graphics::new(Default::default(), 128, 128)?,
            dir.path().to_owned(),
            true,
        )?;
        let g = &app.graphics;
        let c = &g.context;
        unsafe {
            let size = D2D_SIZE_U {
                width: 128,
                height: 128,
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
            let alvo = c.CreateBitmap(
                size,
                None,
                0,
                &props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW),
            )?;
            let cpu = c.CreateBitmap(
                size,
                None,
                0,
                &props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW),
            )?;
            c.SetTarget(&alvo);
            c.SetDpi(96., 96.);
            let quadro = |t, inverter| -> Result<Vec<Vec<u8>>> {
                g.begin();
                let r = rect(1., 1., 126., 126.);
                {
                    let _clip = app.recortar_abertura(r, t, inverter);
                    g.fill(r, rgb(0x444444));
                    for y in [8., 48., 88.] {
                        app.theme
                            .text(g, "Nexo", rect(10., y, 100., 28.), 6, 0xffffff);
                    }
                }
                c.EndDraw(None, None)?;
                cpu.CopyFromBitmap(None, &alvo, None)?;
                let map = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
                let rows = (0..128)
                    .map(|y| {
                        std::slice::from_raw_parts(map.bits.add(y * map.pitch as usize), 512)
                            .to_vec()
                    })
                    .collect();
                cpu.Unmap()?;
                Ok(rows)
            };
            let completo = quadro(1., false)?;
            let vazio = quadro(0., false)?;
            assert_ne!(completo, vazio);
            for inverter in [false, true] {
                for limite in [32, 64, 96] {
                    let parcial = quadro(limite as f32 / 128., inverter)?;
                    for y in 0usize..128 {
                        let distancia = if inverter { 127 - y } else { y };
                        if distancia.abs_diff(limite) < 24 {
                            continue;
                        }
                        let visivel = if inverter {
                            y >= 128 - limite
                        } else {
                            y < limite
                        };
                        assert_eq!(
                            parcial[y],
                            if visivel { &completo[y] } else { &vazio[y] }.as_slice()
                        );
                    }
                }
            }
        }
        Ok(())
    })
    .recv()?
}
