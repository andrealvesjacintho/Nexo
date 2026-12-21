//! Testes com janela real. Executar individualmente em um desktop Windows.
use super::*;
use windows::{
    Win32::{System::Com::*, UI::WindowsAndMessaging::*},
    core::w,
};

// Aguarda as operações de teste com limite de tempo.
fn wait_for_io(app: &mut App) {
    let start = Instant::now();
    while app.busy() {
        app.status_changed();
        assert!(start.elapsed().as_secs() < 10);
        std::thread::sleep(std::time::Duration::from_millis(8));
    }
    assert!(app.message.is_none(), "{:?}", app.message);
}

// Executa o teste numa janela e biblioteca isoladas.
fn with_window(run: impl FnOnce(&mut App)) -> Result<()> {
    let dir = tempfile::tempdir_in("target")?;
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            w!("Nexo · verificação"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            20,
            20,
            1200,
            800,
            None,
            None,
            None,
            None,
        )?;
        let mut app = App::open(
            Graphics::new(hwnd, 1184, 761)?,
            dir.path().join("Teste.nexo"),
            dir.path().to_owned(),
        )?;
        wait_for_io(&mut app);
        run(&mut app);
        app.request_quit();
        wait_for_io(&mut app);
        drop(app);
        DestroyWindow(hwnd)?;
        CoUninitialize();
    }
    Ok(())
}

#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn rename_undo_window() -> Result<()> {
    with_window(|app| {
        let bytes = include_bytes!("../recursos/nexo_pino.png").to_vec();
        let pos = Point::new(150., 150.);
        app.import_async(vec![], vec![bytes.clone()], pos);
        wait_for_io(app);
        assert_eq!(app.selected.len(), 1);
        app.delete();
        assert!(app.board().images.is_empty());
        app.rename();
        for c in "Outro\r".encode_utf16() {
            app.input_char(c);
        }
        wait_for_io(app);
        assert!(app.path.ends_with("Outro.nexo"));
        app.undo();
        let id = app.board().images[0].asset;
        assert!(app.bitmaps.contains_key(&id));
        let path = app.path.clone();
        app.nav_click(Point::new(40., 38.), false);
        wait_for_io(app);
        app.request_open(path);
        wait_for_io(app);
        assert_eq!(*app.assets[&id], bytes);
    })
}

#[test]
#[ignore = "medição com janela visível, executar em release"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn bench_window() -> Result<()> {
    with_window(|app| {
        for (count, rope) in [(1000, false), (100, true), (500, true), (1000, true)] {
            app.editor = Editor::default();
            app.ropes.clear();
            let b = &mut app.editor.board;
            for i in 0..count {
                let x = ((i * 173) % 720) as f64 - 550.;
                let y = ((i * 241) % 530) as f64 - 260.;
                let a = b.add_pin(Point::new(x, y));
                let z = b.add_pin(Point::new(x + 380., y));
                b.connect(a, z).unwrap();
                let c = b.cords.last_mut().unwrap();
                c.rope = rope;
                c.width = 6.;
            }
            for i in &mut b.images {
                i.pin.as_mut().unwrap().size = 12.;
            }
            app.sync_ropes();
            if rope {
                assert_eq!(app.ropes.len(), count);
            }
            let mut ms = vec![];
            for frame in 0..70 {
                unsafe {
                    let mut msg = MSG::default();
                    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = DispatchMessageW(&msg);
                    }
                }
                let start = Instant::now();
                for pair in app.editor.board.images.chunks_exact_mut(2) {
                    pair[1].position.y = pair[0].position.y + 20. * (frame as f64 * 0.13).sin();
                }
                app.sync_ropes();
                for r in app.ropes.values_mut() {
                    r.step();
                }
                app.draw();
                if frame >= 10 {
                    ms.push(start.elapsed().as_secs_f64() * 1000.);
                }
            }
            ms.sort_by(f64::total_cmp);
            println!(
                "n={count} barbante={rope} mediana={:.3} ms p95={:.3} ms",
                ms[30], ms[56]
            );
        }
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn library_actions_window() -> Result<()> {
    with_window(|app| {
        let click = |app: &mut App, x, y| {
            assert!(app.nav_click(Point::new(x, y), false));
            wait_for_io(app);
        };
        let type_in = |app: &mut App, text: &str| {
            for c in text.encode_utf16() {
                app.input_char(c);
            }
            wait_for_io(app);
        };
        let folder = app.library.folder.clone();
        click(app, 40., 38.);
        assert!(app.home());
        click(app, app.view().x - 72., 50.);
        type_in(app, "Ação\r");
        let path = folder.join("Ação.nexo");
        assert_eq!(app.path, path);
        click(app, 40., 38.);
        click(app, 370., 337.);
        click(app, 270., 408.);
        type_in(app, "🔎\r");
        assert_eq!(crate::storage::preview(&path).unwrap().0.emoji, "🔎");
        click(app, 370., 337.);
        click(app, 270., 443.);
        let pick = app.pick_cover().unwrap();
        app.cover(pick, PathBuf::from("../recursos/nexo_pino.png"));
        wait_for_io(app);
        assert!(!crate::storage::preview(&path).unwrap().0.bytes.is_empty());
        click(app, 370., 337.);
        click(app, 270., 478.);
        assert!(crate::storage::preview(&path).unwrap().0.bytes.is_empty());
        click(app, 370., 337.);
        click(app, 270., 514.);
        assert!(folder.join("Ação - cópia.nexo").exists());
        click(app, 370., 337.);
        click(app, 270., 549.);
        assert!(app.modal());
        type_in(app, "\x1b");
        assert!(path.exists());
        click(app, 370., 337.);
        click(app, 270., 549.);
        type_in(app, "\r");
        assert!(!path.exists());
        click(app, 180., 215.);
        assert!(!app.home());
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn connections_and_selection_window() -> Result<()> {
    with_window(|app| {
        let gesture = |app: &mut App, a: Point, b: Point, shift: bool| {
            app.start_left(a, shift, false);
            app.move_cursor((a + b) / 2., shift);
            app.move_cursor(b, shift);
            app.finish_gesture(b);
        };
        let p = Point::new;
        let a = p(245., 175.);
        let b = p(620., 210.);
        let c = p(930., 500.);
        app.tool_key(80);
        for pos in [a, b, c] {
            gesture(app, pos, pos, false);
        }
        app.escape();
        gesture(app, a - p(42., 45.), b + p(45., 45.), false);
        assert_eq!(app.selected.len(), 2);
        gesture(app, c, c, true);
        assert_eq!(app.selected.len(), 3);
        let original = app.board().clone();
        gesture(app, a, a + p(30., 50.), false);
        for (i, old) in app.board().images.iter().zip(&original.images) {
            assert_eq!(i.position, old.position + p(30., 50.));
        }
        app.undo();
        assert_eq!(*app.board(), original);
        app.tool_key(67);
        app.settings.rope = true;
        gesture(app, a, b, false);
        app.settings.rope = false;
        gesture(app, a, c, false);
        assert_eq!(app.board().cords.len(), 2);
        assert!(app.board().cords[0].rope);
        assert_eq!(app.ropes.len(), 1);
        app.tool_key(86);
        let mid = (a + c) / 2. + app.board().images[0].pin.as_ref().unwrap().neck_offset();
        gesture(app, mid, mid + p(45., 90.), false);
        assert_eq!(app.board().cords[1].bend, p(45., 90.));
        app.set_style(Some(0x998877), 1.);
        app.settings.physics = false;
        app.sync_ropes();
        assert!(app.ropes.is_empty());
        app.draw();
        let expected = app.board().clone();
        let path = app.path.clone();
        app.nav_click(p(40., 38.), false);
        wait_for_io(app);
        app.request_open(path);
        wait_for_io(app);
        assert_eq!(*app.board(), expected);
        app.draw();
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn alt_drag_and_duplicate_are_single_edits() -> Result<()> {
    with_window(|app| {
        let p = Point::new;
        let a = p(260., 230.);
        let b = p(630., 280.);
        let id = app.editor.board.add_pin(app.world(a));
        let other = app.editor.board.add_pin(app.world(b));
        app.editor.board.connect(id, other).unwrap();
        app.select_group([id, other].into());
        assert!(app.start_left(a, true, true));
        app.move_cursor(a + p(1., 0.), true);
        assert_eq!(app.board().images.len(), 2);
        for j in 1..6 {
            app.move_cursor(a + p(4., 25. * j as f64), true);
        }
        assert_eq!(app.selected.len(), 2);
        assert_eq!(app.state().board.images.len(), 2);
        assert_eq!(app.board().images.len(), 4);
        app.finish_gesture(a + p(4., 125.));
        assert_eq!(
            app.board().images[2].position,
            app.board().images[0].position + p(0., 125.)
        );
        assert_eq!(app.board().cords.len(), 2);
        app.undo();
        assert_eq!(app.board().images.len(), 2);
        assert_eq!(app.board().cords.len(), 1);
        app.redo();
        assert_eq!(app.board().images.len(), 4);
        app.select_only(id);
        app.duplicate();
        assert_eq!(app.board().images.len(), 5);
        assert_eq!(app.board().cords.len(), 2);
        app.undo();
        assert_eq!(app.board().images.len(), 4);
        app.select_only(id);
        app.start_left(a, false, true);
        app.move_cursor(a + p(80., 65.), false);
        assert_eq!(
            app.board().images[4].position,
            app.board().images[0].position + p(80., 65.)
        );
        app.cancel_gesture();
        assert_eq!(app.board().images.len(), 4);
        assert_eq!(app.selected, [id].into());
    })
}
#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn texto_e_cores_na_janela() -> Result<()> {
    with_window(|a| {
        let p = Point::new(180., 215.);
        a.tool_key(84);
        a.start_left(p, false, false);
        a.finish_gesture(p);
        let id = a.writing.as_ref().unwrap().id;
        assert!(a.ime_point().is_some());
        a.draw();
        for c in "VHTPC · ação 😀".encode_utf16() {
            a.input_char(c)
        }
        a.edit_key(65, true, false);
        a.edit_key(66, true, false);
        a.format_action(5);
        a.format_action(6);
        a.format_action(7);
        a.format_action(8);
        a.format_action(2);
        for c in "32\r".encode_utf16() {
            a.input_char(c)
        }
        a.format_action(0);
        for c in "Georgia\r".encode_utf16() {
            a.input_char(c)
        }
        a.format_action(12);
        for c in "#EE00AA\r".encode_utf16() {
            a.input_char(c)
        }
        a.format_action(13);
        a.input_char(13);
        let t = a.board().image(id).unwrap().text.as_ref().unwrap();
        assert_eq!(t.text, "VHTPC · ação 😀");
        assert_eq!(t.background.alpha, 1.);
        assert_eq!(t.align, 1);
        let s = &t.runs[0].style;
        assert_eq!(&*s.family, "Georgia");
        assert_eq!(s.size, 32);
        assert!(s.bold && s.italic && s.underline && s.strike);
        assert_eq!(s.ink.rgb, 0xee00aa);
        a.apply_link("https://example.org").unwrap();
        let part = a.selected_text().unwrap();
        a.cut_inline();
        a.paste_inline(part.clone(), true);
        a.edit_key(90, true, false);
        assert!(
            a.board()
                .image(id)
                .unwrap()
                .text
                .as_ref()
                .unwrap()
                .text
                .is_empty()
        );
        a.edit_key(89, true, false);
        a.draw();
        assert_eq!(
            a.board().image(id).unwrap().text.as_ref().unwrap().runs,
            part.runs
        );
        assert!(a.text_click(p + Point::new(190., 28.), false, true, false, false));
        assert_eq!(a.open_url.take().as_deref(), Some("https://example.org"));
        a.input_char(27);
        a.tool_key(80);
        a.start_left(p + Point::new(60., 30.), false, false);
        a.finish_gesture(p);
        assert!(a.board().image(id).unwrap().pin.is_some());
        a.tool_key(86);
        a.duplicate();
        assert_eq!(a.board().images.len(), 2);
        a.undo();
        a.redo();
        let cp = &a.board().images[1];
        assert_eq!(cp.text, a.board().images[0].text);
        assert!(cp.pin.is_some());
        a.select_only(id);
        let (corner, size) = a.image_bounds(&a.board().images[1]);
        let from = corner + Point::new(size.x * 0.3, size.y * 0.6);
        let delta = Point::new(145., -58.);
        assert!(a.start_left(from, false, true));
        a.move_cursor(from + delta, false);
        a.finish_gesture(from + delta);
        assert_eq!(
            a.board().images.last().unwrap().position,
            a.board().images[1].position + delta
        );
        a.undo();
        assert_eq!(a.board().images.len(), 2);
        let dest = Point::new(255., 535.);
        a.create_text(dest, &"uma linha de texto\n".repeat(120), false);
        assert!(a.text_click(dest + Point::new(24., 20.), true, false, false, false));
        a.finish_gesture(dest);
        assert!(a.text_scroll(-120, dest));
        assert!(a.writing.as_ref().unwrap().scroll > 0.);
        assert!(a.ime_point().is_some());
        a.draw();
        let expected = a.board().clone();
        let path = a.path.clone();
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(*a.board(), expected);
        assert!(a.missing.is_none());
        a.draw();
    })
}
#[test]
#[ignore = "requer desktop Windows"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn fonte_ausente_retorna_sem_mudar_original() -> Result<()> {
    with_window(|a| {
        let mut t = crate::rich::RichText::new("Inspeção");
        let font = "Georgia";
        a.typeset.simulate_missing(font);
        t.runs[0].style.family = font.into();
        t.runs[0].style.italic = true;
        a.insert_rich(Point::new(260., 260.), t.clone());
        let path = a.path.clone();
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert!(a.missing.as_ref().unwrap().contains(font));
        assert_eq!(a.typeset.resolve(font), "Arial");
        a.draw();
        assert_eq!(a.board().images[0].text.as_deref(), Some(&t));
        a.refresh_fonts();
        a.draw();
        assert!(a.missing.is_none());
        assert_eq!(a.typeset.resolve(font), font);
        assert_eq!(a.board().images[0].text.as_deref(), Some(&t));
    })
}
#[test]
#[ignore = "medição com janela visível, executar em release"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn bench_texto() -> Result<()> {
    with_window(|a| {
        for count in [100, 500, 1000] {
            a.editor = Editor::default();
            a.typeset.clear();
            a.camera.zoom = 0.10;
            for k in 0..count {
                let mut r = crate::rich::RichText::new(&format!(
                    "Registro {k:04}\nLinha de investigação\nAnotações e referências"
                ));
                r.background.alpha = 1.;
                let mut first = r.runs[0].clone();
                first.len = 13;
                first.style.bold = true;
                first.style.ink.rgb = 0xaad2ff;
                r.runs[0].len -= first.len;
                r.runs.insert(0, first);
                let id = a.editor.board.add_text(
                    Point::new(
                        -5700. + (k % 32) as f64 * 356.,
                        -3600. + (k / 32) as f64 * 220.,
                    ),
                    r,
                );
                a.editor.board.image_mut(id).unwrap().size = Point::new(342., 204.);
            }
            let mut ms = vec![];
            for frame in 0..70 {
                let start = Instant::now();
                a.camera.center.x = (frame as f64 * 0.1).sin() * 80.;
                a.frame();
                if frame >= 10 {
                    ms.push(start.elapsed().as_secs_f64() * 1000.)
                }
            }
            ms.sort_by(f64::total_cmp);
            println!(
                "{count} caixas, 3 linhas e 2 trechos, 1184x761, 10%: mediana {:.3} ms, p95 {:.3} ms",
                ms[30], ms[56]
            );
        }
        while a.status_changed() {}
        assert!(!a.moving());
        assert_eq!(a.poll_delay(), u32::MAX);
        let start = Instant::now();
        let mut dirty = 0;
        while start.elapsed().as_secs_f32() < 2. {
            dirty += usize::from(a.status_changed() || a.moving());
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        println!("Repouso 2s: {dirty} solicitações de quadro pelo estado do app");
        assert_eq!(dirty, 0);
    })
}
#[test]
#[ignore = "usa cópias de amostras locais geradas nas prévias anteriores"]
// Teste de regressão de testes de janelas nativas com verificação das condições esperadas.
fn abrir_amostras_legadas() -> Result<()> {
    with_window(|a| {
        for (v, source) in [
            ("0.2.1", "../target/021/Detalhe.nexo"),
            ("0.3.0", "../target/030/Cópia de grupo.nexo"),
        ] {
            let path = a.library.folder.join(format!("{v}.nexo"));
            std::fs::copy(source, &path).unwrap();
            a.request_open(path.clone());
            wait_for_io(a);
            a.draw();
            let before = a.board().clone();
            let count = before.images.len();
            assert!(count > 0);
            a.create_text(Point::new(410., 410.), "Migração · versão 3", false);
            a.nav_click(Point::new(40., 38.), false);
            wait_for_io(a);
            let copia = path.with_extension("v2.bak.nexo");
            assert_eq!(
                crate::storage::Database::open(&copia)
                    .unwrap()
                    .load()
                    .unwrap()
                    .0
                    .board,
                before
            );
            let db = rusqlite::Connection::open(&path).unwrap();
            assert_eq!(
                db.query_row("pragma user_version", [], |r| r.get::<_, i32>(0))
                    .unwrap(),
                3
            );
            assert_eq!(
                db.query_row("pragma integrity_check", [], |r| r.get::<_, String>(0))
                    .unwrap(),
                "ok"
            );
            drop(db);
            a.request_open(path);
            wait_for_io(a);
            a.draw();
            assert_eq!(a.board().images[..count], before.images);
            assert_eq!(a.board().cords, before.cords);
            assert_eq!(
                a.board().images[count].text.as_ref().unwrap().text,
                "Migração · versão 3"
            );
            println!(
                "{v} → v3: {count} elementos e {} cordas preservados",
                before.cords.len()
            );
        }
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Exercita as duas pilhas e a prévia sem transferir dados ao Windows.
fn sessao_texto_e_previa() -> Result<()> {
    with_window(|a| {
        let p = Point::new(300., 320.);
        a.create_text(p, "Original", false);
        let id = a.board().images[0].id;
        a.begin_edit(id);
        for c in " AB".encode_utf16() {
            a.input_char(c)
        }
        a.edit_key(90, true, false);
        assert_eq!(
            a.board().images[0].text.as_ref().unwrap().text,
            "Original A"
        );
        a.edit_key(89, true, false);
        a.edit_key(65, true, false);
        for _ in 0..3 {
            a.format_action(8);
        }
        assert!(a.board().images[0].text.as_ref().unwrap().justified);
        let before = a.board().clone();
        a.format_action(12);
        for c in "123456".encode_utf16() {
            a.input_char(c);
        }
        a.frame();
        a.input_char(27);
        assert_eq!(a.board(), &before);
        a.input_char(27);
        a.undo();
        assert_eq!(a.board().images[0].text.as_ref().unwrap().text, "Original");
        a.redo();
        assert_eq!(a.board(), &before);
    })
}
#[test]
#[ignore = "requer layout ABNT2 do Windows"]
// Traduz teclas no thread de ensaio com o layout ABNT2, sem enviar teclas ao desktop.
fn teclado_abnt2() -> Result<()> {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    with_window(|a| unsafe {
        let mut layouts = [HKL::default(); 64];
        let n = GetKeyboardLayoutList(Some(&mut layouts));
        let layout =
            LoadKeyboardLayoutW(w!("00010416"), ACTIVATE_KEYBOARD_LAYOUT_FLAGS(0)).unwrap();
        a.create_text(Point::new(250., 210.), "", true);
        let key = |vk: u32, shift: bool, altgr: bool| {
            let mut state = [0u8; 256];
            if shift {
                state[16] = 128;
            }
            if altgr {
                state[17] = 128;
                state[18] = 128;
                state[165] = 128;
            }
            let mut buf = [0u16; 8];
            let n = ToUnicodeEx(
                vk,
                MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC, Some(layout)),
                &state,
                &mut buf,
                0,
                Some(layout),
            );
            (n, buf[0])
        };
        let mut actual = String::new();
        for (vk, shift, base) in [
            (0xdb, false, 65),
            (0xde, false, 65),
            (0xde, true, 65),
            (0xdb, true, 65),
            (0x36, true, 85),
            (0xba, false, 0),
        ] {
            let (n, c) = key(vk, shift, false);
            let c = if n < 0 { key(base, false, false).1 } else { c };
            actual.push(char::from_u32(c as u32).unwrap());
            a.input_char(c);
        }
        let (_, alt) = key(0x51, false, true);
        a.input_char(alt);
        println!(
            "ABNT2: {actual}, AltGr+Q: {}",
            String::from_utf16_lossy(&[alt])
        );
        if !layouts[..n as usize].contains(&layout) {
            let _ = UnloadKeyboardLayout(layout);
        }
        assert_eq!(actual, "áãâàüç");
        assert_eq!(alt, '/' as u16);
        assert_eq!(a.board().images[0].text.as_ref().unwrap().text, "áãâàüç/");
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Transfere bytes de imagem e texto em memória entre quadros, sem publicar no Windows.
fn transferencia_isolada() -> Result<()> {
    with_window(|a| {
        let p = Point::new(180., 210.);
        a.import_async(
            vec![],
            vec![include_bytes!("../recursos/nexo_pino.png").to_vec()],
            p,
        );
        wait_for_io(a);
        let image = a.board().images[0].id;
        a.create_text(Point::new(650., 260.), "Ação", false);
        let text = a.board().images[1].id;
        a.editor.board.toggle_pin(image);
        a.editor.board.toggle_pin(text);
        a.editor.board.connect(image, text);
        a.select_group([image, text].into());
        let raw = a.selection_bytes().unwrap();
        a.delete();
        a.undo();
        assert_eq!(a.board().cords.len(), 1);
        a.request_open(a.library.folder.join("Destino.nexo"));
        wait_for_io(a);
        a.paste_selection(raw, p);
        wait_for_io(a);
        assert_eq!(a.board().images.len(), 2);
        assert_eq!(a.board().cords.len(), 1);
        assert_eq!(a.assets.len(), 1);
        a.undo();
        assert!(a.board().images.is_empty());
        a.redo();
        let id = a.board().images[1].id;
        a.begin_edit(id);
        let mut r = crate::rich::RichText::new(" externa");
        r.runs[0].style.family = "Georgia".into();
        r.runs[0].style.ink.rgb = 0x010203;
        a.paste_inline(r, false);
        a.input_char(27);
        let t = a.board().images[1].text.as_ref().unwrap();
        assert_eq!(t.text, "Ação externa");
        assert_eq!(t.runs.len(), 1);
        a.undo();
        assert_eq!(a.board().images[1].text.as_ref().unwrap().text, "Ação");
    })
}

#[test]
#[ignore = "requer janela DirectWrite"]
// Mede a largura natural, quebras explícitas e caixa fixa e descarta caixa vazia.
fn crescimento_texto() -> Result<()> {
    with_window(|a| {
        let p = Point::new(240., 260.);
        a.tool_key(84);
        a.start_left(p, false, false);
        a.finish_gesture(p);
        let id = a.writing.as_ref().unwrap().id;
        for c in "Texto comprido".encode_utf16() {
            a.input_char(c)
        }
        let natural = a.board().image(id).unwrap().size;
        for c in " ainda mais longo".encode_utf16() {
            a.input_char(c)
        }
        assert!(a.board().image(id).unwrap().size.x > natural.x);
        a.input_char(13);
        a.input_char('X' as u16);
        assert!(a.board().image(id).unwrap().size.y > natural.y);
        a.input_char(27);
        a.tool_key(84);
        a.start_left(p, false, false);
        a.finish_gesture(p + Point::new(100., 0.));
        let id = a.writing.as_ref().unwrap().id;
        let size = a.board().image(id).unwrap().size;
        for c in "Palavra palavra palavra palavra palavra".encode_utf16() {
            a.input_char(c)
        }
        let grown = a.board().image(id).unwrap().size;
        assert_eq!(grown.x, size.x);
        assert!(grown.y > size.y);
        a.input_char(27);
        a.tool_key(84);
        a.start_left(p, false, false);
        a.finish_gesture(p);
        a.input_char(27);
        assert_eq!(a.board().images.len(), 2);
        a.undo();
        assert_eq!(a.board().images.len(), 1);
    })
}

#[test]
#[ignore = "requer desktop Windows"]
// Testa somente quadros temporários, com destino explicitamente criado pelo tempfile.
fn notas_completas() -> Result<()> {
    let isolated = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new(240., 240.);
        a.tool_key(78);
        a.start_left(p, false, false);
        for c in "Nota de investigação".encode_utf16() {
            a.input_char(c)
        }
        let id = a.writing.as_ref().unwrap().id;
        a.input_char(27);
        a.change_note(|t| {
            t.note = 1;
            t.background.rgb = 0xaecff7;
        });
        a.change_note(|t| t.note = 3);
        assert_eq!(a.board().image(id).unwrap().size.y, 275.);
        a.undo();
        a.redo();
        a.editor.board.toggle_pin(id);
        a.select_only(id);
        a.duplicate();
        let ids: BTreeSet<_> = a.board().images.iter().map(|i| i.id).collect();
        let v: Vec<_> = ids.iter().copied().collect();
        a.editor.board.connect(v[0], v[1]);
        a.select_group(ids);
        let bytes = a.selection_bytes().unwrap();
        let dest = isolated.path().join("Notas destino.nexo");
        assert!(!dest.exists());
        a.request_open(dest);
        wait_for_io(a);
        a.paste_selection(bytes, p);
        wait_for_io(a);
        assert_eq!(a.board().images.len(), 2);
        assert_eq!(a.board().cords.len(), 1);
        assert!(
            a.board()
                .images
                .iter()
                .all(|i| i.text.as_ref().unwrap().note == 3 && i.pin.is_some())
        );
        let expected = a.board().clone();
        a.undo();
        assert!(a.board().images.is_empty());
        a.redo();
        a.draw();
        let path = a.path.clone();
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(a.board(), &expected);
    })
}
#[test]
#[ignore = "medição release com janela"]
// Mede 500 notas procedurais em janela temporária.
fn bench_notas() -> Result<()> {
    with_window(|a| {
        a.camera.zoom = 0.1;
        for k in 0..500 {
            let mut t = crate::rich::RichText::new("Nota de investigação");
            t.note = [1, 3][k % 2];
            t.background.rgb = 0xffe59b;
            t.background.alpha = 1.;
            t.runs[0].style.ink.rgb = 0x252525;
            let id = a.editor.board.add_text(
                Point::new(
                    -5600. + (k % 25) as f64 * 450.,
                    -3500. + (k / 25) as f64 * 350.,
                ),
                t,
            );
            a.editor.board.image_mut(id).unwrap().size = Point::new(420., 320.);
        }
        let mut times = vec![];
        for i in 0..70 {
            let start = Instant::now();
            a.camera.center.x = (i as f64 * 0.1).sin() * 100.;
            a.frame();
            if i >= 10 {
                times.push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
        times.sort_by(f64::total_cmp);
        println!("mediana {:.3} ms", times[times.len() / 2]);
        while a.status_changed() {}
        assert!(!a.moving());
        assert_eq!(a.poll_delay(), u32::MAX);
    })
}

#[test]
#[ignore = "requer desktop"]
// Valida integração da biblioteca e decisões de colisão em pasta de teste.
fn backup_na_biblioteca() -> Result<()> {
    let package_dir = tempfile::tempdir()?;
    with_window(|a| {
        a.create_text(Point::new(200., 200.), "Backup de teste", false);
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        let package = package_dir.path().join("teste.zip");
        a.start_backup(package.clone(), true);
        while a.busy() {
            a.status_changed();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(package.is_file());
        a.start_backup(package, false);
        while a.busy() {
            a.status_changed();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(a.modal());
        a.nav_click(Point::new(a.view().x / 2., a.view().y / 2. + 47.), false);
        while a.busy() {
            a.status_changed();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(!a.modal());
        assert_eq!(
            a.library
                .folder
                .read_dir()
                .unwrap()
                .filter_map(|e| e.ok())
                .filter(|e| e.path().extension().is_some_and(|x| x == "nexo"))
                .count(),
            2
        );
    })
}

// Exercita o mesmo fluxo das mensagens de teclado e mouse em duas bibliotecas descartáveis.
#[test]
#[ignore = "requer desktop"]
fn linhas_etapa4() -> Result<()> {
    let tmp = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new(230., 170.);
        let b = Point::new(370., 250.);
        for key in [76, 65] {
            a.tool_key(key);
            assert!(a.start_left(p, false, false));
            a.move_cursor(b, key == 82);
            a.finish_gesture(b);
            let id = *a.selected.first().unwrap();
            let i = a.board().image(id).unwrap();

            if key == 65 {
                assert_eq!(i.shape.unwrap().heads, 1);
                let q = Point::new(420., 110.);
                assert!(a.start_left(b, false, false));
                a.move_cursor(q, false);
                a.finish_gesture(q);
                let (_, start, end) = a.selected_line().unwrap();
                assert!((start - p).length() < 0.01 && (end - q).length() < 0.01);
                a.change_vector(|f| {
                    f.heads = 2;
                    f.dashed = true;
                    f.width = 8.;
                    f.stroke.alpha = 0.4;
                });
            }
            assert!(a.bar().is_none());
            a.editor.board.toggle_pin(id);
            assert!(a.board().image(id).unwrap().pin.is_none());
            a.frame();
        }
        let ids = a.board().images.iter().map(|i| i.id).collect();
        a.select_group(ids);
        let bytes = a.selection_bytes().unwrap();
        a.duplicate();
        assert_eq!(a.board().images.len(), 4);
        a.undo();
        assert_eq!(a.board().images.len(), 2);
        let path = tmp.path().join("Vetores.nexo");
        a.request_open(path.clone());
        wait_for_io(a);
        a.paste_selection(bytes, p);
        wait_for_io(a);
        let expected = a.board().clone();
        assert_eq!(expected.images.len(), 2);
        assert!(
            expected
                .images
                .iter()
                .all(|i| i.pin.is_none() && i.shape.is_some())
        );
        assert_eq!(expected.images[1].shape.unwrap().heads, 2);
        assert!(expected.cords.is_empty());
        a.undo();
        assert!(a.board().images.is_empty());
        a.redo();
        a.frame();
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(&expected, a.board());
    })
}

// Confere as barras e o efeito sobre a nota em edição sem movimentar o cursor do sistema.
#[test]
#[ignore = "requer desktop"]
fn foco_etapa4() -> Result<()> {
    with_window(|a| {
        let p = Point::new(470., 220.);
        a.tool_key(78);
        a.start_left(p, false, false);
        a.input_char(65);
        a.input_char(27);
        let id = *a.selected.first().unwrap();
        let btn = Point::new(556., 518.);
        a.start_left(btn, false, false);
        a.finish_gesture(btn);
        assert_eq!(a.board().image(id).unwrap().text.as_ref().unwrap().note, 3);
        a.editor.board.toggle_pin(id);
        let left = a.editor.board.add_pin(a.world(Point::new(200., 270.)));
        let right = a.editor.board.add_pin(a.world(Point::new(940., 270.)));
        a.editor.board.connect(left, right);
        a.editor.board.cords[0].rope = true;
        a.sync_ropes();
        a.begin_edit(id);
        a.move_cursor(Point::new(515., 310.), false);
        for _ in 0..12 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            a.frame();
        }
        assert_eq!(a.hover.borrow().pin_alpha(id, Point::default()), 0.25);
        a.finish_edit();
        a.tool_key(82);
        a.tool_key(79);
        assert!(a.tool == Tool::Select);
        a.tool_key(78);
        a.start_left(p, false, false);
        a.input_char(27);
        a.select_only(id);
        a.move_cursor(Point::new(515., 310.), false);
        for _ in 0..16 {
            std::thread::sleep(std::time::Duration::from_millis(11));
            a.frame();
        }
        assert_eq!(a.hover.borrow().pin_alpha(id, Point::default()), 1.);
    })
}

// Confere a grade, o cancelamento e a restauração com cliques apenas no diretório temporário.
#[test]
#[ignore = "requer desktop"]
fn menu_etapa5() -> Result<()> {
    with_window(|a| {
        a.tool_key(80);
        a.start_left(Point::new(260., 185.), false, false);
        a.flush().unwrap();
        a.create_text(Point::new(410., 212.), "Exemplo", false);
        a.nav_click(Point::new(40., 38.), false);
        wait_for_io(a);
        let folder = a.library.folder.clone();
        let copies = crate::storage::backup::copies(&folder).unwrap();
        assert_eq!(copies.len(), 1);
        assert_eq!(a.visible_boards(), 1);
        let w = a.view().x;
        let cloud = Point::new(w - 128., 50.);
        assert!(a.nav_click(cloud, false));
        a.frame();
        for x in [w - 80., w - 120.] {
            a.nav_click(Point::new(x, 153.), false);
            a.frame();
            a.nav_click(Point::new(w - 310., 246.), false);
            assert!(copies[0].path.exists());
            assert!(!a.busy());
        }
        a.nav_click(Point::new(w - 157., 153.), false);
        wait_for_io(a);
        assert!(folder.join("Teste - restaurado 1.nexo").exists());
        assert!(copies[0].path.exists());
    })
}

// Simula uma rotação completa e confere a posição do canto fixo e a cópia entre bibliotecas.
#[test]
#[ignore = "requer janela Direct2D"]
fn giro_janela() -> Result<()> {
    let tmp = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new;
        a.tool_key(78);
        a.start_left(p(410., 250.), false, false);
        for ch in "Pista com acento: ação".encode_utf16() {
            a.input_char(ch);
        }
        a.input_char(27);
        let id = *a.selected.first().unwrap();
        a.change_note(|t| t.note = 1);
        a.editor.board.toggle_pin(id);
        let loose = a.editor.board.add_pin(a.world(p(160., 270.)));
        a.editor.board.connect(loose, id);
        let old = a.board().clone();
        let (_, _, handle) = a.rotation_handle().unwrap();
        let center = a.screen_frame(a.board().image(id).unwrap()).center;
        assert!(a.start_left(handle, false, false));
        let q = center + p(100., -111.);
        a.move_cursor(center + p(40., -160.), false);
        a.move_cursor(q, false);
        assert!((a.board().image(id).unwrap().angle() - 42.).abs() < 0.1);
        a.move_cursor(q, true);
        a.frame();
        assert_eq!(a.state().board, old);
        a.finish_gesture(q);
        assert_eq!(a.board().image(id).unwrap().angle(), 45.);
        a.undo();
        assert_eq!(a.board(), &old);
        a.redo();
        a.select_only(id);
        let (_, _, h) = a.rotation_handle().unwrap();
        a.start_left(h, false, false);
        a.move_cursor(center + p(0., 100.), false);
        a.cancel_gesture();
        assert_eq!(a.board().image(id).unwrap().angle(), 45.);
        let f = a.screen_frame(a.board().image(id).unwrap());
        let fixed = f.center - f.turn(f.half);
        let corner = f.center + f.turn(f.half);
        assert!(a.start_left(corner, false, false));
        let drag = corner + f.turn(p(55., 15.));
        a.move_cursor(drag, false);
        a.finish_gesture(drag);
        let next = a.screen_frame(a.board().image(id).unwrap());
        assert!((next.center - next.turn(next.half) - fixed).length() < 0.001);
        assert!((next.half - p(137.5, 117.5)).length() < 0.001);
        // O mesmo caractere deve ser atingido pelos dois referenciais.
        let i = a.board().image(id).unwrap();
        let mut straight = i.clone();
        straight.rotation = 0.;
        let xy = next.center - next.half + p(65., 24.);
        let at = a.point_index(i, next.project(xy));
        assert_eq!(at, a.point_index(&straight, xy));
        assert!(at.0 > 0);
        assert!(a.text_click(next.project(xy), true, false, false, false));
        a.frame();
        assert!(a.ime_point().is_some());
        a.finish_edit();
        assert!(a.start_left(next.center, false, true));
        let end = next.center + p(266., 0.);
        a.move_cursor(end, false);
        a.finish_gesture(end);
        assert_eq!(a.board().images.last().unwrap().rotation, 45.);
        a.undo();
        a.select_only(id);
        a.duplicate();
        assert_eq!(a.board().images.last().unwrap().rotation, 45.);
        a.undo();
        a.select_group([id, loose].into());
        assert!(a.rotation_handle().is_none());
        a.select_only(loose);
        assert!(a.rotation_handle().is_none());
        a.select_only(id);
        let bytes = a.selection_bytes().unwrap();
        let path = tmp.path().join("Giro.nexo");
        a.request_open(path.clone());
        wait_for_io(a);
        a.paste_selection(bytes, p(240., 260.));
        wait_for_io(a);
        let expected = a.board().clone();
        assert_eq!(expected.images[0].rotation, 45.);
        a.nav_click(p(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(a.board(), &expected);
    })
}

// Ensaio único com cem imagens compartilhando mídia, cem textos e cem notas de cada estilo.
#[test]
#[ignore = "medição release com janela"]
fn bench_rotacao() -> Result<()> {
    with_window(|a| {
        a.camera.zoom = 0.1;
        let size = Point::new(290., 225.);
        let mut asset = 0;
        for k in 0..500 {
            let pos = Point::new(
                -4800. + (k % 25) as f64 * 385.,
                -3040. + (k / 25) as f64 * 308.,
            );
            let kind = k % 5;
            let id = if kind == 0 {
                let id = a.editor.board.add_image(pos, size);
                if asset == 0 {
                    asset = id;
                    a.bitmaps.insert(id, a.pin.clone());
                    a.assets.insert(
                        id,
                        Arc::new(include_bytes!("../recursos/nexo_pino.png").to_vec()),
                    );
                }
                a.editor.board.image_mut(id).unwrap().asset = asset;
                id
            } else {
                let mut t = crate::rich::RichText::new("Anotação de campo\nCaso 035");
                t.note = [0, 1, 1, 3][kind - 1];
                if t.note != 0 {
                    t.background.rgb = if t.note == 3 { 0xffffff } else { 0xffed91 };
                    t.background.alpha = 1.;
                    t.runs[0].style.ink.rgb = 0x242424;
                }
                a.editor.board.add_text(pos, t)
            };
            let i = a.editor.board.image_mut(id).unwrap();
            i.size = size;
            i.rotation = ((k * 37) % 179 + 1) as f64;
        }
        let mut times = vec![];
        for j in 0..70 {
            let start = Instant::now();
            a.camera.center.x = (j as f64 * 0.1).sin() * 100.;
            a.frame();
            if j >= 10 {
                times.push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
        times.sort_by(f64::total_cmp);
        println!("mediana {:.3} ms", times[times.len() / 2]);
        while a.status_changed() {}
        assert!(!a.moving());
        assert_eq!(a.poll_delay(), u32::MAX);
    })
}

// Uma imagem achatada expõe cantos vazios na envolvente e extremos fora da caixa sem giro.
#[test]
#[ignore = "requer janela Direct2D"]
fn giro_imagem_e_largura() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        let bytes = include_bytes!("../recursos/nexo_pino.png").to_vec();
        let pix = crate::media::decode(&bytes, 256).unwrap();
        a.import(vec![(bytes, pix)], p(360., 300.));
        let id = *a.selected.first().unwrap();
        let i = a.editor.board.image_mut(id).unwrap();
        i.size = p(240., 50.);
        let (_, _, h) = a.rotation_handle().unwrap();
        a.start_left(h, false, false);
        let q = p(545., 260.);
        a.move_cursor(q, true);
        a.finish_gesture(q);
        let f = a.board().image(id).unwrap().frame();
        assert_eq!(a.board().image(id).unwrap().angle(), 45.);
        a.escape();
        let corner = p(555., 240.);
        let end = corner + p(10., 10.);
        assert!(a.start_left(corner, false, false));
        a.move_cursor(end, false);
        a.finish_gesture(end);
        assert!(a.selected.is_empty());
        let extreme = a.screen(f.center + f.turn(p(100., 0.)));
        a.start_left(extreme, false, false);
        a.finish_gesture(extreme);
        assert!(a.selected.contains(&id));
        let start = extreme + p(45., -10.);
        a.start_left(start, false, false);
        a.move_cursor(extreme, false);
        a.finish_gesture(extreme);
        assert!(a.selected.contains(&id));
        // A alça lateral recompõe um texto girado mantendo a borda inicial.
        a.create_text(p(490., 370.), "Uma linha com várias palavras", true);
        a.finish_edit();
        let text = *a.selected.first().unwrap();
        let i = a.editor.board.image_mut(text).unwrap();
        i.rotation = -32.;
        let f = a.screen_frame(a.board().image(text).unwrap());
        let fixed = f.center - f.turn(f.half);
        let edge = f.center + f.turn(p(f.half.x, 0.));
        let to = edge - f.turn(p(95., 0.));
        a.start_left(edge, false, false);
        assert!(matches!(a.gesture, Some(Gesture::TextWidth { .. })));
        a.move_cursor(to, false);
        a.finish_gesture(to);
        let next = a.screen_frame(a.board().image(text).unwrap());
        assert!(next.half.x < f.half.x && next.half.y > f.half.y);
        assert!((next.center - next.turn(next.half) - fixed).length() < 0.01);
        a.begin_edit(text);
        a.input_char(13);
        let grown = a.screen_frame(a.board().image(text).unwrap());
        assert!((grown.center - grown.turn(grown.half) - fixed).length() < 0.01);
        a.finish_edit();
        a.frame();
    })
}

// Percorre atalhos, histórico, proteção e intercâmbio sem usar a área de transferência real.
#[test]
#[ignore = "requer desktop"]
fn grupos06() -> Result<()> {
    let tmp = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new;
        for x in [220., 600.] {
            a.tool_key(78);
            a.start_left(p(x, 210.), false, false);
            a.input_char(65);
            a.finish_edit();
        }
        let ids: Vec<_> = a.board().images.iter().map(|i| i.id).collect();
        for &id in &ids {
            a.editor.board.toggle_pin(id);
        }
        a.editor.board.connect(ids[0], ids[1]);
        a.select_group(ids.iter().copied().collect());
        a.organize(71, false);
        let group = a.board().images[0].group;
        assert!(group > 0 && !a.frozen_size());
        a.escape();
        let pt = p(270., 320.);
        assert!(a.start_left(pt, false, false));
        a.move_cursor(pt + p(25., 0.), false);
        a.finish_gesture(pt + p(25., 0.));
        assert_eq!(a.selected.len(), 2);
        a.undo();
        a.redo();
        a.pick_unit(ids[1], false);
        a.organize(71, true);
        assert!(a.board().images.iter().all(|i| i.group == 0));
        a.undo();
        a.pick_unit(ids[0], false);
        a.organize(76, false);
        let locked = a.board().clone();
        assert!(a.protected());
        assert!(!a.start_left(pt, false, false));
        a.delete();
        a.begin_edit(ids[0]);
        assert!(!a.editing());
        assert_eq!(&locked, a.board());
        a.escape();
        a.start_left(p(160., 140.), false, false);
        a.move_cursor(p(900., 550.), false);
        a.finish_gesture(p(900., 550.));
        assert!(a.selected.is_empty());
        a.start_left(pt, false, false);
        assert_eq!(a.selected.len(), 2);
        assert!(a.text_click(pt, false, true, false, false));
        assert_eq!(a.selected.len(), 1);
        a.pick_unit(ids[0], false);
        let bytes = a.selection_bytes().unwrap();
        a.duplicate();
        assert_eq!(a.board().cords.len(), 2);
        a.undo();
        let path = tmp.path().join("Unidades.nexo");
        a.request_open(path.clone());
        wait_for_io(a);
        a.paste_selection(bytes, pt);
        wait_for_io(a);
        let b = a.board().clone();
        assert_eq!(b.cords.len(), 1);
        assert_ne!(b.images[0].group, group);
        assert!(
            b.images.iter().all(|i| i.group != 0
                && i.group == b.images[0].group
                && i.locked
                && i.pin.is_some())
        );
        a.nav_click(p(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(a.board(), &b);
        a.pick_unit(b.images[0].id, false);
        let r = a.unlock_box().unwrap();
        a.start_left(p(r.left as f64 + 20., r.top as f64 + 20.), false, false);
        assert!(!a.protected());
        a.delete();
        assert!(a.board().images.is_empty());
        a.undo();
        assert_eq!(a.board().cords.len(), 1);
        a.navigation(9);
        assert!(a.focus);
        a.frame();
        a.navigation(9);
        assert!(!a.focus);
    })
}

// Dois movimentos usam sempre o tamanho inicial, inclusive com giro.
#[test]
#[ignore = "requer desktop"]
fn escala040() -> Result<()> {
    with_window(|a| {
        a.create_text(Point::new(280., 265.), "Escala", false);
        let id = a.board().images[0].id;
        a.select_only(id);
        a.editor.board.image_mut(id).unwrap().rotation = 32.;
        let before = a.board().clone();
        let old = before.image(id).unwrap();
        let f = a.screen_frame(old);
        let corner = f.project(f.center + f.half);
        let fixed = f.project(f.center - f.half);
        let end = fixed + (corner - fixed) * 2.;
        assert!(a.start_left(corner, false, false));
        a.move_cursor((corner + end) / 2., false);
        a.move_cursor(end, false);
        a.finish_gesture(end);
        let i = a.board().image(id).unwrap();
        assert_eq!(
            i.text.as_ref().unwrap().runs[0].style.size,
            old.text.as_ref().unwrap().runs[0].style.size * 2
        );
        assert!((i.size.x - old.size.x * 2.).abs() < 0.1);
        a.undo();
        assert_eq!(a.board(), &before);
    })
}

// A borracha desfaz por gesto, respeita bloqueio e remove o vínculo do traço.
#[test]
#[ignore = "requer desktop"]
fn desenho041() -> Result<()> {
    let dir = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new;
        let start = p(280., 300.);
        let end = p(460., 360.);
        a.tool_key(66);
        assert!(a.start_left(start, false, false));
        a.move_cursor(end, false);
        a.finish_gesture(end);
        let id = a.board().images[0].id;
        let d = a.board().image(id).unwrap().drawing.clone().unwrap();
        assert_eq!(d.points.len(), 2);
        assert!(d.points.iter().all(|p| p.pressure == 1.));
        a.undo();
        assert!(a.board().images.is_empty());
        a.redo();
        a.editor.board.toggle_pin(id);
        let other = a.editor.board.add_pin(p(310., 55.));
        a.editor.board.connect(id, other);
        a.select_only(id);
        a.organize(76, false);
        a.tool_key(69);
        let mid = (start + end) / 2.;
        a.start_left(mid, false, false);
        a.finish_gesture(mid);
        assert_eq!(a.board().cords.len(), 1);
        a.select_only(id);
        a.organize(76, false);
        let bytes = a.selection_bytes().unwrap();
        a.start_left(mid, false, false);
        a.finish_gesture(mid);
        assert!(a.board().image(id).is_none());
        assert!(a.board().cords.is_empty());
        a.undo();
        assert_eq!(a.board().cords.len(), 1);
        let path = dir.path().join("Traço.nexo");
        a.request_open(path.clone());
        wait_for_io(a);
        a.paste_selection(bytes, start);
        wait_for_io(a);
        let i = &a.board().images[0];
        assert!(i.pin.is_some());
        assert_eq!(i.drawing.as_ref(), Some(&d));
        assert!(a.board().cords.is_empty());
        a.duplicate();
        assert_eq!(a.board().images.len(), 2);
        a.undo();
        a.tool_key(1066);
        a.start_left(start, false, false);
        a.move_cursor(end, false);
        a.finish_gesture(end);
        a.frame();
        assert!(a.board().images[1].drawing.as_ref().unwrap().ink.alpha < 1.);
        let expected = a.board().clone();
        a.nav_click(p(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(a.board(), &expected);
    })
}
// Medição única solicitada: 500 traços visíveis de 32 pontos a 10%, com movimento de câmera.
#[test]
#[ignore = "medição release com janela"]
fn bench_desenho041() -> Result<()> {
    with_window(|a| {
        a.camera.zoom = 0.1;
        for k in 0..500 {
            let start = Point::new(
                (k % 25) as f64 * 385. - 4800.,
                (k / 25) as f64 * 296. - 2950.,
            );
            let points: Vec<_> = (0..32)
                .map(|j| start + Point::new(j as f64 * 10., (j as f64 * 0.29).sin() * 84.))
                .collect();
            let (origin, size, d) =
                crate::model::Drawing::build(&points, a.pens[k % 2].0, a.pens[k % 2].1);
            let id = a.editor.board.add_image(origin, size);
            let i = a.editor.board.image_mut(id).unwrap();
            i.asset = 0;
            i.drawing = Some(Arc::new(d));
        }
        let mut samples = vec![];
        for k in 0..71 {
            a.camera.center.x = (k as f64 * 0.1).sin() * 55.;
            let t = Instant::now();
            a.frame();
            if k >= 10 {
                samples.push(t.elapsed().as_secs_f64() * 1000.);
            }
        }
        samples.sort_by(f64::total_cmp);
        println!("Mediana {:.3} ms", samples[samples.len() / 2]);
    })
}

// Testa duplo clique, reexpansão, cancelamento, cópia e leitura dos bytes sem perdas.
#[test]
#[ignore = "requer desktop"]
fn recorte041() -> Result<()> {
    let dir = tempfile::tempdir_in("target")?;
    with_window(|a| {
        let p = Point::new;
        let bytes = include_bytes!("../recursos/nexo_pino.png").to_vec();
        let pix = crate::media::decode(&bytes, 360).unwrap();
        a.import(vec![(bytes.clone(), pix)], p(300., 185.));
        let id = *a.selected.first().unwrap();
        let i = a.editor.board.image_mut(id).unwrap();
        i.rotation = 30.;
        i.size = p(320., 240.);
        a.editor.board.toggle_pin(id);
        let loose = a.editor.board.add_pin(p(460., 130.));
        a.editor.board.connect(id, loose);
        let before = a.board().clone();
        let f = a.screen_frame(before.image(id).unwrap());
        assert!(a.text_click(f.center, true, false, false, false));
        assert!(a.cropping());
        a.frame();
        let start = f.project(f.center - f.half);
        let end = f.project(f.center - f.half / 2.);
        assert!(a.start_left(start, false, false));
        a.move_cursor(end, true);
        a.finish_gesture(end);
        a.frame();
        a.end_crop(true);
        let expected = a.board().clone();
        let crop = expected.image(id).unwrap().crop.unwrap();
        assert!((crop.a.x - 0.25).abs() < 0.001);
        assert_ne!(before.pin_position(id), expected.pin_position(id));
        assert_eq!(expected.cords.len(), 1);
        a.undo();
        assert_eq!(a.board(), &before);
        a.redo();
        a.select_only(id);
        let center = a.screen_frame(a.board().image(id).unwrap()).center;
        assert!(a.text_click(center, true, false, false, false));
        assert!(a.start_left(end, false, false));
        a.move_cursor(start, false);
        a.finish_gesture(start);
        a.end_crop(false);
        assert_eq!(a.board(), &expected);
        let raw = a.selection_bytes().unwrap();
        a.duplicate();
        assert_eq!(a.board().images.last().unwrap().crop, Some(crop));
        a.undo();
        let path = dir.path().join("Recorte.nexo");
        a.request_open(path.clone());
        wait_for_io(a);
        a.paste_selection(raw, p(270., 240.));
        wait_for_io(a);
        a.nav_click(p(40., 38.), false);
        wait_for_io(a);
        a.frame();
        a.request_open(path);
        wait_for_io(a);
        let i = &a.board().images[0];
        assert_eq!(i.crop, Some(crop));
        assert_eq!(&**a.assets.get(&i.asset).unwrap(), &bytes);
        let mut restored = i.clone();
        restored.apply_crop(crate::model::Crop::default());
        assert!((restored.size - p(320., 240.)).length() < 0.001);
        a.frame();
    })
}

// Exercita a geometria e a aplicação das cores sem tocar em quadros pessoais.
#[test]
#[ignore = "requer desktop Windows"]
fn barras042() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        a.create_note(p(470., 220.));
        a.input_char(65);
        let id = a.writing.as_ref().unwrap().id;
        assert!(a.toolbar_click(p(728., 142.)));
        assert!(a.text_slide.open);
        let settle = |a: &mut App| {
            std::thread::sleep(std::time::Duration::from_millis(200));
            a.frame();
        };
        settle(a);
        assert!(a.text_slide.start.is_none());
        assert!(a.toolbar_click(p(507., 142.)));
        assert!(!a.text_slide.open);
        a.input_char(27);
        let width = |a: &App| {
            let r = a.bar().unwrap().0;
            r.right - r.left
        };
        assert_eq!(width(a), 48.);
        a.start_left(p(560., 474.), false, false);
        settle(a);
        assert_eq!(width(a), 248.);
        a.start_left(p(680., 474.), false, false);
        assert_eq!(a.popup, 1);
        a.start_left(p(580., 527.), false, false);
        assert_eq!(
            a.board().image(id).unwrap().pin.as_ref().unwrap().offset,
            p(1., 0.5)
        );
        a.start_left(p(480., 474.), false, false);
        settle(a);
        assert_eq!(width(a), 48.);
        assert!(a.note_click(p(604., 519.)));
        a.picker_click(p(704., 228.));
        a.draw_preview();
        let color = |a: &App| {
            a.board()
                .image(id)
                .unwrap()
                .text
                .as_ref()
                .unwrap()
                .background
                .rgb
        };
        assert_eq!(color(a), notes::PALETTE[0]);
        a.picker_click(p(100., 340.));
        assert_eq!(color(a), notes::PALETTE[1]);
        a.undo();
        assert_eq!(color(a), notes::PALETTE[0]);
    })
}

// A origem não deve atrair a câmera quando o conteúdo está distante.
#[test]
#[ignore = "requer desktop Windows"]
fn centralizar045() -> Result<()> {
    with_window(|a| {
        let p = Point::new;
        a.editor
            .board
            .add_text(p(50000., -80000.), crate::rich::RichText::new("Distante"));
        a.camera.zoom = 1.;
        a.recentre();
        let z = a.tween.as_ref().unwrap();
        assert_eq!(z.centers.unwrap().1, p(50200., -79910.));
        assert_eq!(z.to, 1.);
        a.editor.board.add_text(
            p(54000., -80000.),
            crate::rich::RichText::new("Outra pista"),
        );
        a.recentre();
        let z = a.tween.as_ref().unwrap();
        assert_eq!(z.centers.unwrap().1, p(52200., -79910.));
        assert!(z.to < 1.);
    })
}

// Gravações consecutivas mantêm o mesmo indicador até a fila esvaziar.
#[test]
#[ignore = "requer desktop Windows"]
fn indicador_salvamento() -> Result<()> {
    with_window(|a| {
        a.save_view();
        let inicio = a.save_fade.start;
        assert!(inicio.is_some());
        a.save_view();
        assert_eq!(inicio, a.save_fade.start);
        std::thread::sleep(std::time::Duration::from_millis(220));
        a.frame();
        assert_eq!(a.save_fade.amount(), 1.);
        for _ in 0..100 {
            a.status_changed();
            if !a.save_fade.open {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::thread::sleep(std::time::Duration::from_millis(220));
        a.frame();
        assert_eq!(a.save_fade.amount(), 0.);
        assert!(a.last_save.is_none());
    })
}

// Valida o fluxo real do menu sem abrir o diálogo do sistema ou usar a biblioteca pessoal.
#[test]
#[ignore = "requer desktop Windows"]
fn painel050() -> Result<()> {
    with_window(|a| {
        a.show_png();
        assert!(!a.modal());
        a.create_text(Point::new(210., 210.), "Painel PNG", false);
        a.menu = true;
        a.start_left(Point::new(148., a.sidebar() as f64 + 307.), false, false);
        assert!(a.modal());
        a.frame();
        let center = a.view() / 2.;
        a.nav_click(center + Point::new(0., 56.), false);
        a.nav_click(center + Point::new(162., 124.), false);
        assert_eq!(a.png_name().as_deref(), Some("Teste.png"));
        let folder = tempfile::tempdir_in("target").unwrap();
        let path = folder.path().join("Teste.png");
        a.start_png(Ok(Some(path.clone())));
        for _ in 0..300 {
            a.status_changed();
            if !a.exporting() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(!a.modal());
        assert!(path.is_file());
        a.show_png();
        a.nav_click(center + Point::new(182., -133.), false);
        assert!(!a.modal());
    })
}

// Exercita alças reais em quadro misto e compara os dados antes e depois da persistência.
#[test]
#[ignore = "requer desktop Windows"]
fn grupos051() -> Result<()> {
    use crate::model::{Kind, Shape};
    with_window(|a| {
        let (mut b, assets) = exportacao_png::tests::sample();
        let p = Point::new;
        let line = b.add_image(p(165., 212.), p(96., 28.));
        let l = b.image_mut(line).unwrap();
        l.asset = 0;
        l.shape = Some(Shape::new(Kind::Line, true));
        let ids: BTreeSet<_> = b.images.iter().map(|i| i.id).collect();
        let sub = [b.images[0].id, b.images[1].id];
        let path = a.path.clone();
        a.camera.center = p(250., 120.);
        a.editor.board = b;
        a.assets = assets;
        for (&id, data) in &a.assets {
            a.bitmaps.insert(
                id,
                a.graphics
                    .upload(&crate::media::decode(data, 8192).unwrap())
                    .unwrap(),
            );
        }
        a.persist(a.assets.clone());
        a.flush().unwrap();
        a.select_group(sub.into());
        a.organize(71, false);
        a.select_group(ids.clone());
        a.organize(71, false);
        let before = a.board().clone();
        assert_eq!(before.images[0].inner.len(), 1);
        let f = a.single_frame().unwrap().1;
        let knob = f.center + f.half;
        let dest = knob + f.half * 0.5;
        assert!(a.start_left(knob, false, false));
        a.move_cursor(dest, true);
        a.finish_gesture(dest);
        let scaled = a.board().clone();
        for (i, j) in scaled.images.iter().zip(&before.images) {
            assert!((i.size - j.size * 1.25).length() < 0.001);
            assert_eq!(i.pin, j.pin);
            if let Some(t) = &i.text {
                assert_eq!(
                    t.runs[0].style.size,
                    (j.text.as_ref().unwrap().runs[0].style.size as f64 * 1.25).round() as u16
                );
            }
        }
        assert_eq!(scaled.cords[0].width, before.cords[0].width);
        a.undo();
        assert_eq!(a.board(), &before);
        a.redo();
        assert_eq!(a.board(), &scaled);
        a.select_group(ids.clone());
        let spin = |a: &mut App, deg: f64| {
            let f = a.single_frame().unwrap().1;
            let (_, _, knob) = a.rotation_handle().unwrap();
            let dest = f.center + Frame::new(p(0., 0.), p(0., 0.), deg).turn(knob - f.center);
            assert!(a.start_left(knob, false, false));
            a.move_cursor(dest, true);
            a.finish_gesture(dest);
        };
        let original = a.single_frame().unwrap().1;
        for _ in 0..4 {
            spin(a, 90.);
        }
        for (i, j) in a.board().images.iter().zip(&scaled.images) {
            assert!((i.position - j.position).length() < 1e-8);
            assert!((i.size - j.size).length() < 1e-8);
            assert_eq!(i.rotation, j.rotation);
            assert_eq!(i.group_angle, 0.);
        }
        for _ in 0..10 {
            spin(a, 15.);
            let f = a.single_frame().unwrap().1;
            assert!((f.center - original.center).length() < 1e-8);
            assert!((f.half - original.half).length() < 1e-8);
        }
        spin(a, -135.);
        a.frame();
        a.editor.board.images[0].locked = true;
        assert!(a.frozen_size() && a.rotation_handle().is_none());
        a.editor.board.images[0].locked = false;
        // Após girar, a escala continua uniforme e conserva o vértice oposto.
        let frame = a.single_frame().unwrap().1;
        let fixed = frame.center - frame.turn(frame.half);
        let start = frame.center + frame.turn(frame.half);
        let dest = fixed + (start - fixed) * 0.8;
        assert!(a.start_left(start, false, false));
        a.move_cursor(dest, false);
        a.finish_gesture(dest);
        let changed = a.single_frame().unwrap().1;
        assert!((changed.center - changed.turn(changed.half) - fixed).length() < 1e-7);
        assert!((changed.half - frame.half * 0.8).length() < 1e-7);
        a.undo();
        a.select_group(ids.clone());
        let mut expected = a.board().clone();
        assert_eq!(expected.images[0].group_angle, 15.);
        let bytes = a.selection_bytes().unwrap();
        let copy = Fragment::decode(&bytes)
            .unwrap()
            .prepare(expected.next_id, &a.assets, p(0., 0.))
            .unwrap();
        assert_ne!(copy.board.images[0].inner, expected.images[0].inner);
        assert_eq!(copy.board.images[0].inner[0].1, 15.);
        a.duplicate();
        assert_eq!(a.board().cords.len(), 2);
        a.undo();
        // Duplicar reserva IDs que o histórico não reutiliza.
        expected.next_id = a.board().next_id;
        assert_eq!(a.board(), &expected);
        a.flush().unwrap();
        a.message = None;
        let backup = path.with_extension("v8.bak.nexo");
        assert!(backup.exists());
        let old = crate::storage::Database::open(&backup)
            .unwrap()
            .load()
            .unwrap()
            .0;
        assert!(
            old.board
                .images
                .iter()
                .all(|i| i.inner.is_empty() && i.group_angle == 0.)
        );
        a.nav_click(p(40., 38.), false);
        wait_for_io(a);
        a.request_open(path);
        wait_for_io(a);
        assert_eq!(a.board(), &expected);
        a.select_group(ids);
        a.organize(71, true);
        assert_eq!(a.board().images[0].group_angle, 15.);
        assert_ne!(a.board().images[0].group, 0);
    })
}

// Alternar Shift com o mouse parado deve prender e soltar a cópia de notas e textos.
#[test]
#[ignore = "requer desktop Windows"]
fn alt_shift_duplicacao() -> Result<()> {
    with_window(|app| {
        let p = Point::new;
        for note in [true, false] {
            let at = if note { p(260., 230.) } else { p(620., 230.) };
            if note {
                app.create_note(at);
                app.input_char(65);
                app.finish_edit();
            } else {
                app.create_text(at, "Texto", false);
            }
            let id = *app.selected.first().unwrap();
            let origin = app.board().image(id).unwrap().position;
            let start = app.screen(origin) + p(12., 12.);
            assert!(app.start_left(start, false, true));
            assert!(app.shift_snap());
            for (delta, shift, expected) in [
                (p(80., 55.), false, p(80., 55.)),
                (p(80., 55.), true, p(80., 0.)),
                (p(35., 95.), true, p(0., 95.)),
                (p(35., 95.), false, p(35., 95.)),
            ] {
                app.move_cursor(start + delta, shift);
                assert_eq!(
                    app.board().images.last().unwrap().position,
                    origin + expected
                );
            }
            app.cancel_gesture();
        }
    })
}

// A escala parte sempre do texto inicial, inclusive em folhas giradas.
#[test]
#[ignore = "requer desktop Windows"]
fn escala_anotacoes() -> Result<()> {
    with_window(|a| {
        for kind in [1, 3] {
            a.create_note(Point::new(330., 210.));
            a.input_char(65);
            a.finish_edit();
            a.change_note(|t| t.note = kind);
            let id = *a.selected.first().unwrap();
            a.editor.board.image_mut(id).unwrap().rotation = if kind == 3 { 15. } else { 0. };
            let before = a.board().clone();
            let i = before.image(id).unwrap();
            let f = a.screen_frame(i);
            let fixed = f.project(f.center - f.half);
            let corner = f.project(f.center + f.half);
            let size = i.text.as_ref().unwrap().runs[0].style.size;
            assert!(a.start_left(corner, false, false));
            for scale in [0.5, 1.5, 2.] {
                a.move_cursor(fixed + (corner - fixed) * scale, false);
                assert_eq!(
                    a.board().image(id).unwrap().text.as_ref().unwrap().runs[0]
                        .style
                        .size,
                    (size as f64 * scale).round() as u16
                );
            }
            a.finish_gesture(fixed + (corner - fixed) * 2.);
            a.undo();
            assert_eq!(a.board(), &before);
        }
    })
}
