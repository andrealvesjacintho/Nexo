// Índices UTF-16 compatíveis com WM_CHAR e com o DirectWrite.
use super::*;
type Entry = (Vec<u16>, usize, usize);
#[derive(Default)]
pub(super) struct NameEdit {
    caret: usize,
    anchor: usize,
    drag: bool,
    pending: Option<u16>,
    undo: Vec<Entry>,
    redo: Vec<Entry>,
}
impl NameEdit {
    pub(super) fn new(n: usize) -> Self {
        Self {
            caret: n,
            ..Default::default()
        }
    }
    fn range(&self) -> std::ops::Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }
}
fn step(t: &[u16], i: usize, right: bool) -> usize {
    let mut j = if right {
        (i + 1).min(t.len())
    } else {
        i.saturating_sub(1)
    };
    if j > 0 && t.get(j).is_some_and(|x| (0xdc00..=0xdfff).contains(x)) {
        if right { j += 1 } else { j -= 1 }
    }
    j
}
fn word(t: &[u16], mut i: usize, right: bool) -> usize {
    let space = |k: usize| t.get(k).is_some_and(|&u| u == 32);
    if right {
        while i < t.len() && !space(i) {
            i += 1
        }
        while space(i) {
            i += 1
        }
    } else {
        while i > 0 && space(i - 1) {
            i -= 1
        }
        while i > 0 && !space(i - 1) {
            i -= 1
        }
    }
    i
}
impl App {
    pub fn naming(&self) -> bool {
        matches!(self.library.dialog, Some(Dialog::New | Dialog::Rename(_) | Dialog::Size | Dialog::Link))
    }
    pub fn name_dragging(&self) -> bool {
        self.naming() && self.library.name_edit.drag
    }
    pub fn name_release(&mut self) {
        self.library.name_edit.drag = false
    }
    pub fn name_selection(&self) -> Vec<u16> {
        self.library.input[self.library.name_edit.range()].to_vec()
    }
    pub(super) fn name_char(&mut self, c: u16) {
        // WM_CHAR entrega pares substitutos em duas mensagens. Nunca grave só metade.
        let high = self.library.name_edit.pending.take();
        match c {
            0xd800..=0xdbff => self.library.name_edit.pending = Some(c),
            0xdc00..=0xdfff => {
                if let Some(h) = high {
                    self.name_insert(&[h, c])
                }
            }
            _ => self.name_insert(&[c]),
        }
    }
    pub fn name_insert(&mut self, s: &[u16]) {
        // O tamanho usa a mesma seleção e o mesmo cursor dos nomes.
        if matches!(self.library.dialog,Some(Dialog::Size)) && s.iter().any(|c| !(48..=57).contains(c)) {return}
        let l = &mut self.library;
        let n = &mut l.name_edit;
        let range = n.range();
        let limite:usize=if matches!(l.dialog,Some(Dialog::Link)){8192}else{112};
        let mut len = s
            .len()
            .min(limite.saturating_sub(l.input.len() - range.len()));
        if len < s.len() && len > 0 && (0xd800..=0xdbff).contains(&s[len - 1]) {
            len -= 1
        }
        if len == 0 && (!s.is_empty() || range.is_empty()) {
            return;
        }
        if n.undo.len() == 128 {
            n.undo.remove(0);
        }
        n.undo.push((l.input.clone(), n.anchor, n.caret));
        n.redo.clear();
        n.caret = range.start + len;
        n.anchor = n.caret;
        l.input.splice(range, s[..len].iter().copied());
    }
    pub fn name_key(&mut self, key: u32, ctrl: bool, shift: bool) {
        let l = &mut self.library;
        let t = &mut l.input;
        let n = &mut l.name_edit;
        if ctrl && key == 65 {
            n.anchor = 0;
            n.caret = t.len();
            return;
        }
        if ctrl && matches!(key, 89 | 90) {
            let (src, dst) = if key == 89 || shift {
                (&mut n.redo, &mut n.undo)
            } else {
                (&mut n.undo, &mut n.redo)
            };
            if let Some((text, a, b)) = src.pop() {
                dst.push((std::mem::replace(t, text), n.anchor, n.caret));
                n.anchor = a;
                n.caret = b;
            }
            return;
        }
        let right = matches!(key, 39 | 46);
        let next = if ctrl {
            word(t, n.caret, right)
        } else {
            step(t, n.caret, right)
        };
        if matches!(key, 8 | 46) {
            let old = n.anchor;
            if n.range().is_empty() {
                n.anchor = next
            }
            if n.range().is_empty() {
                return;
            }
            self.name_insert(&[]);
            if let Some(last) = self.library.name_edit.undo.last_mut() {
                last.1 = old
            }
            return;
        }
        n.caret = match key {
            36 => 0,
            35 => t.len(),
            37 | 39 if !shift && !n.range().is_empty() => {
                if right {
                    n.range().end
                } else {
                    n.range().start
                }
            }
            37 | 39 => next,
            _ => return,
        };
        if !shift {
            n.anchor = n.caret
        }
    }
    // A seleção e o clique usam a mesma origem do número centralizado.
    fn name_origin(&self) -> f32 {
        let b = self.dialog_field();
        let l = &self.library;
        let width = b.right - b.left - 22.;
        if matches!(l.dialog, Some(Dialog::Size)) {
            let texto = self.theme.name_width(&l.input);
            if texto <= width { return (b.left + b.right - texto) * 0.5; }
        }
        b.left + 10. - (self.theme.name_width(&l.input[..l.name_edit.caret]) - width + 2.).max(0.)
    }
    fn name_index(&self, p: Point) -> usize {
        let x = p.x as f32 - self.name_origin();
        let t = &self.library.input;
        let (mut lo, mut hi) = (0, t.len());
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.theme.name_width(&t[..mid]) < x {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        if lo == 0 {
            return 0;
        }
        if t.get(lo).is_some_and(|u| (0xdc00..=0xdfff).contains(u)) {
            lo += 1
        }
        let prev = step(t, lo, false);
        if x * 2. < self.theme.name_width(&t[..prev]) + self.theme.name_width(&t[..lo]) {
            prev
        } else {
            lo
        }
    }
    pub(super) fn name_press(&mut self, p: Point, double: bool) {
        let mut i = self.name_index(p);
        let l = &mut self.library;
        let n = &mut l.name_edit;
        n.drag = !double;
        if double {
            if i == l.input.len() || l.input.get(i) == Some(&32) {
                i = i.saturating_sub(1)
            }
            n.anchor = word(&l.input, i + usize::from(i < l.input.len()), false);
            n.caret = i;
            while n.caret < l.input.len() && l.input[n.caret] != 32 {
                n.caret += 1
            }
        } else {
            n.anchor = i;
            n.caret = i
        }
    }
    pub fn name_motion(&mut self, p: Point) {
        self.cursor=p;
        self.library.name_edit.caret = self.name_index(p)
    }
    pub(super) fn draw_name(&self) {
        let l = &self.library;
        let n = &l.name_edit;
        let b = self.dialog_field();
        let x = b.left + 10.;
        let y = b.top;
        let origin = self.name_origin();
        let at = |i| (origin + self.theme.name_width(&l.input[..i])).clamp(x, b.right - 12.);
        let (a, z) = (at(n.range().start), at(n.range().end));
        let g = &self.graphics;
        if z > a {
            g.fill(rect(a, y + 8., z - a, 26.), rgb(if g.claro.get(){0xbdbdbd}else{0x484848}))
        }
        unsafe {
            g.context.PushAxisAlignedClip(
                &rect(x, y, b.right - x - 10., 42.),
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        self.theme.text(
            g,
            &String::from_utf16_lossy(&l.input),
            rect(origin, y, 8192., 42.),
            1,
            0xffffff,
        );
        g.fill(rect(at(n.caret), y + 10., 1.4, 22.), rgb(g.ui(0xffffff)));
        unsafe {
            g.context.PopAxisAlignedClip();
        }
    }
}
