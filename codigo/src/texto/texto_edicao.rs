// Cursor, seleção e edição de texto.
use super::*;
use crate::rich::{Document, RichText, Style, web_url};
use typeset::{caret, limit, locate};
// Guardar somente o texto e a seleção por passo. O quadro recebe uma ação ao sair.
type Passo = (Arc<RichText>, usize, usize);
pub(super) struct Writing {
    pub(super) before: Board,
    past: Vec<Passo>,
    future: Vec<Passo>,
    pub id: Id,
    pub doc: Document,
    pub scroll: f32,
    pub selecting: bool,
    high: Option<u16>,
    pub font_search: Option<String>,
    pub offset: usize,
}
impl App {
    // Indica se a prévia usa substituição de fonte.
    pub fn fonts_missing(&self) -> bool {
        self.missing.is_some()
    }
    // Cria uma caixa com os trechos copiados.
    pub fn insert_rich(&mut self, p: Point, r: RichText) {
        self.cancel_gesture();
        self.tool = Tool::Select;
        self.tween = None;
        self.cord_menu = false;
        self.menu = false;
        let v = self.view();
        let p = if hit(p, 0., 0., v.x, v.y) { p } else { v / 2. };
        let before = self.board().clone();
        let id = self.editor.board.add_text(self.world(p), r);
        self.select_only(id);
        self.commit(before, Assets::new());
        self.check_fonts();
    }
    // Sai da edição de texto.
    pub fn finish_edit(&mut self) {
        if let Some(e) = self.writing.take() {
            let empty = self
                .board()
                .image(e.id)
                .and_then(|i| i.text.as_ref())
                .is_some_and(|r| r.auto_size != 0 && r.text.is_empty());
            if empty {
                self.editor.board.delete_image(e.id);
                self.selected.remove(&e.id);
                self.selection = None;
                self.persist(Assets::new());
            } else {
                self.editor.commit(e.before);
            }
        }
    }
    // Restaura um trecho da sessão e mantém o salvamento automático por alteração.
    fn history_text(&mut self, redo: bool) {
        let Some(e) = &mut self.writing else { return };
        let (src, dst) = if redo {
            (&mut e.future, &mut e.past)
        } else {
            (&mut e.past, &mut e.future)
        };
        let Some((r, caret, anchor)) = src.pop() else {
            return;
        };
        let i = self.editor.board.image_mut(e.id).unwrap();
        dst.push((
            i.text.replace(r.clone()).unwrap(),
            e.doc.caret,
            e.doc.anchor,
        ));
        notes::proporcao(&mut i.size, r.note);
        e.doc = Document::unpack(&r);
        e.doc.set_caret(caret, false);
        e.doc.anchor = anchor;
        let id = e.id;
        self.fit_text(id);
        self.save_view();
        self.check_fonts();
        self.reveal();
    }
    // Registra uma edição sem tocar no histórico global.
    fn checkpoint_text(&mut self, old: Passo) {
        let e = self.writing.as_mut().unwrap();
        e.past.push(old);
        e.future.clear();
        let id = e.id;
        self.fit_text(id);
        self.persist(Assets::new());
    }
    // Indica se a edição de texto está ativa.
    pub fn editing(&self) -> bool {
        self.writing.is_some()
    }
    // Indica se o mouse está estendendo a seleção.
    pub fn selecting(&self) -> bool {
        self.writing.as_ref().is_some_and(|e| e.selecting)
    }
    // Insere texto no ponto indicado e opcionalmente inicia a edição.
    pub fn create_text(&mut self, p: Point, s: &str, edit: bool) {
        self.cancel_gesture();
        self.tween = None;
        self.tool = Tool::Select;
        self.menu = false;
        self.cord_menu = false;
        let v = self.view();
        let pos = if hit(p, 0., 0., v.x, v.y) { p } else { v / 2. };

        let before = self.board().clone();
        let mut r = RichText::new(s);
        if edit {
            r.auto_size = 1;
        }
        if web_url(s) {
            r.runs[0].style.link = Some(s.into());
            r.runs[0].style.ink.rgb = 0x78bbff;
        }
        let id = self.editor.board.add_text(self.world(pos), r);
        self.select_only(id);
        self.fit_text(id);
        if edit {
            self.begin_edit(id);
            self.writing.as_mut().unwrap().before = before;
            self.persist(Assets::new());
        } else {
            self.commit(before, Assets::new());
        }
    }
    // Recalcula somente caixas com crescimento ativado, preservando os tamanhos legados.
    pub(super) fn fit_text(&mut self, id: Id) {
        let Some(i) = self.editor.board.image(id) else {
            return;
        };
        let Some(t) = &i.text else { return };
        if t.auto_size == 0 {
            return;
        }
        if let Some(size) = self.typeset.measure(&self.graphics, t, i.size.x) {
            // Durante a digitação, a origem visível fica fixa quando a caixa cresce.
            let editing = self.writing.as_ref().is_some_and(|e| e.id == id);
            let i = self.editor.board.image_mut(id).unwrap();
            if editing && i.angle() != 0. && size != i.size {
                let delta = (size - i.size) / 2.;
                i.position = i.position + (i.frame().turn(delta) - delta);
            }
            i.size = size;
        }
    }
    // Abre o texto identificado e posiciona o cursor.
    pub(super) fn begin_edit(&mut self, id: Id) {
        if self.board().image(id).is_some_and(|i| i.locked) {
            return;
        }
        self.finish_edit();
        let Some(r) = self.board().image(id).and_then(|i| i.text.as_ref()) else {
            return;
        };
        let doc = Document::unpack(r);
        self.select_only(id);
        self.popup = 0;
        self.text_slide = Slide::default();
        self.writing = Some(Writing {
            before: self.board().clone(),
            past: vec![],
            future: vec![],
            id,
            doc,
            scroll: 0.,
            selecting: false,
            high: None,
            font_search: None,
            offset: 0,
        });
    }
    // Obtém elemento e layout da caixa ativa.
    fn edit_layout(
        &self,
    ) -> Option<(
        &Image,
        typeset::Composicao,
    )> {
        let i = self.board().image(self.writing.as_ref()?.id)?;
        Some((i, self.typeset.layout(&self.graphics, i)?))
    }
    // Posiciona a composição do Windows junto ao cursor.
    pub fn ime_point(&self) -> Option<Point> {
        let (i, l) = self.edit_layout()?;
        let e = self.writing.as_ref()?;
        let (x, y, h) = caret(&l, e.doc.caret);
        Some(
            self.screen(i.frame().project(
                i.position
                    + Point::new(
                        (x + typeset::margem_x(i)) as f64,
                        (y + typeset::margem_y(i,&l) + h - e.scroll) as f64+i.size.y-i.altura_texto(),
                    ),
            )) * self.graphics.scale as f64,
        )
    }
    // Ajusta a rolagem para manter o cursor visível.
    fn reveal(&mut self) {
        let Some((i, l)) = self.edit_layout() else {
            return;
        };
        let e = self.writing.as_ref().unwrap();
        let (_, y, h) = caret(&l, e.doc.caret);
        let scroll = e
            .scroll
            .min(y)
            .max(y + h + 2. * typeset::margem_y(i,&l) - i.altura_texto() as f32)
            .clamp(0., limit(&l, i));
        self.writing.as_mut().unwrap().scroll = scroll;
    }
    // Rola o texto ou a lista de fontes conforme o foco.
    pub fn text_scroll(&mut self, delta: i16, p: Point) -> bool {
        if let Some(e) = &self.writing
            && e.font_search.is_some()
        {
            let max = self.filtered().len().saturating_sub(8);
            self.writing.as_mut().unwrap().offset = e
                .offset
                .saturating_add_signed(-(delta as isize) / 40)
                .min(max);
            return true;
        }
        let Some((i, l)) = self.edit_layout() else {
            return false;
        };
        let (a, s) = self.image_bounds(i);
        if !self.vector_hit(i, p, a, s) {
            return false;
        }
        let m = limit(&l, i);
        let e = self.writing.as_mut().unwrap();
        e.scroll = (e.scroll - delta as f32 * 0.45).clamp(0., m);
        true
    }
    // Traduz o ponto do quadro em índice na caixa de texto.
    pub(super) fn point_index(&self, i: &Image, p: Point) -> (usize, Option<usize>) {
        let Some(l) = self.typeset.layout(&self.graphics, i) else {
            return (0, None);
        };
        let a = i.frame().unproject(self.world(p)) - i.position;
        let scroll = self
            .writing
            .as_ref()
            .filter(|e| e.id == i.id)
            .map_or(0., |e| e.scroll);
        locate(
            &l,
            a.x as f32 - typeset::margem_x(i),
            (a.y-i.size.y+i.altura_texto()) as f32 - typeset::margem_y(i,&l) + scroll,
        )
    }
    // Estende a seleção até o ponto indicado.
    pub(super) fn extend_text(&mut self, p: Point) {
        let Some(e) = &self.writing else { return };
        let Some(i) = self.board().image(e.id) else {
            return;
        };
        let (at, _) = self.point_index(i, p);
        self.writing.as_mut().unwrap().doc.set_caret(at, true);
        self.reveal();
    }
    // Trata seleção e links na caixa atingida.
    // A mão e o clique consultam o mesmo trecho UTF-16 validado.
    fn link_trecho(i:&Image,indice:Option<usize>)->Option<&str>{
        let mut k=indice?;
        for r in &i.text.as_ref()?.runs {
            if k<r.len as usize {return r.style.link.as_deref().filter(|url|web_url(url))}
            k-=r.len as usize;
        }
        None
    }
    fn bloqueia_link(&self,p:Point,alt:bool)->bool {
        self.tool != Tool::Select
            || self.menu
            || self.cord_menu
            || self.popup != 0
            || alt
            || !self.focus && inside(p, rect(16., 15., 365., 46.))
            || !self.focus
                && inside(
                    p,
                    rect(16., self.sidebar(), 54., self.step_tool() * 12. + 14.),
                )
            || (!self.editing() && (self.pin_at(p).is_some() || self.cord_at(p).is_some()))
            || self
                .rotation_handle()
                .is_some_and(|(_, _, h)| (p - h).length() <= 9.)
            || self.selection_rect().is_some_and(|b| {
                let p = self.selection_point(p);
                corners(b).iter().any(|q| (*q - p).length() < 8.)
                    || self.board().images.iter().any(|i| {
                        self.selected.contains(&i.id)
                            && i.text.as_ref().is_some_and(|t| t.auto_size != 0)
                    }) && [b.left, b.right].iter().any(|x| {
                        (p - Point::new(*x as f64, (b.top + b.bottom) as f64 / 2.)).length() < 8.
                    })
            })
    }
    fn texto_sob_cursor(&self,p:Point)->Option<&Image> {
        if self.home() || self.modal() || self.busy() || self.dragging() || self.tool!=Tool::Select {return None}
        let Some(i)=self.board().images.iter().rev().find(|i|{
            let (a,s)=self.image_bounds(i);
            self.vector_hit(i,p,a,s)
        }) else {return None};
        if i.locked || i.text.is_none() || (i.group!=0 && self.selected!=[i.id].into())
            || (i.polaroid() && (i.frame().unproject(self.world(p))-i.position).y<i.size.y-i.altura_texto()){return None}
        if self.bloqueia_link(p,false) {return None}
        Some(i)
    }
    pub fn cursor_texto(&self,p:Point)->bool {
        if self.home() || self.modal() || self.busy() || self.dragging() || self.menu || self.popup!=0 || self.cord_menu {return false}
        self.writing.as_ref().is_some_and(|e| self.texto_sob_cursor(p).is_some_and(|i| i.id==e.id))
    }
    pub fn cursor_link(&self,p:Point)->bool {
        let Some(i)=self.texto_sob_cursor(p) else {return false};
        Self::link_trecho(i,self.point_index(i,p).1).is_some()
    }
    pub fn text_click(
        &mut self,
        p: Point,
        double: bool,
        ctrl: bool,
        shift: bool,
        alt: bool,
    ) -> bool {
        if self.modal() || self.busy() || self.home() {
            return false;
        }
        if self.editing() && self.toolbar_click(p) {
            return true;
        }
        if !self.editing() && !double && !ctrl {
            return false;
        }
        // Um clique na conexão durante a edição pertence ao texto sob ela.
        if self.editing() && (self.pin_at(p).is_some() || self.cord_at(p).is_some()) {
            if let Some(i)=self.writing.as_ref().and_then(|e|self.board().image(e.id)) {
                let (a,s)=self.image_bounds(i);
                if !self.vector_hit(i,p,a,s) {self.finish_edit();return true}
            }
        } else if self.bloqueia_link(p,alt)
        {
            self.finish_edit();
            return false;
        }
        let Some(i) = self.board().images.iter().rev().find(|i| {
            let (a, s) = self.image_bounds(i);
            self.vector_hit(i, p, a, s)
        }) else {
            self.finish_edit();
            return false;
        };
        let id = i.id;
        // Ctrl ou duplo clique entra no grupo sem quebrar o vínculo.
        if i.group != 0 && (ctrl || double) && self.selected != [id].into()
            && !(double && !ctrl && !i.locked && i.text.is_some()
                && (!i.polaroid() || (i.frame().unproject(self.world(p))-i.position).y>=i.size.y-i.altura_texto())) {
            self.finish_edit();
            self.select_only(id);
            return true;
        }
        let na_legenda=i.polaroid() && (i.frame().unproject(self.world(p))-i.position).y>=i.size.y-i.altura_texto();
        if double && !ctrl && !i.locked && i.asset > 0 && !na_legenda {
            self.start_crop(id);
            return true;
        }
        if i.text.is_none() || i.locked || (i.polaroid() && !na_legenda) {
            self.finish_edit();
            return false;
        }
        let (at, link_at) = self.point_index(i, p);
        if !ctrl && !double && !shift && let Some(k)=link_at {
            if let Some(e)=self.writing.as_ref().filter(|e|e.id==id) {
                if e.doc.caixa(k) {self.update_doc(|d|d.marcar(k));return true;}
            } else if self.writing.is_none() && self.tool==Tool::Select
                && i.text.as_ref().is_some_and(|r|r.text.encode_utf16().nth(k).is_some_and(|v|matches!(v,0x2610|0x2611))) {
                let r=i.text.as_ref().unwrap();
                let mut doc=Document::unpack(r);
                if doc.caixa(k) {
                    let before=self.board().clone();
                    doc.marcar(k);
                    let novo=doc.pack(r);
                    self.editor.board.image_mut(id).unwrap().text=Some(novo.into());
                    self.commit(before, Assets::new());
                    return true;
                }
            }
        }
        if ctrl && let Some(url)=Self::link_trecho(i,link_at) {
            self.open_url=Some(url.to_string());
            return true;
        }
        if self.writing.as_ref().is_none_or(|e| e.id != id) {
            self.finish_edit();
            if !double {
                return false;
            }
            self.begin_edit(id);
        }
        let e = self.writing.as_mut().unwrap();
        e.doc.set_caret(at, shift);
        e.selecting = true;
        if double {
            e.selecting = false;
            let d = &mut e.doc;
            let space = |u: u16| u == 10 || u == 32 || u == 9;
            while d.anchor > 0 && !space(d.text[d.anchor - 1]) {
                d.anchor = d.prev(d.anchor)
            }
            while d.caret < d.text.len() && !space(d.text[d.caret]) {
                d.caret = d.next(d.caret)
            }
        }
        self.reveal();
        true
    }
    // Aplica uma edição e persiste os trechos alterados.
    pub(super) fn update_doc(&mut self, op: impl FnOnce(&mut Document)) {
        let Some(e) = &mut self.writing else { return };
        let pos = (e.doc.caret, e.doc.anchor);
        op(&mut e.doc);
        let Some(i) = self.editor.board.image(e.id) else {
            return;
        };
        let Some(r) = &i.text else { return };
        let rich = e.doc.pack(r);
        let id = e.id;
        if **r != rich {
            let old = (r.clone(), pos.0, pos.1);
            self.editor.board.image_mut(id).unwrap().text = Some(rich.into());
            self.checkpoint_text(old);
            if self.missing.is_some() {
                self.check_fonts();
            }
        }
        self.reveal()
    }
    // Altera atributos comuns à caixa em uma ação.
    pub(super) fn update_box(&mut self, op: impl FnOnce(&mut RichText)) {
        let Some(e) = &self.writing else { return };
        if let Some(r) = self
            .editor
            .board
            .image_mut(e.id)
            .and_then(|i| i.text.as_mut())
        {
            let old = (r.clone(), e.doc.caret, e.doc.anchor);
            op(Arc::make_mut(r));
            if old.0 != *r {
                let kind = r.note;
                if kind != old.0.note {
                    notes::proporcao(&mut self.editor.board.image_mut(e.id).unwrap().size, kind);
                }
                self.checkpoint_text(old);
            }
            self.reveal();
        }
    }
    // Atualiza um atributo dos trechos selecionados.
    pub(super) fn mark(&mut self, f: impl Fn(Style) -> Style) {
        self.update_doc(|d| d.formatar_texto(f))
    }
    // Associa o endereço validado ao trecho selecionado.
    pub(super) fn apply_link(&mut self, s: &str) -> Result<()> {
        let s = s.trim();
        if !s.is_empty() && !web_url(s) {
            anyhow::bail!("Use uma URL http:// ou https://. Apague o campo para remover o link.")
        }
        let link = (!s.is_empty()).then(|| Arc::<str>::from(s));
        self.update_doc(|d| {
            if d.range().is_empty() && link.is_some() {
                let start = d.caret;
                d.insert_str(s);
                d.anchor = start;
            }
            d.format(|st| Style {
                link: link.clone(),
                ..st
            });
        });
        Ok(())
    }
    // Extrai o trecho selecionado preservando estilos.
    pub fn selected_text(&self) -> Option<RichText> {
        let e = self.writing.as_ref()?;
        if e.font_search.is_some() {
            return None;
        }
        let d = &e.doc;
        let range = d.range();
        if range.is_empty() {
            return None;
        }
        let part = Document {
            text: d.text[range.clone()].to_vec(),
            alinhamentos: d.alinhamentos[d.linha(range.start)..=d.linha(range.end)].to_vec(),
            styles: d.styles[range].to_vec(),
            ..Default::default()
        };
        Some(part.pack(&RichText::new("")))
    }
    // Insere o trecho no cursor com estilo opcional.
    pub fn paste_inline(&mut self, text: RichText, styled: bool) {
        if let Some(e) = &mut self.writing
            && let Some(q) = &mut e.font_search
        {
            q.push_str(text.text.trim());
            e.offset = 0;
            return;
        }
        self.update_doc(|d| {
            if styled {
                let p = Document::unpack(&text);
                let start = d.range().start;
                let linha=d.linha(start);
                let inicio_linha=start==0 || d.text[start-1]==10;
                d.insert(&p.text);
                for (n,&a) in p.alinhamentos.iter().enumerate() {
                    if n!=0 || inicio_linha { d.alinhamentos[linha+n]=a; }
                }
                d.styles[start..d.caret].clone_from_slice(&p.styles);
                d.set_caret(d.caret, false);
            } else {
                d.insert_str(&text.text)
            }
        });
        if styled {
            self.check_fonts();
        }
    }
    // Remove o trecho após a cópia bem-sucedida.
    pub fn cut_inline(&mut self) {
        self.update_doc(|d| {
            if !d.range().is_empty() {
                d.erase(true)
            }
        })
    }
    // Combina unidades UTF-16 para editar sem quebrar caracteres.
    pub(super) fn type_unit(&mut self, c: u16) {
        if self
            .writing
            .as_ref()
            .is_some_and(|w| w.font_search.is_some())
        {
            self.search_char(c);
            return;
        }
        let Some(e) = &mut self.writing else { return };
        if (0xd800..=0xdbff).contains(&c) {
            e.high = Some(c);
            return;
        }
        let high = e.high.take();
        match c {
            8 => self.update_doc(|d| d.erase(true)),
            13 => self.update_doc(Document::newline),
            27 => self.finish_edit(),
            0xdc00..=0xdfff => {
                if let Some(hi) = high {
                    self.update_doc(|d| d.insert(&[hi, c]))
                }
            }
            9 | 32..=65535 if c != 127 => self.update_doc(|d| d.insert(&[c])),
            _ => {}
        }
    }
    // Encaminha atalhos e navegação ao editor de texto.
    pub fn edit_key(&mut self, key: u32, ctrl: bool, shift: bool) {
        let Some(e) = &self.writing else { return };
        if e.font_search.is_some() {
            self.search_key(key);
            return;
        }
        if ctrl {
            match key {
                8 => {
                    self.update_doc(|d| {
                        if d.range().is_empty() { d.anchor=d.palavra(false); }
                        if !d.range().is_empty() { d.erase(true); }
                    });
                    return;
                }
                37 | 39 => {
                    let d=&mut self.writing.as_mut().unwrap().doc;
                    d.set_caret(d.palavra(key==39),shift);
                    self.reveal();
                    return;
                }
                65 => {
                    let d = &mut self.writing.as_mut().unwrap().doc;
                    d.set_caret(0, false);
                    d.set_caret(d.text.len(), true);
                    self.reveal();
                    return;
                }
                66 | 73 | 85 | 75 => {
                    self.format_action(match key {
                        66 => 4,
                        73 => 5,
                        85 => 6,
                        _ => 11,
                    });
                    return;
                }
                90 | 89 => {
                    self.history_text(key == 89 || shift);
                    return;
                }
                83 => {
                    if let Err(e) = self.flush() {
                        self.error(e)
                    }
                    return;
                }
                _ => {}
            }
        }
        let d = &e.doc;
        let r = d.range();
        let pos = match key {
            46 => {
                self.update_doc(|d| d.erase(false));
                return;
            }
            35 => {
                if ctrl {
                    d.text.len()
                } else {
                    d.paragraph_end()
                }
            }
            36 => {
                if ctrl {
                    0
                } else {
                    d.paragraph_start()
                }
            }
            37 => {
                if !shift && !r.is_empty() {
                    r.start
                } else {
                    d.prev(d.caret)
                }
            }
            39 => {
                if !shift && !r.is_empty() {
                    r.end
                } else {
                    d.next(d.caret)
                }
            }
            38 | 40 => {
                let Some((_, l)) = self.edit_layout() else {
                    return;
                };
                let (x, y, h) = caret(&l, d.caret);
                locate(&l, x, if key == 38 { y - 1. } else { y + h + 1. }).0
            }
            _ => return,
        };
        self.writing.as_mut().unwrap().doc.set_caret(pos, shift);
        self.reveal();
    }
}
