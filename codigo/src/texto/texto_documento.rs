//! Documento editável do protótipo DirectWrite. Índices em unidades UTF-16.
use crate::model::Ink;
use serde::{Deserialize, Serialize};
use std::{ops::Range, sync::Arc};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Style {
    pub family: Arc<str>,
    pub size: u16,
    pub ink: Ink,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub link: Option<Arc<str>>,
}
impl Default for Style {
    // Define os valores iniciais compatíveis com o formato.
    fn default() -> Self {
        Self {
            family: "Segoe UI".into(),
            size: 22,
            ink: Ink {
                rgb: 0xf3f3f3,
                alpha: 1.,
            },
            bold: false,
            italic: false,
            underline: false,
            strike: false,
            link: None,
        }
    }
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Run {
    pub len: u32,
    pub style: Style,
}
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct RichText {
    pub text: String,
    pub runs: Vec<Run>,
    pub align: u8,
    // 0 preserva caixas antigas, 1 mede a largura, 2 quebra na largura escolhida.
    #[serde(default)]
    pub auto_size: u8,
    // 0 texto comum, 1 Post-it, 2 legado convertido para 1, 3 folha de caderno.
    #[serde(default)]
    pub note: u8,
    #[serde(default)]
    pub justified: bool,
    pub background: Ink,
}
impl RichText {
    // Inicializa o tipo com os parâmetros de origem.
    pub fn new(text: &str) -> Self {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        Self {
            runs: vec![Run {
                len: text.encode_utf16().count() as u32,
                style: Style::default(),
            }],
            text,
            align: 0,
            auto_size: 0,
            note: 0,
            justified: false,
            background: Ink {
                rgb: 0x232326,
                alpha: 0.,
            },
        }
    }
    // Verifica a integridade dos trechos de texto.
    pub fn valid(&self) -> bool {
        let mut chars = self.text.encode_utf16().peekable();
        if self.note > 3
            || self.auto_size > 2
            || self.align > 2
            || self.runs.is_empty()
            || !(0.0..=1.).contains(&self.background.alpha)
        {
            return false;
        }
        for run in &self.runs {
            let s = &run.style;
            if (run.len == 0 && (self.runs.len() != 1 || !self.text.is_empty()))
                || s.family.is_empty()
                || s.family.contains('\0')
                || !(1..=2048).contains(&s.size)
                || !(0.0..=1.).contains(&s.ink.alpha)
            {
                return false;
            }
            for _ in 0..run.len {
                if chars.next().is_none() {
                    return false;
                }
            }
            if matches!(chars.peek(), Some(0xdc00..=0xdfff)) {
                return false;
            }
        }
        chars.next().is_none()
    }
}
#[derive(Default)]
pub struct Document {
    pub text: Vec<u16>,
    pub styles: Vec<Style>,
    pub caret: usize,
    pub anchor: usize,
    pub typing: Style,
}
impl Document {
    // Normaliza os extremos da seleção.
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }
    // Recua sem dividir um par UTF-16.
    pub fn prev(&self, at: usize) -> usize {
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
    pub fn next(&self, at: usize) -> usize {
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
    pub fn set_caret(&mut self, index: usize, extend: bool) {
        self.caret = index.min(self.text.len());
        if !extend {
            self.anchor = self.caret;
        }
        self.typing = self
            .styles
            .get(self.caret.saturating_sub(1))
            .cloned()
            .unwrap_or_else(|| self.typing.clone());
    }
    // Obtém o estilo que a barra deve apresentar.
    pub fn selected_style(&self) -> Style {
        let range = self.range();
        if range.is_empty() {
            self.typing.clone()
        } else {
            self.styles[range.start].clone()
        }
    }
    // Substitui texto e estilos no mesmo intervalo.
    pub fn replace(&mut self, range: Range<usize>, text: &[u16], style: Style) {
        let start = range.start;
        self.text.splice(range.clone(), text.iter().copied());
        self.styles
            .splice(range, std::iter::repeat_n(style.clone(), text.len()));
        self.caret = start + text.len();
        self.anchor = self.caret;
        self.typing = style;
    }
    // Substitui a seleção pelo texto recebido.
    pub fn insert(&mut self, text: &[u16]) {
        self.replace(self.range(), text, self.typing.clone());
    }
    // Converte a string para UTF-16 antes de inserir.
    pub fn insert_str(&mut self, text: &str) {
        self.insert(&text.encode_utf16().collect::<Vec<_>>());
    }
    // Remove a seleção ou o caractere adjacente.
    pub fn erase(&mut self, back: bool) {
        let mut range = self.range();
        if range.is_empty() {
            if back {
                range = self.prev(self.caret)..self.caret;
            } else {
                range = self.caret..self.next(self.caret);
            }
        }
        self.replace(range, &[], self.typing.clone());
    }
    // Aplica o estilo à seleção ou à digitação futura.
    pub fn format(&mut self, f: impl Fn(Style) -> Style) {
        let range = self.range();
        for style in &mut self.styles[range] {
            *style = f(style.clone());
        }
        self.typing = f(self.typing.clone());
    }
    // Localiza o início do parágrafo corrente.
    pub fn paragraph_start(&self) -> usize {
        self.text[..self.caret]
            .iter()
            .rposition(|&c| c == 10)
            .map_or(0, |p| p + 1)
    }
    // Localiza a próxima quebra ou o fim do texto.
    pub fn paragraph_end(&self) -> usize {
        self.text[self.caret..]
            .iter()
            .position(|&c| c == 10)
            .map_or(self.text.len(), |p| p + self.caret)
    }

    // Expande os trechos para edição em UTF-16.
    pub fn unpack(r: &RichText) -> Self {
        let mut d = Self {
            text: r.text.encode_utf16().collect(),
            styles: r
                .runs
                .iter()
                .flat_map(|r| std::iter::repeat_n(r.style.clone(), r.len as usize))
                .collect(),
            typing: r.runs[0].style.clone(),
            ..Default::default()
        };
        d.set_caret(d.text.len(), false);
        d
    }
    // Compacta estilos adjacentes para persistência.
    pub fn pack(&self, base: &RichText) -> RichText {
        let mut runs: Vec<Run> = vec![];
        for style in &self.styles {
            if let Some(last) = runs.last_mut()
                && &last.style == style
            {
                last.len += 1;
            } else {
                runs.push(Run {
                    len: 1,
                    style: style.clone(),
                });
            }
        }
        if runs.is_empty() {
            runs.push(Run {
                len: 0,
                style: self.typing.clone(),
            });
        }
        RichText {
            text: String::from_utf16_lossy(&self.text),
            runs,
            align: base.align,
            auto_size: base.auto_size,
            note: base.note,
            justified: base.justified,
            background: base.background,
        }
    }
    // Identifica o tipo e o comprimento do marcador.
    fn prefix(&self, start: usize) -> (usize, Option<u32>) {
        let tail = &self.text[start..];
        if tail.starts_with(&[0x2022, 32]) {
            return (2, None);
        }
        let n = tail
            .iter()
            .take(8)
            .take_while(|&&v| (48..=57).contains(&v))
            .count();
        if n > 0 && tail[n..].starts_with(&[46, 32]) {
            return (n + 2, String::from_utf16_lossy(&tail[..n]).parse().ok());
        }
        (0, None)
    }
    // Alterna marcadores ou numeração nos parágrafos.
    pub fn list(&mut self, numbered: bool) {
        let r = self.range();
        let start = self.text[..r.start]
            .iter()
            .rposition(|&c| c == 10)
            .map_or(0, |i| i + 1);
        let mut lines = vec![start];
        for i in start..r.end {
            if self.text[i] == 10 && (i + 1 < r.end || r.is_empty()) {
                lines.push(i + 1)
            }
        }
        if r.is_empty() {
            lines.truncate(1);
        }
        let (n, num) = self.prefix(start);
        let remove = n > 0 && num.is_some() == numbered;
        let mut end = r.end;
        for (i, &at) in lines.iter().enumerate().rev() {
            let count = self.prefix(at).0;
            let label = if remove {
                String::new()
            } else if numbered {
                format!("{}. ", i + 1)
            } else {
                "• ".to_owned()
            };
            let units: Vec<_> = label.encode_utf16().collect();
            let st = self.styles.get(at).unwrap_or(&self.typing).clone();
            self.replace(at..at + count, &units, st);
            end = end.max(at + count) - count + units.len();
        }
        self.set_caret(end, false);
        if !r.is_empty() {
            self.anchor = start;
        }
    }
    // Insere a quebra e continua ou encerra a lista.
    pub fn newline(&mut self) {
        let at = self.paragraph_start();
        let (n, num) = self.prefix(at);
        if n > 0 && self.paragraph_end() == at + n && self.range().is_empty() {
            self.replace(at..at + n, &[], self.typing.clone());
        } else if let Some(i) = num {
            self.insert_str(&format!("\n{}. ", i + 1))
        } else if n > 0 {
            self.insert_str("\n• ")
        } else {
            self.insert_str("\n")
        }
    }
}
// Aceita somente endereços web válidos para abertura.
pub fn web_url(s: &str) -> bool {
    !s.chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\\'))
        && s.split_once("://").is_some_and(|(scheme, path)| {
            matches!(scheme.to_ascii_lowercase().as_str(), "https" | "http")
                && !path.is_empty()
                && !path.starts_with('/')
        })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    // Teste de regressão de trechos, listas e índices utf-16 com verificação das condições esperadas.
    fn unicode_e_listas() {
        let base = RichText::new("ação 🎨\r\ncafé");
        let mut d = Document::unpack(&base);
        assert_eq!(d.prev(7), 5);
        assert_eq!(d.next(5), 7);
        d.anchor = 0;
        d.list(true);
        d.format(|s| Style { italic: true, ..s });
        let r = d.pack(&base);
        assert_eq!(r.text, "1. ação 🎨\n2. café");
        assert!(r.valid());
        assert_eq!(r.runs.len(), 1);
        d.set_caret(d.text.len(), false);
        d.newline();
        assert!(d.pack(&r).text.ends_with("3. "));
        d.newline();
        assert!(d.pack(&r).text.ends_with("café\n"));
        assert!(!web_url("file:///a"));
        assert!(web_url("https://exemplo.com"));
    }
    #[test]
    // Teste de regressão de trechos, listas e índices utf-16 com verificação das condições esperadas.
    fn limites_de_trechos() {
        let mut r = RichText::new("🎨");
        r.runs[0].len = 1;
        r.runs.push(r.runs[0].clone());
        assert!(!r.valid());
    }
    #[test]
    // Teste de regressão de trechos, listas e índices utf-16 com verificação das condições esperadas.
    fn transferencia_e_historico() -> anyhow::Result<()> {
        use crate::{
            camera::Point,
            model::Editor,
            storage::{Assets, Database, State},
            transfer::Fragment,
        };
        let mut e = Editor::default();
        let base = RichText::new("Nexo e ação");
        let mut d = Document::unpack(&base);
        d.anchor = 7;
        d.format(|s| Style {
            family: "Teste · ausente".into(),
            italic: true,
            bold: true,
            link: Some("https://example.org".into()),
            ..s
        });
        let rich = d.pack(&base);
        let id = e.board.add_text(Point::default(), rich.clone());
        e.board.toggle_pin(id);
        let other = e.board.add_text(Point::new(100., 50.), base);
        e.board.toggle_pin(other);
        e.board.connect(id, other);
        let a = Assets::new();
        let f = Fragment::capture(&e.board, &[id, other].into(), &a)?;
        let mut dest = Editor::default();
        let before = dest.board.clone();
        Fragment::decode(&f.encode()?)?
            .prepare(dest.board.next_id, &a, Point::default())?
            .append(&mut dest.board);
        assert!(dest.commit(before));
        assert!(dest.undo());
        assert!(dest.board.images.is_empty());
        assert!(dest.redo());
        dest.board.validate()?;
        let i = &dest.board.images[0];
        assert_ne!(i.id, id);
        assert_eq!(i.text.as_deref(), Some(&rich));
        assert_eq!(dest.board.cords[0].from, i.id);
        let dir = tempfile::tempdir_in("target")?;
        let path = dir.path().join("Texto.nexo");
        let state = State {
            board: dest.board,
            ..Default::default()
        };
        let mut db = Database::open(&path)?;
        db.save(&state, &a)?;
        db.consolidate(&state, true)?;
        drop(db);
        assert_eq!(Database::open(&path)?.load()?.0, state);
        Ok(())
    }
}
