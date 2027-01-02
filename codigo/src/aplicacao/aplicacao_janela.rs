// Janela Win32, mensagens e atalhos.
use crate::{app::App, camera::Point, clipboard, graphics::Graphics};
use anyhow::{Result, anyhow};
use std::{
    cell::{Cell, RefCell},
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{Com::*, LibraryLoader::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

thread_local! {
// Preservar estilo, posição normal e estado maximizado antes da tela cheia.
static FULL:Cell<Option<(i32,i32,WINDOWPLACEMENT)>>=const{Cell::new(None)};
static UI_PERCENT:Cell<u32>=const{Cell::new(100)};
static DPI:Cell<u32>=const{Cell::new(96)};
static PAINT:Cell<bool>=const{Cell::new(false)};
static MOTION:Cell<Option<Point>>=const{Cell::new(None)};
static APP:RefCell<Option<App>>=const{RefCell::new(None)};}

// Alterna a moldura e preserva a posição que o Windows usa para restaurar a janela.
fn fullscreen(hwnd: HWND) -> windows::core::Result<()> {
    // Coordenadas físicas do monitor da janela, inclusive com origem negativa.
    unsafe {
        if let Some((style, extended, placement)) = FULL.take() {
            // Remove o recorte antes de restaurar a moldura normal.
            SetWindowRgn(hwnd, None, true);
            SetWindowLongW(hwnd, GWL_EXSTYLE, extended);
            SetWindowLongW(hwnd, GWL_STYLE, style);
            SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
            SetWindowPlacement(hwnd, &placement)?;
        } else {
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).ok()?;
            let mut placement = WINDOWPLACEMENT {
                length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            GetWindowPlacement(hwnd, &mut placement)?;
            let style = GetWindowLongW(hwnd, GWL_STYLE);
            let extended = GetWindowLongW(hwnd, GWL_EXSTYLE);
            // Na primeira abertura a janela ainda está oculta. F11 deve restaurá-la visível.
            if style & WS_VISIBLE.0 as i32 == 0 {
                placement.showCmd = SW_SHOWNORMAL.0 as u32;
            }
            FULL.set(Some((style | WS_VISIBLE.0 as i32, extended, placement)));
            SetWindowLongW(
                hwnd,
                GWL_EXSTYLE,
                extended & !(WS_EX_DLGMODALFRAME.0 as i32),
            );
            if IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            SetWindowLongW(
                hwnd,
                GWL_STYLE,
                (style & !((WS_OVERLAPPEDWINDOW | WS_MAXIMIZE).0 as i32)) | WS_POPUP.0 as i32,
            );
            let r = info.rcMonitor;
            // Evita a coincidência exata entre o buffer e o monitor durante sobreposições.
            // O Windows recorta a linha extra para ela não invadir outra tela.
            let height = r.bottom - r.top;
            let clip = CreateRectRgn(0, 0, r.right - r.left, height);
            let clipped = !clip.is_invalid() && SetWindowRgn(hwnd, Some(clip), false) != 0;
            if !clipped && !clip.is_invalid() {
                let _ = DeleteObject(clip.into());
            }
            SetWindowPos(
                hwnd,
                None,
                r.left,
                r.top,
                r.right - r.left,
                height + i32::from(clipped),
                SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE,
            )?;
        }
        Ok(())
    }
}
// Mantém o mouse e o desenho na mesma unidade lógica.
pub fn ui_dpi(percent: u32) -> f32 {
    UI_PERCENT.set(percent);
    DPI.get() as f32 * percent as f32 / 100.
}

pub fn monitor_scale() -> f64 {
    DPI.get() as f64 / 96.
}

// Normaliza o DPI do monitor.
fn dpi_value(raw: u32) -> u32 {
    // Ajuste de DPI apenas no modo de depuração, sem alterar o sistema.
    #[cfg(debug_assertions)]
    if let Some(n @ (96 | 120 | 144)) = std::env::var("NEXO_TEST_DPI")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return n;
    }
    if raw == 0 { 96 } else { raw }
}
// Converte pixels em unidades lógicas.
fn logical(p: Point) -> Point {
    p * (96. / DPI.get() as f64 * (100. / UI_PERCENT.get() as f64))
}
// Extrai coordenadas físicas da mensagem Win32.
fn physical_point(lparam: LPARAM) -> Point {
    Point::new(
        (lparam.0 as u16 as i16) as f64,
        ((lparam.0 >> 16) as u16 as i16) as f64,
    )
}
// Converte o cursor global em posição na janela.
fn client_cursor(hwnd: HWND) -> Point {
    unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = ScreenToClient(hwnd, &mut p);
        logical(Point::new(p.x as f64, p.y as f64))
    }
}
// O INI portátil prevalece sobre o JSON. Se for inválido, não abrir a biblioteca pessoal por engano.
fn portable_dir(base: &Path) -> Result<Option<PathBuf>> {
    let ini = base.join("nexo_config.ini");
    if !ini.try_exists()? {
        return Ok(None);
    }
    let text = std::fs::read_to_string(ini)?;
    let raw = text
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim().eq_ignore_ascii_case("pasta_quadros"))
        .map(|(_, value)| value.trim().trim_matches('"'))
        .filter(|v| !v.is_empty())
        .ok_or_else(|| anyhow!("Informe pasta_quadros no nexo_config.ini"))?;
    let path = base.join(raw);
    std::fs::create_dir_all(&path)?;
    Ok(Some(path))
}
// A escolha da sessão também mantém preferências na pasta portátil chamada boards.
static PORTABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
pub(crate) fn portable() -> bool {
    PORTABLE.get().copied().unwrap_or(false)
}
#[test]
// Exercita ausência, caminhos Unicode relativos e absolutos e proteção contra INI vazio.
fn portatil06() -> Result<()> {
    let dir = tempfile::tempdir_in("target")?;
    let base = dir.path().canonicalize()?;
    assert!(portable_dir(&base)?.is_none());
    // Mesmo sem o INI, não procure dados na pasta Documentos.
    assert_eq!(folder(&base)?,base.join("quadros"));
    assert!(base.join("quadros").is_dir());
    let outra=base.join("outra cópia");
    std::fs::create_dir(&outra)?;
    assert_eq!(folder(&outra)?,outra.join("quadros"));
    assert_ne!(folder(&base)?,folder(&outra)?);
    let ini = base.join("nexo_config.ini");
    std::fs::write(&ini, "\u{feff}pasta_quadros = coleção nova\r\n")?;
    let data = base.join("coleção nova");
    assert_eq!(portable_dir(&base)?, Some(data.clone()));
    assert!(data.is_dir());
    std::fs::write(&ini, format!("pasta_quadros={}", data.display()))?;
    assert_eq!(portable_dir(&base)?, Some(data));
    std::fs::write(ini, "pasta_quadros= ")?;
    assert!(portable_dir(&base).is_err());
    Ok(())
}
/// Resolve o caminho do JSON em relação ao executável, sem depender da pasta de trabalho.
/// Sem configuração explícita, a biblioteca acompanha o executável, inclusive se o INI sumir.
fn folder(base: &Path) -> Result<PathBuf> {
    let file = base.join("configuracao.json");
    if file.try_exists()? {
        #[derive(serde::Deserialize)]
        struct Configuracao {
            pasta_quadros: String,
        }
        let json = std::fs::read_to_string(file)?;
        let cfg: Configuracao = serde_json::from_str(json.trim_start_matches('\u{feff}'))?;
        if !cfg.pasta_quadros.trim().is_empty() {
            let path = base.join(cfg.pasta_quadros.trim());
            std::fs::create_dir_all(&path)?;
            return Ok(path);
        }
    }
    let local = base.join("quadros");
    std::fs::create_dir_all(&local)?;
    Ok(local)
}
// Resolve o quadro indicado na linha de comando.
fn initial_path() -> Result<PathBuf> {
    #[cfg(test)]
    if let Some(path) = drag_bench::board() {
        return Ok(path);
    }
    if let Some(path) = std::env::args_os().nth(1) {
        let path = PathBuf::from(path);
        if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("nexo"))
        {
            return Ok(path);
        }
        return Err(anyhow!("O arquivo precisa ter extensão .nexo."));
    }
    Ok(PathBuf::new())
}
// Solicita o arquivo e distingue cancelamento de falha.
fn file_dialog(hwnd: HWND, export: bool, png: Option<&str>, board: Option<&str>) -> Result<Option<PathBuf>> {
    use windows::core::Interface;
    unsafe {
        let dialog: IFileDialog = if export {
            let save: IFileSaveDialog =
                CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
            save.cast()?
        } else {
            let open: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            open.cast()?
        };
        dialog.SetTitle(if board.is_some() {
            w!("Exportar quadro")
        } else if png.is_some() {
            w!("Exportar imagem PNG")
        } else if export {
            w!("Exportar backup local")
        } else {
            w!("Importar backup local")
        })?;
        dialog.SetOptions(
            FOS_FORCEFILESYSTEM
                | if export {
                    FOS_PATHMUSTEXIST
                } else {
                    FOS_FILEMUSTEXIST
                },
        )?;
        if let Some(title) = board {
            dialog.SetDefaultExtension(w!("nexo"))?;
            dialog.SetFileName(&windows::core::HSTRING::from(title))?;
            dialog.SetFileTypes(&[windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC {
                pszName: w!("Quadro Nexo"), pszSpec: w!("*.nexo"),
            }])?;
        } else if let Some(name) = png {
            dialog.SetDefaultExtension(w!("png"))?;
            dialog.SetFileName(&windows::core::HSTRING::from(name))?;
            dialog.SetFileTypes(&[windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC {
                pszName: w!("Imagem PNG"),
                pszSpec: w!("*.png"),
            }])?;
        } else if export {
            dialog.SetDefaultExtension(w!("zip"))?;
            dialog.SetFileName(w!("Nexo-backup.zip"))?;
        } else {
            dialog.SetFileTypes(&[windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC {
                pszName: w!("Quadros e backups Nexo"), pszSpec: w!("*.nexo;*.zip"),
            }])?;
        }
        match dialog.Show(Some(hwnd)) {
            Ok(()) => {}
            Err(e) if e.code().0 as u32 == 0x800704C7 => return Ok(None),
            Err(e) => return Err(e.into()),
        }
        let ptr = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(OsString::from_wide(ptr.as_wide()));
        CoTaskMemFree(Some(ptr.0.cast()));
        if export {
            // Valida o nome definitivo, inclusive quando a extensão foi acrescentada.
            let extension = if board.is_some() { "nexo" } else if png.is_some() { "png" } else { "zip" };
            let mut path = path;
            if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case(extension)) {
                path.as_mut_os_string().push(format!(".{extension}"));
            }
            anyhow::ensure!(!path.try_exists()?, crate::storage::EXISTING_FILE);
            return Ok(Some(path));
        }
        Ok(Some(path))
    }
}
// Solicita o arquivo de quadro ou imagem.
fn open_dialog(hwnd: HWND, cover: bool) -> Result<Option<PathBuf>> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetTitle(if cover {
            w!("Imagem de capa")
        } else {
            w!("Abrir quadro Nexo")
        })?;
        dialog.SetOptions(FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)?;
        match dialog.Show(Some(hwnd)) {
            Ok(()) => {}
            Err(e) if e.code().0 as u32 == 0x800704C7 => return Ok(None),
            Err(e) => return Err(e.into()),
        }
        let ptr = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(OsString::from_wide(ptr.as_wide()));
        CoTaskMemFree(Some(ptr.0.cast()));
        if !cover
            && !path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("nexo"))
        {
            return Err(anyhow!("Selecione um arquivo .nexo."));
        }
        Ok(Some(path))
    }
}
// Aplica a operação e solicita atualização da janela.
fn change(hwnd: HWND, f: impl FnOnce(&mut App)) {
    APP.with(|slot| {
        if let Some(app) = slot.borrow_mut().as_mut() {
            f(app);
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}
// Indica se a edição de texto está ativa.
fn editing() -> bool {
    APP.with(|s| {
        s.borrow()
            .as_ref()
            .is_some_and(|a| a.editing() && !a.modal() && !a.busy())
    })
}
// Publica a seleção antes de concluir um eventual recorte.
fn abrir_link_pendente(hwnd: HWND) {
    // Solta o empréstimo da janela antes de chamar o navegador.
    let Some(url)=APP.with(|s|s.borrow_mut().as_mut()?.open_url.take()) else {return};
    let dest:Vec<u16>=url.encode_utf16().chain([0]).collect();
    let resultado=unsafe {ShellExecuteW(Some(hwnd),w!("open"),windows::core::PCWSTR(dest.as_ptr()),None,None,SW_SHOWNORMAL)};
    if resultado.0 as usize<=32 {change(hwnd,|a|a.error("Não foi possível abrir o link."));}
}
fn copy_selection(hwnd: HWND, cut: bool) {
    if let Some(t)=APP.with(|s|s.borrow().as_ref().filter(|a|a.naming()).map(App::name_selection)) {
        if !t.is_empty() {
            match clipboard::write_name(hwnd,&t) {
                Ok(()) if cut => change(hwnd,|a|a.name_insert(&[])),
                Err(e)=>change(hwnd,|a|a.error(e)), _=>{}
            }
        }
        return
    }
    if editing() {
        if let Some(t) = APP.with(|s| s.borrow().as_ref().and_then(App::selected_text)) {
            match clipboard::write_text(hwnd, &t) {
                Ok(()) if cut => change(hwnd, App::cut_inline),
                Err(e) => change(hwnd, |a| a.error(e)),
                _ => {}
            }
        }
        return;
    }
    let bytes = APP.with(|slot| {
        let app = slot.borrow();
        let a = app.as_ref()?;
        if a.home() || a.dragging() || a.modal() || a.busy() {
            return None;
        }
        Some((a.selection_bytes(),a.foto_selecionada()))
    });
    let Some((data,foto)) = bytes else {
        return;
    };
    match data.and_then(|raw| clipboard::write_selection(hwnd, &raw, foto)) {
        Ok(()) if cut => change(hwnd, |a| a.delete()),
        Ok(()) => {}
        Err(e) => change(hwnd, |a| a.error(e)),
    }
}
// Distribui o conteúdo colado conforme o foco.
fn paste(hwnd: HWND) {
    if APP.with(|s|s.borrow().as_ref().is_some_and(App::naming)) {
        match clipboard::read_text(hwnd) {
            Ok(t)=>change(hwnd,|a|a.name_insert(&t)),
            Err(e)=>change(hwnd,|a|a.error(e))
        }
        return
    }
    if APP.with(|s| s.borrow().as_ref().is_some_and(App::cropping)) {
        return;
    }
    let p = client_cursor(hwnd);
    let Some((busy, modal, home)) = APP.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|a| (a.busy(), a.modal(), a.home()))
    }) else {
        return;
    };
    if busy {
        return;
    }
    if modal {
        if let Ok(text) = clipboard::read_text(hwnd) {
            change(hwnd, |app| {
                for ch in text {
                    app.input_char(ch);
                }
            });
        }
    } else if editing() {
        use clipboard::Content;
        match clipboard::read(hwnd) {
            Ok(Content::Rich(r)) => change(hwnd, |a| a.paste_inline(r, true)),
            Ok(Content::Text(s) | Content::Url(s)) => change(hwnd, |a| {
                a.paste_inline(crate::rich::RichText::new(&s), false)
            }),
            _ => {}
        }
    } else if !home {
        use clipboard::Content;
        match clipboard::read(hwnd) {
            Ok(Content::Selection(bytes)) => change(hwnd, |app| app.paste_selection(bytes, p)),
            Ok(Content::Images(files, data)) => {
                change(hwnd, |app| app.import_async(files, data, p))
            }
            Ok(Content::Text(s) | Content::Url(s)) if !s.is_empty() => {
                change(hwnd, |a| a.create_text(p, &s, false))
            }
            Ok(Content::Rich(r)) => change(hwnd, |a| a.insert_rich(p, r)),
            Ok(_) => {}
            Err(e) => change(hwnd, |app| app.error(e)),
        }
    }
}
// Encaminha o arquivo escolhido para abertura.
fn switch(hwnd: HWND, path: &Path) {
    change(hwnd, |app| app.request_open(path.to_owned()));
}
// Solicita um novo quadro na janela.
fn new_board(hwnd: HWND) {
    change(hwnd, |app| app.create());
}
// Abre o seletor de arquivos e encaminha a escolha.
fn browse(hwnd: HWND) {
    match open_dialog(hwnd, false) {
        Ok(Some(path)) => switch(hwnd, &path),
        Ok(None) => {}
        Err(e) => change(hwnd, |app| app.error(e)),
    }
}

// Inicializa a aplicação e encerra os recursos nativos.
pub fn run() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let result = run_window();
        CoUninitialize();
        result
    }
}
// Conduz a fila de mensagens e a apresentação.
unsafe fn run_window() -> Result<()> {
    unsafe {
        let path = initial_path()?;
        let exe = std::env::current_exe()?;
        let base = exe
            .parent()
            .ok_or_else(|| anyhow!("Executável sem diretório"))?;
        // O ensaio da fila Win32 também fica inteiramente na biblioteca temporária.
        #[cfg(test)]
        let data = if drag_bench::board().is_some() {path.parent().map(Path::to_path_buf)} else {portable_dir(base)?};
        #[cfg(not(test))]
        let data = portable_dir(base)?;
        let _ = PORTABLE.set(data.is_some());
        let dir = if let Some(data) = data {
            data
        } else {
            folder(base)?
        };
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            hInstance: instance.into(),
            // Recurso ICO vinculado pelo SDK. Testes sem recurso usam o padrão.
            hIcon: LoadIconW(Some(instance.into()), windows::core::PCWSTR(101usize as _))
                .unwrap_or_default(),
            lpszClassName: w!("NexoWindow"),
            lpfnWndProc: Some(window_proc),
            style: CS_DBLCLKS,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(anyhow!("Não foi possível registrar a janela."));
        }
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            w!("Nexo"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1200,
            800,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        // Cria os buffers já no tamanho final, sem expor a janela intermediária.
        fullscreen(hwnd)?;
        let mut bounds = RECT::default();
        GetClientRect(hwnd, &mut bounds)?;
        DPI.set(dpi_value(GetDpiForWindow(hwnd)));
        let mut graphics = Graphics::editor(hwnd, bounds.right as u32, bounds.bottom as u32)?;
        graphics.set_dpi(DPI.get());
        let mut app = App::open(graphics, path, dir)?;
        app.apply_ui_zoom();
        app.preparar_menus();
        // Prepara a primeira cena antes de tornar a janela visível.
        app.frame();
        APP.with(|slot| *slot.borrow_mut() = Some(app));
        DragAcceptFiles(hwnd, true);

        let _ = ShowWindow(hwnd, SW_SHOW);
        // Repinta após a exibição caso o DXGI tenha sinalizado oclusão.
        let _ = InvalidateRect(Some(hwnd), None, false);
        #[cfg(test)]
        drag_bench::start(hwnd);
        let mut msg = MSG::default();
        let mut ready = false;
        let mut dirty = true;
        let mut previous = std::time::Instant::now();
        let mut had_focus = false;
        'main: loop {
            // Processa entradas após o sinal do DXGI para evitar a espera por WM_TIMER.
            for _ in 0..128 {
                if !PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    break;
                }
                if msg.message == WM_QUIT {
                    break 'main;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let minimized = IsIconic(hwnd).as_bool();
            let (quit, delay, handle, animated, dragging) = APP.with(|slot| {
                let mut slot = slot.borrow_mut();
                let app = slot.as_mut().unwrap();
                dirty |= app.status_changed();
                (
                    app.should_quit(),
                    app.poll_delay(),
                    app.graphics.frame_handle(),
                    app.moving() || app.graphics.pending_present.get(),
                    app.dragging(),
                )
            });
            if quit {
                DestroyWindow(hwnd)?;
                break;
            }
            dirty |= PAINT.take() || MOTION.get().is_some();
            let foreground = GetForegroundWindow() == hwnd;
            // Em tela cheia, adia também os quadros pendentes enquanto outro app tem o foco.
            let suspended = FULL.get().is_some() && !foreground;
            // Evita giro com temporizadores vencidos e limita repinturas em segundo plano.
            dirty |= foreground && !had_focus;
            had_focus = foreground;
            let cooldown = 100u32.saturating_sub(previous.elapsed().as_millis().min(100) as u32);
            let draw = !minimized && !suspended && (foreground || cooldown == 0) && (dirty || (foreground && animated));
            let delay = if minimized || !foreground {
                let wait = delay.max(80);
                if dirty && !minimized && !suspended {wait.min(cooldown.max(1))} else {wait}
            } else {delay};
            if draw && (ready || handle.is_none()) {
                let mut cursor = MOTION.take();
                if dragging
                    && !APP.with(|s| s.borrow().as_ref().is_some_and(App::tracing))
                    && GetCapture() == hwnd
                    && (GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0
                        || GetAsyncKeyState(VK_MBUTTON.0 as i32) < 0)
                {
                    cursor = Some(client_cursor(hwnd));
                }
                let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                APP.with(|slot| {
                    let mut slot = slot.borrow_mut();
                    let app = slot.as_mut().unwrap();
                    if let Some(p) = cursor
                        && p != app.cursor
                    {
                        app.move_cursor(p, shift);
                    }
                    app.frame();
                });
                previous = std::time::Instant::now();
                dirty = false;
                ready = false;
                continue;
            }
            let wait = handle.filter(|_| draw && !ready);
            let result = MsgWaitForMultipleObjectsEx(
                wait.as_ref().map(std::slice::from_ref),
                delay,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if result == WAIT_FAILED {
                return Err(windows::core::Error::from_thread().into());
            }
            if wait.is_some() && result == WAIT_OBJECT_0 {
                ready = true;
            }
        }
        APP.with(|slot| slot.borrow_mut().take());
        Ok(())
    }
}
// Distribui mensagens Win32 e retorna o resultado ao sistema.
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match message {
            WM_SETCURSOR if (lparam.0 & 0xffff)==HTCLIENT as isize && GetForegroundWindow()==hwnd => {
                if APP.with(|s|s.try_borrow().is_ok_and(|slot|slot.as_ref().is_some_and(App::custom_mouse))){SetCursor(None);return LRESULT(1);}
                // Consulta somente o controle sob o ponteiro, sem agendar um quadro.
                let p=client_cursor(hwnd);
                let kind=APP.with(|s|s.try_borrow().ok().and_then(|slot| {
                    let a=slot.as_ref()?;
                    if a.cursor_numero(p) {Some(IDC_SIZEWE)} else if let Some(n)=a.cursor_canto(p) {Some([IDC_SIZEWE,IDC_SIZENWSE,IDC_SIZENS,IDC_SIZENESW][n as usize])} else if a.name_field_at(p) || a.hex_at(p) {Some(IDC_IBEAM)} else if a.hint_at(p).is_some() || (GetKeyState(VK_CONTROL.0 as i32)<0 && GetKeyState(VK_MENU.0 as i32)>=0 && a.cursor_link(p)) {Some(IDC_HAND)} else if a.cursor_texto(p) {Some(IDC_IBEAM)} else {None}
                }));
                if let Some(id)=kind && let Ok(cursor)=LoadCursorW(None,id) {
                    SetCursor(Some(cursor));
                    return LRESULT(1)
                }
                DefWindowProcW(hwnd,message,wparam,lparam)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_DPICHANGED => {
                let dpi = dpi_value((wparam.0 & 0xffff) as u32);
                DPI.set(dpi);
                MOTION.take();
                change(hwnd, |app| {
                    app.apply_ui_zoom();
                });
                if lparam.0 != 0 {
                    let r = *(lparam.0 as *const RECT);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                LRESULT(0)
            }
            WM_SIZE => {
                change(hwnd, |app| {
                    if let Err(e) = app
                        .graphics
                        .resize(lparam.0 as u32 & 0xffff, (lparam.0 as u32 >> 16) & 0xffff)
                    {
                        app.error(e);
                    } else {
                        app.apply_ui_zoom();
                    }
                });
                LRESULT(0)
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut paint);
                PAINT.set(true);
                let _ = EndPaint(hwnd, &paint);
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let p = physical_point(lparam);
                let mut client = POINT {
                    x: p.x as i32,
                    y: p.y as i32,
                };
                let _ = ScreenToClient(hwnd, &mut client);
                let delta = (wparam.0 >> 16) as u16 as i16;
                change(hwnd, |app| {
                    if app.rolar_ajuda(logical(Point::new(client.x as f64,client.y as f64)),delta) {return}
                    if app.busy() || (app.modal() && !app.cropping()) {
                        return;
                    }
                    // A roda sobre as configurações não altera a câmera nem a biblioteca.
                    if app.roda_configuracoes(logical(Point::new(client.x as f64,client.y as f64)),delta as f32) {
                        return;
                    }
                    if app.home() {
                        app.scroll(delta as f32);
                        return;
                    }
                    if app.text_scroll(delta, logical(Point::new(client.x as f64, client.y as f64)))
                    {
                        return;
                    }
                    app.zoom(
                        1.2f64.powf(delta as f64 / 120.0),
                        logical(Point::new(client.x as f64, client.y as f64)),
                    )
                });
                LRESULT(0)
            }
            WM_RBUTTONDOWN => {
                MOTION.take();
                let mut capturar=false;
                change(hwnd, |a| capturar=a.iniciar_direita(logical(physical_point(lparam))));
                if capturar {SetCapture(hwnd);}
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                MOTION.take();
                let mut capturado=false;
                change(hwnd, |a| capturado=a.soltar_direita(logical(physical_point(lparam))));
                if capturado && GetCapture()==hwnd {let _=ReleaseCapture();}
                LRESULT(0)
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_MBUTTONDOWN => {
                let p = logical(physical_point(lparam));
                MOTION.take();
                let mut handled = false;
                let mut pick = None;
                let mut board = None;
                let mut backup = None;
                let mut png = None;
                change(hwnd, |app| {
                    let double = message == WM_LBUTTONDBLCLK;
                    if message==WM_LBUTTONDOWN && app.iniciar_numero(p){
                        if !app.custom_mouse() && let Ok(cursor)=LoadCursorW(None,IDC_SIZEWE){SetCursor(Some(cursor));}
                        handled=true;return
                    }
                    handled = (message != WM_MBUTTONDOWN
                        && app.text_click(
                            p,
                            double,
                            GetKeyState(VK_CONTROL.0 as i32) < 0,
                            GetKeyState(VK_SHIFT.0 as i32) < 0,
                            GetKeyState(VK_MENU.0 as i32) < 0,
                        ))
                        || app.nav_click(p, double);
                    pick = app.pick_cover();
                    board = app.pick_board_export();
                    backup = app.pick_backup();
                    png = app.png_name();
                });
                if let Some(name) = png {
                    let result = file_dialog(hwnd, true, Some(&name), None);
                    change(hwnd, |a| a.start_png(result));
                }
                if let Some(path) = board {
                    let title = path.file_name().unwrap_or_default().to_string_lossy();
                    match file_dialog(hwnd, true, None, Some(&title)) {
                        Ok(Some(dest)) => change(hwnd, |a| a.export_board(path, dest)),
                        Ok(None) => {}
                        Err(err) => change(hwnd, |a| a.error(err)),
                    }
                }
                if let Some(export) = backup {
                    match file_dialog(hwnd, export, None, None) {
                        Ok(Some(path)) => change(hwnd, |a| a.start_backup(path, export)),
                        Ok(None) => {}
                        Err(err) => change(hwnd, |a| a.error(err)),
                    }
                }
                if let Some(path) = pick
                    && let Ok(Some(file)) = open_dialog(hwnd, true)
                {
                    change(hwnd, |app| app.cover(path, file));
                }
                if handled {
                    abrir_link_pendente(hwnd);
                    if APP.with(|s| {
                        s.borrow()
                            .as_ref()
                            .is_some_and(|a| a.dragging() || a.picker_drag() || a.selecting() || a.name_dragging())
                    }) {
                        SetCapture(hwnd);
                    }
                    return LRESULT(0);
                }
                let mut capture = false;
                change(hwnd, |app| {
                    if message == WM_MBUTTONDOWN || GetKeyState(VK_SPACE.0 as i32) < 0 {
                        app.start_pan(p);
                        capture = true;
                    } else {
                        capture = app.start_left(
                            p,
                            GetKeyState(VK_SHIFT.0 as i32) < 0,
                            GetKeyState(VK_MENU.0 as i32) < 0,
                        );
                    }
                });
                if capture {
                    SetCapture(hwnd);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                // Uma janela inativa não precisa recalcular dicas, máscaras e hit tests.
                // A captura preserva o arraste que começou na janela.
                if GetForegroundWindow() != hwnd && GetCapture() != hwnd {
                    return LRESULT(0);
                }
                let mut tracking = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                if !APP.with(|slot| slot.borrow().as_ref().is_some_and(App::dragging)) {
                    let _ = TrackMouseEvent(&mut tracking);
                }
                // A fila da câmera pode saltar posições, o traço deve receber todas as amostras.
                let p = logical(physical_point(lparam));
                if APP.with(|slot| slot.borrow().as_ref().is_some_and(App::name_dragging)) {
                    change(hwnd,|a|a.name_motion(p));
                } else if APP.with(|slot| slot.borrow().as_ref().is_some_and(App::tracing)) {
                    // Durante a captura, movimentos sem o botão pressionado não fazem parte do traço.
                    if button_stroke(wparam.0) {
                        change(hwnd, |a| a.move_cursor(p, false));
                    }
                } else {
                    MOTION.set(Some(p));
                }
                LRESULT(0)
            }
            0x02A3 => {
                change(hwnd, |app| {
                    if !app.dragging() {
                        MOTION.take();
                        app.leave_cursor();
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONUP | WM_MBUTTONUP => {
                MOTION.take();
                change(hwnd, |app| {
                    let p = logical(physical_point(lparam));
                    if app.name_dragging() {app.name_motion(p);app.name_release();return}
                    app.move_cursor(p, GetKeyState(VK_SHIFT.0 as i32) < 0);
                    app.finish_gesture(p);
                });
                let _ = ReleaseCapture();
                if GetForegroundWindow()==hwnd && GetCapture().is_invalid() {
                    SendMessageW(hwnd,WM_SETCURSOR,Some(WPARAM(hwnd.0 as usize)),Some(LPARAM(HTCLIENT as isize)));
                }
                LRESULT(0)
            }
            WM_CAPTURECHANGED => {
                change(hwnd, |app| {app.name_release();app.cancel_gesture()});
                LRESULT(0)
            }
            WM_DROPFILES => {
                let drop = HDROP(wparam.0 as *mut _);
                let mut p = POINT::default();
                let _ = DragQueryPoint(drop, &mut p);
                let files = clipboard::drop_paths(drop);
                DragFinish(drop);
                change(hwnd, |app| {
                    if app.modal() {
                        return;
                    }
                    app.receber_arquivos(files, logical(Point::new(p.x as f64, p.y as f64)))
                });
                LRESULT(0)
            }
            WM_FONTCHANGE => {
                change(hwnd, App::refresh_fonts);
                LRESULT(0)
            }
            WM_KILLFOCUS => {
                MOTION.take();
                APP.with(|s| {
                    if let Ok(mut slot) = s.try_borrow_mut()
                        && let Some(a) = slot.as_mut() {
                        a.leave_cursor();
                    }
                });
                PAINT.set(true);
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            WM_SETFOCUS => {
                // Ao voltar, amostrar a posição atual, mesmo com o mouse parado.
                MOTION.set(Some(client_cursor(hwnd)));
                PAINT.set(true);
                if APP.with(|s| s.borrow().as_ref().is_some_and(|a| a.fonts_missing())) {
                    change(hwnd, App::refresh_fonts);
                }
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION if editing() => {
                use windows::Win32::UI::Input::Ime::*;
                let ctx = ImmGetContext(hwnd);
                if !ctx.0.is_null() {
                    if let Some(p) = APP.with(|s| s.borrow().as_ref().and_then(App::ime_point)) {
                        let pos = POINT {
                            x: p.x as i32,
                            y: p.y as i32,
                        };
                        let _ = ImmSetCompositionWindow(
                            ctx,
                            &COMPOSITIONFORM {
                                dwStyle: CFS_POINT,
                                ptCurrentPos: pos,
                                ..Default::default()
                            },
                        );
                        let _ = ImmSetCandidateWindow(
                            ctx,
                            &CANDIDATEFORM {
                                dwStyle: CFS_CANDIDATEPOS,
                                ptCurrentPos: pos,
                                ..Default::default()
                            },
                        );
                    }
                    if message == WM_IME_COMPOSITION && lparam.0 as u32 & GCS_RESULTSTR.0 != 0 {
                        let n = ImmGetCompositionStringW(ctx, GCS_RESULTSTR, None, 0);
                        if n > 0 {
                            let mut buf = vec![0u16; n as usize / 2];
                            let size = ImmGetCompositionStringW(
                                ctx,
                                GCS_RESULTSTR,
                                Some(buf.as_mut_ptr().cast()),
                                n as u32,
                            );
                            if size > 0 {
                                let text = String::from_utf16_lossy(&buf[..size as usize / 2]);
                                change(hwnd, |a| {
                                    a.paste_inline(crate::rich::RichText::new(&text), false)
                                });
                                let _ = ImmReleaseContext(hwnd, ctx);
                                return LRESULT(0);
                            }
                        }
                    }
                    let _ = ImmReleaseContext(hwnd, ctx);
                }
                DefWindowProcW(hwnd, message, wparam, lparam)
            }
            WM_CHAR => {
                if wparam.0 == 9 && GetKeyState(VK_CONTROL.0 as i32) < 0 {
                    return LRESULT(0);
                }
                change(hwnd, |app| app.input_char(wparam.0 as u16));
                if wparam.0==13 {abrir_link_pendente(hwnd);}
                LRESULT(0)
            }
            WM_COPY | WM_CUT => {
                copy_selection(hwnd, message == WM_CUT);
                LRESULT(0)
            }
            WM_PASTE => {
                paste(hwnd);
                LRESULT(0)
            }
            // O indicador de ângulo acompanha o Shift mesmo sem novo WM_MOUSEMOVE.
            WM_KEYDOWN | WM_KEYUP
                if wparam.0 == VK_SHIFT.0 as usize
                    && APP.with(|s| s.borrow().as_ref().is_some_and(App::shift_snap)) =>
            {
                if message == WM_KEYUP || lparam.0 & (1 << 30) == 0 {
                    change(hwnd, |a| a.move_cursor(a.cursor, message == WM_KEYDOWN));
                }
                LRESULT(0)
            }
            // Ignorar a repetição automática da tecla F11.
            // Atualiza a mão inclusive quando Ctrl muda com o ponteiro parado.
            WM_KEYDOWN | WM_KEYUP if wparam.0==VK_CONTROL.0 as usize => {
                if message==WM_KEYUP || lparam.0 & (1<<30)==0 {
                    let mut pt=POINT::default();
                    if GetCursorPos(&mut pt).is_ok() && WindowFromPoint(pt)==hwnd {
                        SendMessageW(hwnd,WM_SETCURSOR,Some(WPARAM(hwnd.0 as usize)),Some(LPARAM(HTCLIENT as isize)));
                    }
                }
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_F11.0 as usize => {
                if lparam.0 & (1 << 30) == 0
                    && let Err(err) = fullscreen(hwnd)
                {
                    change(hwnd, |app| app.error(err));
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                if APP.with(|s|s.borrow().as_ref().is_some_and(App::ajuda_aberta)) {
                    change(hwnd, |a| a.tecla_ajuda(wparam.0 as u32));
                    return LRESULT(0)
                }
                // Enter confirma a área provisória. Esc descarta sem criar histórico.
                if APP.with(|s| s.borrow().as_ref().is_some_and(App::cropping)) {
                    if matches!(wparam.0, 13 | 27) {
                        change(hwnd, |a| a.end_crop(wparam.0 == 13));
                        let _ = ReleaseCapture();
                    }
                    return LRESULT(0);
                }
                let ctrl =
                    GetKeyState(VK_CONTROL.0 as i32) < 0 && GetKeyState(VK_RMENU.0 as i32) >= 0;
                if APP.with(|s|s.borrow().as_ref().is_some_and(App::hex_open)) {
                    let shift=GetKeyState(VK_SHIFT.0 as i32)<0;
                    match (ctrl,wparam.0) {
                        (true,67|88)=> {
                            let t=APP.with(|s|s.borrow().as_ref().unwrap().hex_selection());
                            if !t.is_empty() && clipboard::write_name(hwnd,&t).is_ok() && wparam.0==88 {
                                change(hwnd,|a|a.hex_key(46,false,false));
                            }
                        }
                        (true,86)=>paste(hwnd),
                        (_,35|36|37|39|46)=>change(hwnd,|a|a.hex_key(wparam.0 as u32,ctrl,shift)),
                        _=>{}
                    }
                    return LRESULT(0)
                }
                if APP.with(|s|s.borrow().as_ref().is_some_and(App::naming)) {
                    let shift=GetKeyState(VK_SHIFT.0 as i32)<0;
                    match (ctrl,wparam.0) {
                        (true,67|88)=>copy_selection(hwnd,wparam.0==88),
                        (true,86)=>paste(hwnd),
                        (false,8)=>{}, // O Backspace comum chega por WM_CHAR.
                        _=>change(hwnd,|a|a.name_key(wparam.0 as u32,ctrl,shift))
                    }
                    return LRESULT(0)
                }
                if ctrl && wparam.0 == 0x56 {
                    paste(hwnd);
                    return LRESULT(0);
                }
                let blocked = APP.with(|slot| {
                    slot.borrow()
                        .as_ref()
                        .is_some_and(|a| a.modal() || a.busy())
                });
                if blocked {
                    return LRESULT(0);
                }
                let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                let tecla=wparam.0 as u32;
                if matches!((ctrl,tecla),(false,86)|(true,50|98))
                    && APP.with(|slot|slot.borrow_mut().as_mut().is_some_and(|a|a.atalho_selecao(tecla,ctrl))) {
                    if !ctrl && GetCapture()==hwnd {let _=ReleaseCapture();}
                    let _=InvalidateRect(Some(hwnd),None,false);
                    return LRESULT(0)
                }
                if editing() {
                    match (ctrl, wparam.0) {
                        (true, 67 | 88) => copy_selection(hwnd, wparam.0 == 88),
                        _ => change(hwnd, |a| a.edit_key(wparam.0 as u32, ctrl, shift)),
                    };
                    return LRESULT(0);
                }
                match (ctrl, wparam.0 as u32) {
                    (false,k @ 37..=40) => change(hwnd, |a| a.navegar_seta(k,shift)),
                    (false, k @ (33 | 34)) => change(hwnd, |a| a.layer_step(k == 33)),
                    (false, 113) => change(hwnd, |app| app.rename()),
                    (false, 66) => change(hwnd, |app| app.tool_key(if shift { 1066 } else { 66 })),
                    (false, k @ (69 | 72 | 80 | 67 | 84 | 78 | 76 | 65)) => {
                        change(hwnd, |app| app.tool_key(k))
                    }
                    (true, 0x43) => copy_selection(hwnd, false),
                    (true, 0x58) => copy_selection(hwnd, true),
                    (true, k @ (71 | 76)) => change(hwnd, |a| a.organize(k, shift)),
                    (true, 0x44) => change(hwnd, |app| app.duplicate()),
                    (true, 0x5A) => change(hwnd, |app| if shift { app.redo() } else { app.undo() }),
                    (true, 0x59) => change(hwnd, |app| app.redo()),
                    (true, 0x53) => change(hwnd, |app| {
                        if let Err(e) = app.flush() {
                            app.error(e);
                        }
                    }),
                    (true, 0x4E) => new_board(hwnd),
                    (true, 0x4F) => browse(hwnd),
                    (true, k @ 48..=51) => change(hwnd, |a| a.navigation(k)),
                    (false, 9) if !shift && lparam.0 & (1 << 30) == 0 => {
                        change(hwnd, |a| a.navigation(9))
                    }
                    (false, k) if k == VK_DELETE.0 as u32 || k == VK_BACK.0 as u32 => change(hwnd, |app| app.excluir_com_foco()),
                    (false, k) if k == VK_ESCAPE.0 as u32 => {
                        change(hwnd, |app| app.escape());
                        let _ = ReleaseCapture();
                    }
                    _ => return DefWindowProcW(hwnd, message, wparam, lparam),
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                change(hwnd, |app| app.request_quit());
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, wparam, lparam),
        }
    }
}
#[cfg(test)]
#[path = "../../../testes/medicao_arraste.rs"]
pub(crate) mod drag_bench;
#[test]
// Teste de regressão de janela win32, mensagens e atalhos com verificação das condições esperadas.
fn dpi_converts_mouse_and_canvas_uniformly() {
    for dpi in [96, 120, 144] {
        DPI.set(dpi);
        let client = Point::new(180., 360.) * (dpi as f64 / 96.);
        assert_eq!(logical(client), Point::new(180., 360.));
        // O mesmo ponto físico continua sob o cursor em qualquer escala.
        for percent in (80..=150).step_by(10) {
            let factor = ui_dpi(percent) as f64 / 96.;
            assert!((logical(client) * factor - client).length() < 0.001);
        }
        ui_dpi(100);
    }
    DPI.set(96);
}

// A linha de comando precisa preservar espaços e acentos no aplicativo e no quadro.
fn open_command(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}
#[test]
fn associacao040() {
    assert_eq!(
        open_command(Path::new(r"C:\Nexo portátil\Nexo.exe")),
        r#""C:\Nexo portátil\Nexo.exe" "%1""#
    );
}
// Lê apenas o cadastro desta cópia, sem consultar o Registro a cada quadro.
fn read_class(tail: &str) -> Result<String> {
    use windows::{Win32::System::Registry::*, core::{HSTRING, PCWSTR}};
    let root = HKEY_CURRENT_USER;
    let key = |tail: &str| HSTRING::from(format!(r"Software\Classes\{tail}"));
    let mut data = vec![0u16; 32768];
    let mut len = (data.len() * 2) as u32;
    let result = unsafe {
        RegGetValueW(
            root,
            &key(tail),
            PCWSTR::null(),
            RRF_RT_REG_SZ,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut len),
        )
    };
    if result == ERROR_FILE_NOT_FOUND || result == ERROR_PATH_NOT_FOUND {
        return Ok(String::new());
    }
    result.ok()?;
    Ok(String::from_utf16_lossy(
        &data[..(len as usize / 2).saturating_sub(1)],
    ))
}
const COMMAND: &str = r"Nexo.Quadro\shell\open\command";
pub(crate) fn associated() -> Result<bool> {
    Ok(read_class(COMMAND)?.eq_ignore_ascii_case(&open_command(&std::env::current_exe()?)))
}
// Só a classe do Nexo é transferida. A escolha protegida do Windows continua intacta.
pub(crate) fn outra_instalacao()->Result<Option<String>>{
    let dono=read_class(COMMAND)?;
    Ok((!dono.is_empty() && !dono.eq_ignore_ascii_case(&open_command(&std::env::current_exe()?))).then_some(dono))
}
pub(crate) fn autoriza_troca(atual:&str, nosso:&str, ativar:bool, confirmado:Option<&str>)->bool{
    atual.is_empty() || atual.eq_ignore_ascii_case(nosso) || (ativar && confirmado==Some(atual))
}
pub(crate) fn associate(enable: bool, confirmado:Option<&str>) -> Result<()> {
    if cfg!(test) {anyhow::bail!("Registro real desativado nos testes.")}
    use windows::{
        Win32::System::Registry::*,
        core::{HSTRING, PCWSTR},
    };
    let root = HKEY_CURRENT_USER;
    let key = |tail: &str| HSTRING::from(format!(r"Software\Classes\{tail}"));
    let class = "Nexo.Quadro";
    let command = COMMAND;
    let exe = std::env::current_exe()?;
    let set = |tail: &str, text: &str| -> Result<()> {
        let data = HSTRING::from(text);
        unsafe {
            RegSetKeyValueW(
                root,
                &key(tail),
                PCWSTR::null(),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                ((data.len() + 1) * 2) as u32,
            )
            .ok()?;
        }
        Ok(())
    };
    let current = read_class(".nexo")?;
    let owner = read_class(command)?;
    // Reconfere o dono para não substituir uma instalação diferente da exibida.
    if !autoriza_troca(&owner,&open_command(&exe),enable,confirmado) {
        anyhow::bail!("A associação mudou. Confira novamente antes de trocar.");
    }
    if enable {
        set(command, &open_command(&exe))?;
        set(
            r"Nexo.Quadro\DefaultIcon",
            &format!("\"{}\",0", exe.display()),
        )?;
        set(class, "Quadro do Nexo")?;
        if current.is_empty() || current == class {
            set(".nexo", class)?;
        }
        // Anuncia a opção mesmo quando o Windows preserva outro aplicativo como padrão.
        unsafe {
            RegSetKeyValueW(
                root,
                &key(r".nexo\OpenWithProgids"),
                &HSTRING::from(class),
                REG_NONE.0,
                None,
                0,
            )
            .ok()?;
        }
    } else {
        if owner.is_empty() {
            return Ok(());
        }
        unsafe {
            if current == class {
                RegDeleteKeyValueW(root, &key(".nexo"), PCWSTR::null()).ok()?;
            }
            let result =
                RegDeleteKeyValueW(root, &key(r".nexo\OpenWithProgids"), &HSTRING::from(class));
            if result != ERROR_FILE_NOT_FOUND && result != ERROR_PATH_NOT_FOUND {
                result.ok()?;
            }
            RegDeleteTreeW(root, &key(class)).ok()?;
        }
    }
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}

// MK_LBUTTON sinaliza o arraste na própria amostra de WM_MOUSEMOVE.
fn button_stroke(flags: usize) -> bool {
    flags & 1 != 0
}
#[test]
fn amostras041() {
    assert!(!button_stroke(0));
    assert!(!button_stroke(4));
    assert!(button_stroke(1));
    assert!(button_stroke(5));
}
