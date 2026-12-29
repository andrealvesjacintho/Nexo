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
    // Somente documentos mistos gravam uma entrada por parágrafo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alinhamentos: Vec<u8>,
    // 0 preserva caixas antigas, 1 mede a largura, 2 quebra na largura escolhida.
    #[serde(default)]
    pub auto_size: u8,
    // 0 texto comum, 1 Post-it, 2 legado convertido para 1, 3 folha de caderno.
    #[serde(default)]
    pub note: u8,
    #[serde(default)]
    pub justified: bool,
    // O fundo do outro estilo permanece no documento, inclusive durante a edição.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_background: Option<Ink>,
    pub background: Ink,
}
// Perfil da lateral destacada do caderno. Os dois renderizadores usam a mesma
// distância entre furos e só percorrem centros visíveis, mesmo em folhas longas.
pub const ABERTURA_PAPEL: f64 = 0.12;
pub fn furos_papel(margem: f64, altura: f64, de: f64, ate: f64) -> impl Iterator<Item = f64> {
    let passo = margem * (16. / 15.);
    let primeiro = (de / passo).floor().max(0.) as usize;
    let fim = (ate.min(altura) / passo).ceil().max(0.) as usize;
    (primeiro..fim).map(move |n| (n as f64 + 0.5) * passo)
        .take_while(move |&y| y + margem * 0.23 < altura)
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
            alinhamentos: vec![],
            auto_size: 0,
            note: 0,
            justified: false,
            other_background: None,
            background: Ink {
                rgb: 0x232326,
                alpha: 0.,
            },
        }
    }
    // Verifica a integridade dos trechos de texto.
    pub fn valid(&self) -> bool {
        let mut chars = self.text.encode_utf16().peekable();
        if self.other_background.is_some_and(|c| c.rgb > 0xffffff || !(0.0..=1.).contains(&c.alpha))
            || self.note > 3
            || self.auto_size > 2
            || self.align > 2
            || (!self.alinhamentos.is_empty() && (self.alinhamentos.len() != self.text.split('\n').count()
                || self.alinhamentos.iter().any(|a| *a > 3)))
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
    pub alinhamentos: Vec<u8>,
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
    // Caminha por palavras em UTF-16, sem partir pares substitutos e acentos.
    pub fn palavra(&self, direita: bool) -> usize {
        let classe = |at| {
            let c = char::decode_utf16(self.text[at..self.next(at)].iter().copied())
                .next().and_then(Result::ok).unwrap_or(char::REPLACEMENT_CHARACTER);
            if c.is_whitespace() { 0 } else if c.is_alphanumeric() || c=='_' || ('\u{300}'..='\u{36f}').contains(&c) { 1 } else { 2 }
        };
        let mut p = self.caret;
        if direita {
            if p < self.text.len() {
                let k = classe(p);
                while p < self.text.len() && classe(p) == k { p = self.next(p); }
                while p < self.text.len() && classe(p) == 0 { p = self.next(p); }
            }
        } else {
            while p > 0 && classe(self.prev(p)) == 0 { p = self.prev(p); }
            if p > 0 {
                let k = classe(self.prev(p));
                while p > 0 && classe(self.prev(p)) == k { p = self.prev(p); }
            }
        }
        p
    }
    pub fn linha(&self, at: usize) -> usize {
        self.text[..at].iter().filter(|&&c| c == 10).count()
    }
    pub fn alinhamento(&self) -> u8 {
        self.alinhamentos.get(self.linha(self.range().start)).copied().unwrap_or(0)
    }
    pub fn alinhar(&mut self) {
        let r = self.range();
        let a = self.linha(r.start);
        let b = self.linha(r.start.max(r.end.saturating_sub(1)));
        let novo = (self.alinhamento() + 1) % 4;
        self.alinhamentos.resize(self.linha(self.text.len())+1, 0);
        self.alinhamentos[a..=b].fill(novo);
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
        let inseridas = text.iter().filter(|&&c| c == 10).count();
        let removidas = self.text[range.clone()].iter().filter(|&&c| c == 10).count();
        if inseridas != 0 || removidas != 0 {
            if self.alinhamentos.is_empty() { self.alinhamentos.resize(self.linha(self.text.len())+1, 0); }
            let linha = self.linha(start);
            let atual = self.alinhamentos[linha];
            self.alinhamentos.splice(linha+1..linha+1+removidas, std::iter::repeat_n(atual,inseridas));
        }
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
    // Mantém a posição do cursor mesmo ao aplicar o estilo ao documento inteiro.
    pub fn formatar_texto(&mut self, f: impl Fn(Style) -> Style) {
        let (inicio,fim)=(self.anchor,self.caret);
        if inicio==fim { self.anchor=0; self.caret=self.text.len(); }
        self.format(f);
        (self.anchor,self.caret)=(inicio,fim);
    }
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
            alinhamentos: if r.alinhamentos.is_empty() {
                vec![if r.justified {3} else {r.align}; r.text.split('\n').count()]
            } else { r.alinhamentos.clone() },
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
        let a = self.alinhamentos.first().copied().unwrap_or(if base.justified {3} else {base.align});
        RichText {
            text: String::from_utf16_lossy(&self.text),
            runs,
            align: if a==3 {0} else {a},
            alinhamentos: if self.alinhamentos.iter().all(|v| *v==a) {vec![]} else {self.alinhamentos.clone()},
            auto_size: base.auto_size,
            note: base.note,
            justified: a==3,
            other_background: base.other_background,
            background: base.background,
        }
    }
    // Identifica o tipo e o comprimento do marcador.
    fn prefix(&self, start: usize) -> (usize, Option<u32>) {
        let tail = &self.text[start..];
        if tail.starts_with(&[0x2022, 32]) || self.caixa(start) {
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
    pub fn caixa(&self, at: usize) -> bool {
        matches!(self.text.get(at..at+2), Some([0x2610 | 0x2611, 32])) && (at==0 || self.text[at-1]==10)
    }
    pub fn marcar(&mut self, at: usize) {
        if self.caixa(at) { self.text[at] ^= 1; }
    }
    // Marcadores Unicode também funcionam ao copiar como texto simples.
    pub fn list(&mut self, numbered: bool) { self.lista(numbered, false); }
    pub fn lista(&mut self, numbered: bool, caixas: bool) {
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
        let remove = n > 0 && num.is_some() == numbered && self.caixa(start) == caixas;
        let mut end = r.end;
        for (i, &at) in lines.iter().enumerate().rev() {
            let count = self.prefix(at).0;
            let label = if remove {
                String::new()
            } else if caixas { "☐ ".to_owned()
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
        } else if self.caixa(at) {
            self.insert_str("\n☐ ")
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
