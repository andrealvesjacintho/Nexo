//! Edição nativa com IME. O GTK conta caracteres e o formato de quadro usa unidades UTF-16.
use super::*;
use gtk::{Justification, TextBuffer, TextTag, TextView, pango};
use rich::Style;

fn texto(b: &TextBuffer) -> String {
    b.text(&b.start_iter(), &b.end_iter(), true).to_string()
}
fn unidades(s: &str, k: i32) -> usize {
    s.chars().take(k.max(0) as usize).map(char::len_utf16).sum()
}
fn caracteres(s: &[u16], k: usize) -> i32 {
    char::decode_utf16(s[..k.min(s.len())].iter().copied()).count() as i32
}
#[derive(Clone, PartialEq)]
struct Passo {
    doc: RichText,
    ancora: usize,
    cursor: usize,
}
struct Escrita {
    view: TextView,
    modelo: RefCell<RichText>,
    doc: RefCell<Document>,
    atualizando: Cell<bool>,
    tags: RefCell<Vec<TextTag>>,
    antes: RefCell<Vec<Passo>>,
    depois: RefCell<Vec<Passo>>,
    ui: std::rc::Weak<Ui>,
    id: Id,
    css: gtk::CssProvider,
}
impl Escrita {
    fn instantaneo(&self) -> Passo {
        let d = self.doc.borrow();
        Passo {
            doc: d.pack(&self.modelo.borrow()),
            ancora: d.anchor,
            cursor: d.caret,
        }
    }
    fn sincronizar(&self) {
        if self.atualizando.get() {
            return;
        }
        let b = self.view.buffer();
        let s = texto(&b);
        let i = unidades(&s, b.cursor_position());
        let j = unidades(&s, b.iter_at_mark(&b.selection_bound()).offset());
        let mut d = self.doc.borrow_mut();
        if i != d.caret || j != d.anchor {
            d.set_caret(i, false);
            d.anchor = j.min(d.text.len());
        }
    }
    fn historico(&self, refazer: bool) {
        let (de, para) = if refazer {
            (&self.depois, &self.antes)
        } else {
            (&self.antes, &self.depois)
        };
        if let Some(p) = de.borrow_mut().pop() {
            para.borrow_mut().push(self.instantaneo());
            let mut d = Document::unpack(&p.doc);
            d.set_caret(p.cursor, false);
            d.anchor = p.ancora;
            self.modelo.replace(p.doc);
            self.doc.replace(d);
            self.renderizar(true);
        }
    }
    fn registrar(&self) {
        let p = self.instantaneo();
        let mut lista = self.antes.borrow_mut();
        if lista.last() != Some(&p) {
            if lista.len() >= 100 {
                lista.remove(0);
            }
            lista.push(p);
            self.depois.borrow_mut().clear()
        }
    }
    fn alterar(&self, f: impl FnOnce(&mut Document)) {
        self.sincronizar();
        self.registrar();
        f(&mut self.doc.borrow_mut());
        self.renderizar(true);
        self.view.grab_focus();
    }
    fn estilo(&self, f: impl Fn(Style) -> Style) {
        self.alterar(|d| d.formatar_texto(f))
    }
    fn alternar(&self, k: char) {
        self.sincronizar();
        let r = self.doc.borrow().selected_style();
        self.estilo(|mut s| {
            match k {
                'b' => s.bold = !r.bold,
                'i' => s.italic = !r.italic,
                'u' => s.underline = !r.underline,
                _ => s.strike = !r.strike,
            }
            s
        })
    }
    fn link(self: &Rc<Self>, pai: &gtk::Window) {
        self.sincronizar();
        let antigo = self.doc.borrow().selected_style().link;
        let t = self.clone();
        perguntar(
            pai,
            "Link do trecho",
            antigo.as_deref().unwrap_or("https://"),
            "Aplicar",
            move |s| {
                ensure!(
                    s.is_empty() || rich::web_url(&s),
                    "Informe uma URL HTTP ou HTTPS."
                );
                t.alterar(|d| {
                    if d.range().is_empty() && !s.is_empty() {
                        let a = d.caret;
                        d.insert_str(&s);
                        d.anchor = a;
                    }
                    d.format(|mut r| {
                        r.link = (!s.is_empty()).then(|| s.clone().into());
                        r
                    });
                });
                Ok(())
            },
        )
    }
    fn tag(&self, t: TextTag, a: i32, b: i32) {
        if a >= b {
            return;
        }
        let buffer = self.view.buffer();
        buffer.tag_table().add(&t);
        buffer.apply_tag(&t, &buffer.iter_at_offset(a), &buffer.iter_at_offset(b));
        self.tags.borrow_mut().push(t)
    }
    fn renderizar(&self, substituir: bool) {
        self.atualizando.set(true);
        let p = self.instantaneo();
        let b = self.view.buffer();
        if substituir && texto(&b) != p.doc.text {
            b.set_text(&p.doc.text)
        }
        b.remove_all_tags(&b.start_iter(), &b.end_iter());
        for t in self.tags.take() {
            b.tag_table().remove(&t);
        }
        let d = self.doc.borrow();
        let mut k = 0;
        let mut offset = 0;
        for trecho in &p.doc.runs {
            let estilo = &trecho.style;
            let fim = k + trecho.len as usize;
            let prox = offset + char::decode_utf16(d.text[k..fim].iter().copied()).count() as i32;
            let familia = match &*estilo.family {
                "Segoe Print" => "cursive",
                "Segoe UI" => "sans-serif",
                x => x,
            };
            let tag = TextTag::builder()
                .family(familia)
                .size_points((estilo.size as f64 * 0.75).clamp(6., 120.))
                .weight(if estilo.bold { 700 } else { 400 })
                .style(if estilo.italic {
                    pango::Style::Italic
                } else {
                    pango::Style::Normal
                })
                .underline(if estilo.underline || estilo.link.is_some() {
                    pango::Underline::Single
                } else {
                    pango::Underline::None
                })
                .strikethrough(estilo.strike)
                .foreground_rgba(&rgba(estilo.ink))
                .build();
            self.tag(tag, offset, prox);
            k = fim;
            offset = prox;
        }
        let mut a = 0;
        for (j, linha) in p.doc.text.split_inclusive('\n').enumerate() {
            let fim = a + linha.chars().count() as i32;
            let just = match d.alinhamentos.get(j).copied().unwrap_or(p.doc.align) {
                1 => Justification::Center,
                2 => Justification::Right,
                3 => Justification::Fill,
                _ => Justification::Left,
            };
            self.tag(TextTag::builder().justification(just).build(), a, fim);
            a = fim;
        }
        if substituir {
            b.select_range(
                &b.iter_at_offset(caracteres(&d.text, p.cursor)),
                &b.iter_at_offset(caracteres(&d.text, p.ancora)),
            );
            self.view.scroll_mark_onscreen(&b.get_insert());
        }
        drop(d);
        let cor = if p.doc.background.alpha > 0.1 {
            p.doc.background.rgb
        } else if p.doc.runs[0].style.ink.rgb > 0x777777 {
            0x060606
        } else {
            0xffffff
        };
        self.css.load_from_data(&format!(".nexo textview#editor {{ background-color: #{cor:06x}; color: #{:06x}; border-radius: 8px; }}",p.doc.runs[0].style.ink.rgb));
        self.atualizando.set(false);
        if let Some(u) = self.ui.upgrade() {
            let mut aberta = u.sessao.borrow_mut();
            if let Some(s) = aberta.as_mut()
                && let Some(i) = s.m().image_mut(self.id)
            {
                let mudou = i.text.as_deref() != Some(&p.doc);
                if mudou && p.doc.valid() {
                    i.text = Some(Arc::new(p.doc));
                    u.resultado(s.salvar());
                    u.area.queue_draw();
                }
            }
        }
    }
    fn editar(self: &Rc<Self>, janela: &gtk::Window) {
        let b = self.view.buffer();
        b.set_enable_undo(false);
        let fraco = Rc::downgrade(self);
        b.connect_insert_text(move |buffer, pos, trecho| {
            if let Some(e) = fraco.upgrade().filter(|v| !v.atualizando.get()) {
                e.registrar();
                let i = unidades(&texto(buffer), pos.offset());
                let mut d = e.doc.borrow_mut();
                if d.caret != i || d.anchor != i {
                    d.set_caret(i, false);
                }
                d.insert_str(trecho);
            }
        });
        let fraco = Rc::downgrade(self);
        b.connect_delete_range(move |buffer, de, ate| {
            if let Some(e) = fraco.upgrade().filter(|v| !v.atualizando.get()) {
                e.registrar();
                let s = texto(buffer);
                let a = unidades(&s, de.offset());
                let z = unidades(&s, ate.offset());
                let mut d = e.doc.borrow_mut();
                d.set_caret(a, false);
                d.anchor = z.min(d.text.len());
                d.erase(false);
            }
        });
        let fraco = Rc::downgrade(self);
        b.connect_changed(move |_| {
            if let Some(e) = fraco.upgrade().filter(|v| !v.atualizando.get()) {
                e.renderizar(false)
            }
        });
        let fraco = Rc::downgrade(self);
        b.connect_mark_set(move |_, _, _| {
            if let Some(e) = fraco.upgrade() {
                e.sincronizar()
            }
        });
        let tecla = gtk::EventControllerKey::new();
        tecla.set_propagation_phase(gtk::PropagationPhase::Capture);
        let w = janela.downgrade();
        let fraco = Rc::downgrade(self);
        tecla.connect_key_pressed(move |_, k, _, m| {
            use gdk::{Key as K, ModifierType as M};
            use glib::Propagation::{Proceed, Stop};
            let Some(e) = fraco.upgrade() else {
                return Proceed;
            };
            if m.contains(M::CONTROL_MASK) {
                let letra = k
                    .to_unicode()
                    .map(|c| c.to_ascii_lowercase())
                    .unwrap_or_default();
                let shift = m.contains(M::SHIFT_MASK);
                match letra {
                    'z' | 'y' => e.historico(shift || letra == 'y'),
                    'k' => {
                        if let Some(w) = w.upgrade() {
                            e.link(&w)
                        }
                    }
                    'b' | 'i' | 'u' => e.alternar(letra),
                    _ if k == K::BackSpace => e.alterar(|d| {
                        if d.range().is_empty() {
                            d.anchor = d.palavra(false)
                        }
                        d.erase(true)
                    }),
                    _ if shift && (k == K::Left || k == K::Right) => {
                        e.sincronizar();
                        {
                            let mut d = e.doc.borrow_mut();
                            let prox = d.palavra(k == K::Right);
                            d.set_caret(prox, true);
                        }
                        e.renderizar(true)
                    }
                    _ if k == K::Return => {
                        if let Some(w) = w.upgrade() {
                            w.close()
                        }
                    }
                    _ => return Proceed,
                }
                return Stop;
            }
            if k == K::Return && !m.contains(M::SHIFT_MASK) {
                e.alterar(Document::newline);
                return Stop;
            }
            Proceed
        });
        self.view.add_controller(tecla);
    }
    fn barra(self: &Rc<Self>, w: &gtk::Window, b: &gtk::Box) {
        let primeira = linha(5);
        let segunda = linha(5);
        let padrao = self.doc.borrow().selected_style();
        let fonte = gtk::FontButton::builder()
            .use_size(false)
            .use_font(false)
            .show_preview_entry(true)
            .build();
        fonte.set_font(&format!("{} {}", padrao.family, padrao.size));
        fonte.set_hexpand(true);
        let e = self.clone();
        fonte.connect_font_set(move |botao| {
            if let Some(f) = botao.font_desc().and_then(|d| d.family()) {
                e.estilo(|mut s| {
                    s.family = f.as_str().into();
                    s
                });
            }
        });
        primeira.append(&fonte);
        let e = self.clone();
        let tam = numero(padrao.size as f64, 1., 2048., 1., move |n| {
            e.estilo(|mut s| {
                s.size = n as u16;
                s
            })
        });
        primeira.append(&tam);
        separar(&primeira);
        for (k, label) in [('b', "N"), ('i', "I"), ('u', "S"), ('t', "T")] {
            let e = self.clone();
            let x = botao(label, move || e.alternar(k));
            x.set_tooltip_text(Some(match k {
                'b' => "Negrito",
                'i' => "Itálico",
                'u' => "Sublinhado",
                _ => "Tachado",
            }));
            primeira.append(&x)
        }
        let e = self.clone();
        primeira.append(&amostra(padrao.ink, "Cor do texto", move |cor| {
            e.estilo(|mut s| {
                s.ink = cor;
                s
            })
        }));
        let e = self.clone();
        let cor = self.modelo.borrow().background;
        primeira.append(&amostra(cor, "Fundo do texto", move |cor| {
            e.registrar();
            e.modelo.borrow_mut().background = cor;
            e.renderizar(false);
        }));
        let e = self.clone();
        segunda.append(&botao("Alinhar", move || e.alterar(Document::alinhar)));
        for (k, txt) in ["• Lista", "1. Lista", "☑ Checklist"].iter().enumerate() {
            let e = self.clone();
            segunda.append(&botao(txt, move || {
                e.alterar(|d| {
                    if k == 2 {
                        d.lista(false, true)
                    } else {
                        d.list(k == 1)
                    }
                })
            }));
        }
        let e = self.clone();
        let d = w.downgrade();
        segunda.append(&botao("Link", move || {
            if let Some(d) = d.upgrade() {
                e.link(&d)
            }
        }));
        segunda.append(&esticar());
        for i in 0..2 {
            let e = self.clone();
            segunda.append(&botao(if i == 0 { "↶" } else { "↷" }, move || {
                e.historico(i == 1)
            }))
        }
        b.append(&primeira);
        b.append(&segunda);
    }
}
impl Ui {
    pub fn escrever(self: &Rc<Self>, id: Id) {
        let (original, base) = {
            let estado = self.sessao.borrow();
            let Some(s) = estado.as_ref() else { return };
            let Some(t) = s
                .b()
                .image(id)
                .filter(|i| !i.locked)
                .and_then(|i| i.text.as_ref())
            else {
                return;
            };
            (s.b().clone(), (**t).clone())
        };
        let (w, b) = dialogo(&self.win, "Editar texto", 720);
        w.set_default_height(430);
        let view = TextView::builder()
            .wrap_mode(gtk::WrapMode::WordChar)
            .left_margin(18)
            .right_margin(18)
            .top_margin(18)
            .bottom_margin(18)
            .accepts_tab(false)
            .build();
        view.set_widget_name("editor");
        let css = gtk::CssProvider::new();
        view.style_context()
            .add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
        let mut d = Document::unpack(&base);
        d.set_caret(d.text.len(), false);
        let e = Rc::new(Escrita {
            view,
            modelo: RefCell::new(base),
            doc: RefCell::new(d),
            tags: Default::default(),
            antes: Default::default(),
            depois: Default::default(),
            atualizando: Cell::new(false),
            ui: Rc::downgrade(self),
            id,
            css,
        });
        e.barra(&w, &b);
        b.append(&rolar(&e.view));
        let rodape = linha(8);
        let dica = legenda("Esc conclui a edição");
        dica.add_css_class("legenda");
        rodape.append(&dica);
        rodape.append(&esticar());
        let concluir = fechar(&w, "Concluir");
        concluir.add_css_class("principal");
        rodape.append(&concluir);
        b.append(&rodape);
        e.renderizar(true);
        e.editar(&w);
        let fraco = Rc::downgrade(self);
        w.connect_close_request(move |_| {
            if let Some(u) = fraco.upgrade() {
                u.fazer(|s| s.terminar(original.clone()));
                u.area.grab_focus();
            }
            glib::Propagation::Proceed
        });
        w.present();
        e.view.grab_focus();
    }
}
