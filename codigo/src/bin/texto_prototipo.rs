// Experimento isolado de texto rico.
// Experimento isolado de texto DirectWrite, sem abrir quadros.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[allow(dead_code)]
#[path = "../quadro/quadro_camera.rs"]
mod camera;
#[allow(dead_code)]
#[path = "../interface/interface_graficos.rs"]
mod graphics;
use anyhow::Result;
use graphics::{Graphics, color, rect};
use std::{cell::RefCell, ops::Range};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Direct2D::*, DirectWrite::*, Gdi::*},
        System::{Com::*, DataExchange::*, LibraryLoader::*, Memory::*, Ole::CF_UNICODETEXT},
        UI::{Input::KeyboardAndMouse::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
    core::{BOOL, PCWSTR, w},
};
use windows_numerics::Vector2;

const ORIGIN_X: f32 = 38.0;
const ORIGIN_Y: f32 = 125.0;
const FONTS: [&str; 4] = ["Segoe UI", "Arial", "Georgia", "Consolas"];

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Style {
    font: usize,
    bold: bool,
    italic: bool,
    link: bool,
}

#[derive(Default)]
struct Document {
    text: Vec<u16>,
    styles: Vec<Style>,
    caret: usize,
    anchor: usize,
    typing: Style,
}
impl Document {
    // Normaliza os extremos da seleção.
    fn range(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    // Recua sem dividir um par UTF-16.
    fn prev(&self, at: usize) -> usize {
        if at == 0 {
            return 0;
        }
        let mut next = at - 1;
        if (0xdc00..=0xdfff).contains(&self.text[next])
            && next > 0
            && (0xd800..=0xdbff).contains(&self.text[next - 1])
        {
            next -= 1;
        }
        next
    }
    // Avança sem dividir um par substituto UTF-16.
    fn next(&self, at: usize) -> usize {
        if at >= self.text.len() {
            return self.text.len();
        }
        let extra = usize::from(
            (0xd800..=0xdbff).contains(&self.text[at])
                && at + 1 < self.text.len()
                && (0xdc00..=0xdfff).contains(&self.text[at + 1]),
        );
        at + 1 + extra
    }
    // Posiciona o cursor preservando a âncora quando solicitado.
    fn set_caret(&mut self, index: usize, extend: bool) {
        self.caret = index.min(self.text.len());
        if !extend {
            self.anchor = self.caret;
        }
        self.typing = self
            .styles
            .get(self.caret.saturating_sub(1))
            .copied()
            .unwrap_or_default();
    }
    // Obtém o estilo que a barra deve apresentar.
    fn selected_style(&self) -> Style {
        let range = self.range();
        if range.is_empty() {
            self.typing
        } else {
            self.styles[range.start]
        }
    }
    // Substitui texto e estilos no mesmo intervalo.
    fn replace(&mut self, range: Range<usize>, text: &[u16], style: Style) {
        let start = range.start;
        self.text.splice(range.clone(), text.iter().copied());
        self.styles
            .splice(range, std::iter::repeat_n(style, text.len()));
        self.caret = start + text.len();
        self.anchor = self.caret;
        self.typing = style;
    }
    // Substitui a seleção pelo texto recebido.
    fn insert(&mut self, text: &[u16]) {
        self.replace(self.range(), text, self.typing);
    }
    // Converte a string para UTF-16 antes de inserir.
    fn insert_str(&mut self, text: &str) {
        self.insert(&text.encode_utf16().collect::<Vec<_>>());
    }
    // Remove a seleção ou o caractere adjacente.
    fn erase(&mut self, back: bool) {
        let mut range = self.range();
        if range.is_empty() {
            if back {
                range = self.prev(self.caret)..self.caret;
            } else {
                range = self.caret..self.next(self.caret);
            }
        }
        self.replace(range, &[], self.typing);
    }
    // Aplica o estilo à seleção ou à digitação futura.
    fn format(&mut self, f: impl Fn(Style) -> Style) {
        let range = self.range();
        if range.is_empty() {
            self.typing = f(self.typing);
        } else {
            for style in &mut self.styles[range] {
                *style = f(*style);
            }
            self.typing = f(self.typing);
        }
    }
    // Localiza o início do parágrafo corrente.
    fn paragraph_start(&self) -> usize {
        self.text[..self.caret]
            .iter()
            .rposition(|&c| c == 10)
            .map_or(0, |p| p + 1)
    }
    // Localiza a próxima quebra ou o fim do texto.
    fn paragraph_end(&self) -> usize {
        self.text[self.caret..]
            .iter()
            .position(|&c| c == 10)
            .map_or(self.text.len(), |p| p + self.caret)
    }
    // Detecta marcador no começo do parágrafo.
    fn has_bullet(&self, start: usize) -> bool {
        self.text.get(start..start + 2) == Some(&[0x2022, 32])
    }
    // Alterna marcadores ou numeração nos parágrafos.
    fn list(&mut self) {
        let start = self.paragraph_start();
        if self.has_bullet(start) {
            self.replace(start..start + 2, &[], self.typing);
        } else {
            self.replace(start..start, &[0x2022, 32], self.typing);
        }
    }
    // Insere a quebra e continua ou encerra a lista.
    fn newline(&mut self) {
        if self.has_bullet(self.paragraph_start()) {
            self.insert_str("\n• ");
        } else {
            self.insert_str("\n");
        }
    }
    // Preenche o exemplo de edição com estilos diferentes.
    fn seed() -> Self {
        let mut d = Self::default();
        d.typing.bold = true;
        d.insert_str("Nexo — edição de texto rico\n");
        d.typing = Style {
            font: 2,
            ..Style::default()
        };
        d.insert_str("Selecione este trecho para alterar a fonte.\n");
        d.typing = Style {
            italic: true,
            ..Style::default()
        };
        d.insert_str("Experimente digitar: ação, café, coração, português.\n");
        d.typing = Style::default();
        d.insert_str("• Primeiro item\n• Segundo item\n");
        d.typing.link = true;
        d.insert_str("https://example.com");
        d.typing = Style::default();
        d.insert_str("\n\nEscreva aqui: ");
        d
    }
}
struct Editor {
    g: Graphics,
    write: IDWriteFactory,
    text_format: IDWriteTextFormat,
    link_brush: ID2D1SolidColorBrush,
    doc: Document,
    installed: Vec<usize>,
    font_count: u32,
    selecting: bool,
}
impl Editor {
    // Inicializa o tipo com os parâmetros de origem.
    fn new(g: Graphics) -> Result<Self> {
        unsafe {
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let text_format = write.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                20.0,
                w!("pt-BR"),
            )?;
            let mut collection = None;
            write.GetSystemFontCollection(&mut collection, true)?;
            let collection = collection.expect("font collection");
            let font_count = collection.GetFontFamilyCount();
            let mut installed = Vec::new();
            for (index, name) in FONTS.iter().enumerate() {
                let n: Vec<_> = name.encode_utf16().chain([0]).collect();
                let mut at = 0;
                let mut exists = BOOL(0);
                collection.FindFamilyName(PCWSTR(n.as_ptr()), &mut at, &mut exists)?;
                if exists.as_bool() {
                    installed.push(index);
                }
            }
            if installed.is_empty() {
                installed.push(0);
            }
            let link_brush = g
                .context
                .CreateSolidColorBrush(&color(0.45, 0.72, 1.0, 1.0), None)?;
            Ok(Self {
                g,
                write,
                text_format,
                link_brush,
                doc: Document::seed(),
                installed,
                font_count,
                selecting: false,
            })
        }
    }
    // Obtém o layout e reaproveita a composição quando possível.
    fn layout(&self) -> Result<IDWriteTextLayout> {
        unsafe {
            let layout = self.write.CreateTextLayout(
                &self.doc.text,
                &self.text_format,
                (self.g.width as f32 - 76.0).max(200.0),
                10000.0,
            )?;
            let mut start = 0;
            while start < self.doc.styles.len() {
                let style = self.doc.styles[start];
                let mut end = start + 1;
                while end < self.doc.styles.len() && self.doc.styles[end] == style {
                    end += 1;
                }
                let range = DWRITE_TEXT_RANGE {
                    startPosition: start as u32,
                    length: (end - start) as u32,
                };
                let font = if self.installed.contains(&style.font) {
                    FONTS[style.font]
                } else {
                    "Arial"
                };
                let name: Vec<_> = font.encode_utf16().chain([0]).collect();
                layout.SetFontFamilyName(PCWSTR(name.as_ptr()), range)?;
                layout.SetFontWeight(
                    if style.bold {
                        DWRITE_FONT_WEIGHT_BOLD
                    } else {
                        DWRITE_FONT_WEIGHT_NORMAL
                    },
                    range,
                )?;
                layout.SetFontStyle(
                    if style.italic {
                        DWRITE_FONT_STYLE_ITALIC
                    } else {
                        DWRITE_FONT_STYLE_NORMAL
                    },
                    range,
                )?;
                if style.link {
                    layout.SetUnderline(true, range)?;
                    layout.SetDrawingEffect(&self.link_brush, range)?;
                }
                start = end;
            }
            Ok(layout)
        }
    }
    // Testa se o ponto atinge a região.
    fn hit(&self, x: f32, y: f32) -> usize {
        let Ok(layout) = self.layout() else {
            return self.doc.caret;
        };
        unsafe {
            let (mut trailing, mut inside) = (BOOL(0), BOOL(0));
            let mut metrics = DWRITE_HIT_TEST_METRICS::default();
            if layout
                .HitTestPoint(
                    x - ORIGIN_X,
                    y - ORIGIN_Y,
                    &mut trailing,
                    &mut inside,
                    &mut metrics,
                )
                .is_ok()
            {
                (metrics.textPosition as usize
                    + if trailing.as_bool() {
                        metrics.length as usize
                    } else {
                        0
                    })
                .min(self.doc.text.len())
            } else {
                self.doc.caret
            }
        }
    }
    // Calcula as coordenadas visuais do cursor.
    fn caret_position(&self, layout: &IDWriteTextLayout) -> (f32, f32, f32) {
        let (mut x, mut y) = (0.0, 0.0);
        let mut metrics = DWRITE_HIT_TEST_METRICS::default();
        unsafe {
            let _ = layout.HitTestTextPosition(
                self.doc.caret as u32,
                false,
                &mut x,
                &mut y,
                &mut metrics,
            );
        }
        (x + ORIGIN_X, y + ORIGIN_Y, metrics.height.max(21.0))
    }
    // Desenha o quadro ou a biblioteca e apresenta a cena.
    fn draw(&self) {
        let g = &self.g;
        let white = color(0.94, 0.94, 0.94, 1.0);
        let panel = color(0.08, 0.08, 0.08, 1.0);
        g.begin();
        g.label(
            "NEXO  /  Protótipo isolado — texto rico",
            rect(22.0, 12.0, 580.0, 27.0),
            white,
        );
        g.label(
            &format!(
                "{} famílias de fontes detectadas no Windows",
                self.font_count
            ),
            rect(22.0, 42.0, 600.0, 24.0),
            color(0.65, 0.65, 0.65, 1.0),
        );
        let style = self.doc.selected_style();
        for (x, w, label, active) in [
            (
                22.0,
                172.0,
                format!("Fonte: {}  ›", FONTS[style.font]),
                false,
            ),
            (204.0, 104.0, "Negrito".into(), style.bold),
            (318.0, 92.0, "Itálico".into(), style.italic),
            (
                420.0,
                92.0,
                "Lista".into(),
                self.doc.has_bullet(self.doc.paragraph_start()),
            ),
            (522.0, 92.0, "Link".into(), style.link),
        ] {
            g.fill(
                rect(x, 72.0, w, 34.0),
                if active {
                    color(0.23, 0.23, 0.23, 1.0)
                } else {
                    panel
                },
            );
            g.label(&label, rect(x + 10.0, 80.0, w - 12.0, 26.0), white);
        }
        if let Ok(layout) = self.layout() {
            unsafe {
                let range = self.doc.range();
                if !range.is_empty() {
                    let mut hits = vec![DWRITE_HIT_TEST_METRICS::default(); range.len() + 1];
                    let mut count = 0;
                    if layout
                        .HitTestTextRange(
                            range.start as u32,
                            range.len() as u32,
                            ORIGIN_X,
                            ORIGIN_Y,
                            Some(&mut hits),
                            &mut count,
                        )
                        .is_ok()
                    {
                        for metric in &hits[..count as usize] {
                            g.fill(
                                rect(metric.left, metric.top, metric.width, metric.height),
                                color(0.20, 0.25, 0.38, 1.0),
                            );
                        }
                    }
                }
                g.brush.SetColor(&white);
                g.context.DrawTextLayout(
                    Vector2 {
                        X: ORIGIN_X,
                        Y: ORIGIN_Y,
                    },
                    &layout,
                    &g.brush,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
                let (x, y, h) = self.caret_position(&layout);
                g.fill(rect(x, y, 1.5, h), white);
            }
        }
        g.label("Selecione texto • Ctrl+B/I • Shift + setas • Enter continua a lista • Ctrl+clique abre URL",
            rect(22.0,g.height as f32-34.0,g.width as f32-40.0,26.0),color(0.55,0.55,0.55,1.0));
        let _ = g.finish();
    }
    // Interpreta o clique na barra do protótipo.
    fn format_button(&mut self, x: f32, y: f32) -> bool {
        if !(72.0..=106.0).contains(&y) {
            return false;
        }
        match x {
            x if (22.0..194.0).contains(&x) => {
                let current = self.doc.selected_style().font;
                let index = self
                    .installed
                    .iter()
                    .position(|&f| f == current)
                    .unwrap_or(0);
                let font = self.installed[(index + 1) % self.installed.len()];
                self.doc.format(|s| Style { font, ..s });
            }
            x if (204.0..308.0).contains(&x) => self.bold(),
            x if (318.0..410.0).contains(&x) => self.italic(),
            x if (420.0..512.0).contains(&x) => self.doc.list(),
            x if (522.0..614.0).contains(&x) => self.link(),
            _ => return false,
        }
        true
    }
    // Alterna o negrito na seleção.
    fn bold(&mut self) {
        let value = !self.doc.selected_style().bold;
        self.doc.format(|s| Style { bold: value, ..s });
    }
    // Alterna o itálico da seleção.
    fn italic(&mut self) {
        let value = !self.doc.selected_style().italic;
        self.doc.format(|s| Style { italic: value, ..s });
    }
    // Alterna a associação de link do protótipo.
    fn link(&mut self) {
        let value = !self.doc.selected_style().link;
        self.doc.format(|s| Style { link: value, ..s });
    }
    // Encaminha o link escolhido ao sistema.
    fn open_link(&self, index: usize) {
        if !self.doc.styles.get(index).is_some_and(|style| style.link) {
            return;
        }
        let mut start = index;
        let mut end = index + 1;
        while start > 0 && self.doc.styles[start - 1].link {
            start -= 1;
        }
        while end < self.doc.styles.len() && self.doc.styles[end].link {
            end += 1;
        }
        let url = String::from_utf16_lossy(&self.doc.text[start..end]);
        if url.starts_with("https://") || url.starts_with("http://") {
            let url: Vec<_> = url.encode_utf16().chain([0]).collect();
            unsafe {
                ShellExecuteW(
                    None,
                    w!("open"),
                    PCWSTR(url.as_ptr()),
                    None,
                    None,
                    SW_SHOWNORMAL,
                );
            }
        }
    }
    // Reposiciona o cursor na linha adjacente.
    fn move_vertical(&mut self, down: bool, extend: bool) {
        if let Ok(layout) = self.layout() {
            let (x, y, h) = self.caret_position(&layout);
            let target = self.hit(x, y + if down { h * 1.5 } else { -h * 0.5 });
            self.doc.set_caret(target, extend);
        }
    }
}

thread_local! {static UI:RefCell<Option<Editor>>=const{RefCell::new(None)};}
// Atualiza o protótipo e invalida a janela.
fn redraw(hwnd: HWND, f: impl FnOnce(&mut Editor)) {
    UI.with(|slot| {
        if let Some(editor) = slot.borrow_mut().as_mut() {
            f(editor)
        }
    });
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}
// Extrai as coordenadas do evento de mouse.
fn xy(p: LPARAM) -> (f32, f32) {
    (
        (p.0 as u16 as i16) as f32,
        ((p.0 >> 16) as u16 as i16) as f32,
    )
}
// Lê texto Unicode da área de transferência.
fn clipboard_text(hwnd: HWND) -> Option<Vec<u16>> {
    unsafe {
        OpenClipboard(Some(hwnd)).ok()?;
        let data = (|| {
            let handle = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
            let global = HGLOBAL(handle.0);
            let p = GlobalLock(global);
            if p.is_null() {
                return None;
            }
            let slice = std::slice::from_raw_parts(p.cast::<u16>(), GlobalSize(global) / 2);
            let result = slice
                .iter()
                .take_while(|&&c| c != 0)
                .copied()
                .filter(|&c| c != 13)
                .collect();
            let _ = GlobalUnlock(global);
            Some(result)
        })();
        let _ = CloseClipboard();
        data
    }
}
// Encaminha as mensagens da janela do protótipo.
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => LRESULT(1),
            WM_SIZE => {
                redraw(hwnd, |e| {
                    let _ =
                        e.g.resize(lparam.0 as u32 & 0xffff, (lparam.0 as u32 >> 16) & 0xffff);
                });
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                UI.with(|slot| {
                    if let Some(e) = slot.borrow().as_ref() {
                        e.draw()
                    }
                });
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let (x, y) = xy(lparam);
                let mut capture = false;
                redraw(hwnd, |e| {
                    if !e.format_button(x, y) && y >= ORIGIN_Y {
                        let hit = e.hit(x, y);
                        if GetKeyState(VK_CONTROL.0 as i32) < 0 {
                            e.open_link(hit);
                        } else {
                            e.doc.set_caret(hit, GetKeyState(VK_SHIFT.0 as i32) < 0);
                            e.selecting = true;
                            capture = true;
                        }
                    }
                });
                if capture {
                    SetCapture(hwnd);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let (x, y) = xy(lparam);
                redraw(hwnd, |e| {
                    if e.selecting {
                        e.doc.set_caret(e.hit(x, y), true);
                    }
                });
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let (x, y) = xy(lparam);
                redraw(hwnd, |e| {
                    if e.selecting {
                        e.doc.set_caret(e.hit(x, y), true);
                        e.selecting = false;
                    }
                });
                let _ = ReleaseCapture();
                LRESULT(0)
            }
            WM_CAPTURECHANGED => {
                redraw(hwnd, |e| e.selecting = false);
                LRESULT(0)
            }
            WM_CHAR => {
                let c = wparam.0 as u16;
                redraw(hwnd, |e| match c {
                    8 => e.doc.erase(true),
                    13 => e.doc.newline(),
                    32..=65535 => e.doc.insert(&[c]),
                    _ => {}
                });
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
                let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                let key = wparam.0 as u32;
                redraw(hwnd, |e| match (ctrl, key) {
                    (true, 0x41) => {
                        e.doc.anchor = 0;
                        e.doc.caret = e.doc.text.len();
                    }
                    (true, 0x42) => e.bold(),
                    (true, 0x49) => e.italic(),
                    (true, 0x4C) => e.link(),
                    (true, 0x56) => {
                        if let Some(text) = clipboard_text(hwnd) {
                            e.doc.insert(&text);
                        }
                    }
                    (_, k) if k == VK_LEFT.0 as u32 => {
                        let p = if !shift && !e.doc.range().is_empty() {
                            e.doc.range().start
                        } else {
                            e.doc.prev(e.doc.caret)
                        };
                        e.doc.set_caret(p, shift);
                    }
                    (_, k) if k == VK_RIGHT.0 as u32 => {
                        let p = if !shift && !e.doc.range().is_empty() {
                            e.doc.range().end
                        } else {
                            e.doc.next(e.doc.caret)
                        };
                        e.doc.set_caret(p, shift);
                    }
                    (_, k) if k == VK_HOME.0 as u32 => e
                        .doc
                        .set_caret(if ctrl { 0 } else { e.doc.paragraph_start() }, shift),
                    (_, k) if k == VK_END.0 as u32 => e.doc.set_caret(
                        if ctrl {
                            e.doc.text.len()
                        } else {
                            e.doc.paragraph_end()
                        },
                        shift,
                    ),
                    (_, k) if k == VK_UP.0 as u32 => e.move_vertical(false, shift),
                    (_, k) if k == VK_DOWN.0 as u32 => e.move_vertical(true, shift),
                    (_, k) if k == VK_DELETE.0 as u32 => e.doc.erase(false),
                    _ => {}
                });
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
// Inicializa a aplicação e encerra os recursos nativos.
fn run() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            hInstance: instance.into(),
            lpszClassName: w!("NexoTextPrototype"),
            lpfnWndProc: Some(proc),
            hCursor: LoadCursorW(None, IDC_IBEAM)?,
            ..Default::default()
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            w!("Nexo — protótipo de texto"),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            980,
            700,
            None,
            None,
            Some(instance.into()),
            None,
        )?;
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r)?;
        let g = Graphics::new(hwnd, r.right as u32, r.bottom as u32)?;
        UI.with(|slot| -> Result<()> {
            *slot.borrow_mut() = Some(Editor::new(g)?);
            Ok(())
        })?;
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = InvalidateRect(Some(hwnd), None, false);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        UI.with(|slot| slot.borrow_mut().take());
        CoUninitialize();
    }
    Ok(())
}
// Inicia o executável e encaminha falhas ao usuário.
fn main() -> Result<()> {
    run()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    // Teste de regressão de experimento isolado de texto rico com verificação das condições esperadas.
    fn edit_selection_unicode_and_style_ranges() {
        let mut d = Document::default();
        d.insert_str("café 🧩");
        assert_eq!(d.prev(d.caret), 5);
        d.erase(true);
        assert_eq!(String::from_utf16_lossy(&d.text), "café ");
        d.anchor = 0;
        d.caret = 4;
        d.format(|s| Style { bold: true, ..s });
        assert!(d.styles[..4].iter().all(|s| s.bold));
        assert!(!d.styles[4].bold);
        d.insert_str("ação");
        assert_eq!(String::from_utf16_lossy(&d.text), "ação ");
        assert_eq!(d.styles.len(), d.text.len());
    }
    #[test]
    // Teste de regressão de experimento isolado de texto rico com verificação das condições esperadas.
    fn list_continues_on_enter() {
        let mut d = Document::default();
        d.list();
        d.insert_str("item");
        d.newline();
        assert_eq!(String::from_utf16_lossy(&d.text), "• item\n• ");
    }
}
