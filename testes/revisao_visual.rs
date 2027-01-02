#[test]
fn renderiza_telas_nos_dois_temas() -> Result<()> {
    use windows::Win32::Graphics::{
        Direct2D::{Common::*, *},
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
    };
    crate::media::spawn(|| {
        let dir = tempfile::tempdir_in("target")?;
        let mut app = App::renderer(
            Graphics::new(Default::default(), 1100, 760)?,
            dir.path().to_owned(),
            false,
        )?;
        let c = app.graphics.context.clone();

        unsafe {
            let size = D2D_SIZE_U {
                width: 1100,
                height: 760,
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
            let foto = |a: &App, n: &str| -> Result<()> {
                a.draw();
                cpu.CopyFromBitmap(None, &alvo, None)?;
                let m = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
                let mut min = 255u8;
                let mut max = 0u8;
                for y in 0..760 {
                    for px in std::slice::from_raw_parts(m.bits.add(y * m.pitch as usize), 4400)
                        .chunks_exact(4)
                        .step_by(8)
                    {
                        min = min.min(px[1]);
                        max = max.max(px[1]);
                    }
                }
                cpu.Unmap()?;
                assert!(max > min, "Cena vazia: {n}");
                Ok(())
            };
            let a = &mut app;
            a.settings.cursor_personalizado = true;
            a.settings.categorias = [true; 3];
            a.cursor = Point::new(170., 210.);
            let path = dir.path().join("Teste.nexo");
            a.library.cards.push(Card {
                path: path.clone(),
                emoji: String::new(),
                board: Default::default(),
                art: Default::default(),
            });
            for light in [false, true] {
                a.settings.claro = light;
                foto(a, "inicio")?;
                a.library.menu = Some(0);
                foto(a, "menu")?;
                a.library.menu = None;
                a.library.backup_menu = true;
                foto(a, "backup")?;
                a.library.backup_menu = false;
                a.ajuda = Some(Default::default());
                foto(a, "ajuda")?;
                for (k, (_, indice, _)) in demos::GRUPOS.iter().enumerate() {
                    a.ajuda = Some(ajuda::Guia {
                        indice: *indice,
                        topo: *indice,
                    });
                    a.atualizar_exemplo();
                    foto(a, &format!("aba{k}"))?;
                }
                a.ajuda = None;
                a.atualizar_exemplo();
                a.library.configurando = true;
                a.cursor = Point::new(968., 290.);
                a.atualizar_abertura();
                std::thread::sleep(std::time::Duration::from_millis(105));
                foto(a, "abrindo")?;
                a.abertura = Default::default();
                foto(a, "config")?;
                a.ponteiro.aberto = true;
                let b = a.settings_rect();
                a.cursor = Point::new(
                    (b.left + 30. + a.deslocamento_config()) as _,
                    (b.top + 25.) as _,
                );
                foto(a, "cursor")?;
                a.ponteiro.aberto = false;
                a.library.configurando = false;
                for (id, d) in [
                    ("novo", Dialog::New),
                    ("renomear", Dialog::Rename(path.clone())),
                    ("emoji", Dialog::Emoji(path.clone())),
                    ("apagar", Dialog::Delete(path.clone())),
                    ("associar", Dialog::Associar("teste".into())),
                    ("feedback", Dialog::Feedback),
                ] {
                    a.prompt(d, "Teste".into());
                    let b = a.dialog_box();
                    a.cursor = Point::new((b.right - 70.) as _, (b.bottom - 40.) as _);
                    foto(a, id)?;
                    a.library.dialog = None;
                }
            }
            a.storage = Some(Storage::open(&path)?.0);
            a.path = path;
            a.create_text(Point::new(500., 350.), "Texto de exemplo", true);
            for light in [false, true] {
                a.settings.claro = light;
                a.cursor = Point::new(510., 356.);
                let id = a.writing.as_ref().unwrap().id;
                let (pos, size) = a.image_bounds(a.board().image(id).unwrap());
                a.cursor = pos + size * 0.5;
                assert!(a.cursor_texto(a.cursor));
                assert_eq!(a.pointer_action(), 1);
                let edit = a.writing.take();
                assert!(!a.cursor_texto(a.cursor));
                assert_eq!(a.pointer_action(), 0);
                a.writing = edit;
                a.cursor = Point::new(510., 356.);
                foto(a, "texto")?;
                a.format_action(0);
                foto(a, "fontes")?;
                a.search_char(27);
                a.size_prompt(24);
                foto(a, "tamanho")?;
                a.library.dialog = None;
                a.link_prompt("https://example.org".into());
                foto(a, "link")?;
                assert!(a.name_field_at(a.cursor));
                a.name_insert(
                    &format!("https://example.org/{}", "x".repeat(140))
                        .encode_utf16()
                        .collect::<Vec<_>>(),
                );
                assert!(a.library.input.len() > 112);
                a.submit()?;
                assert_eq!(a.message.as_deref(), Some("Link adicionado"));
                assert!(a.aviso.is_some());
                a.settings.animacoes = false;
                foto(a, "aviso")?;
                a.aviso = None;
                a.message = None;
                a.settings.animacoes = true;
            }
            a.finish_edit();
            for light in [false, true] {
                a.settings.claro = light;
                a.menu = true;
                a.cursor = Point::new(310., 300.);
                foto(a, "quadro")?;
                a.open_picker(
                    rect(360., 260., 30., 30.),
                    crate::model::Ink {
                        rgb: 0x191919,
                        alpha: 1.,
                    },
                    picker::Target::Quadro(0),
                );
                let b = a.picker.as_ref().unwrap().r;
                a.cursor = Point::new((b.left + 122.) as _, (b.top + 429.) as _);
                foto(a, "paleta")?;
                for ch in "DDD".encode_utf16() {
                    a.picker_char(ch);
                }
                foto(a, "hex")?;
                a.picker = None;
                a.menu = false;
                a.show_png();
                foto(a, "png")?;
                a.png.open = false;
                a.cord_menu = true;
                foto(a, "corda")?;
                a.cord_menu = false;
                for (id, tool) in [
                    ("caneta", Tool::Pen),
                    ("marca", Tool::Marker),
                    ("linha", Tool::Line),
                    ("seta", Tool::Arrow),
                ] {
                    a.tool = tool;
                    foto(a, id)?;
                }
                a.tool = Tool::Select;
                a.open_pins(Point::new(225., 250.), true);
                a.cursor = Point::new(260., 365.);
                foto(a, "pinos")?;
                a.popup = 0;
                a.menu = true;
                a.atualizar_abertura();
                std::thread::sleep(std::time::Duration::from_millis(255));
                a.atualizar_abertura();
                foto(a, "aberto")?;
                a.menu = false;
                a.atualizar_abertura();
                std::thread::sleep(std::time::Duration::from_millis(70));
                foto(a, "saindo")?;
                a.abertura = Default::default();
            }
            a.create_note(Point::new(260., 310.));
            a.finish_edit();
            for light in [false, true] {
                a.settings.claro = light;
                foto(a, "nota")?;
                a.open_picker(
                    rect(380., 310., 40., 40.),
                    crate::model::Ink {
                        rgb: 0xffdd11,
                        alpha: 1.,
                    },
                    picker::Target::Note,
                );
                foto(a, "papel")?;
                a.picker = None;
            }
            a.tool = Tool::Arrow;
            a.start_vector(Point::new(220., 160.));
            a.move_cursor(Point::new(440., 225.), false);
            a.finish_gesture(Point::new(440., 225.));
            for light in [false, true] {
                a.settings.claro = light;
                foto(a, "vetor")?;
            }
            let bytes = include_bytes!("../recursos/logo/nexo.png").to_vec();
            let img = crate::media::decode(&bytes, 512)?;
            a.import(vec![(bytes, img)], Point::new(520., 348.));
            let id = *a.selected.iter().next().unwrap();
            for light in [false, true] {
                a.settings.claro = light;
                foto(a, "imagem")?;
                a.start_crop(id);
                foto(a, "recorte")?;
                a.end_crop(false);
            }
        }
        Ok(())
    })
    .recv()?
}
