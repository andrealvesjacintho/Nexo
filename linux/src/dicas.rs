//! A ajuda e as dicas usam o mesmo catálogo offline. Só o GIF visível mantém um temporizador.
use super::*;
use catalogo::{EXEMPLOS, FERRAMENTAS, GRUPOS, PASSO_DEMO_MS};
use gtk::gdk_pixbuf::PixbufAnimation;
use std::time::{Instant, SystemTime};

fn animar(destino: &gtk::Picture, indice: usize) -> Result<()> {
    let bytes = EXEMPLOS[indice]
        .dados()
        .context("A demonstração está indisponível.")?;
    let dados = glib::Bytes::from_owned(bytes);
    let fluxo = gio::MemoryInputStream::from_bytes(&dados);
    let animacao = PixbufAnimation::from_stream(&fluxo, None::<&gio::Cancellable>)?;
    let inicio = SystemTime::now();
    let iter = animacao.iter(Some(inicio));
    let marca = Instant::now();
    // O iterador só existe enquanto a página está visível.
    destino.set_paintable(Some(&gdk::Texture::for_pixbuf(&iter.pixbuf())));
    let fraco = destino.downgrade();
    glib::timeout_add_local(Duration::from_millis(PASSO_DEMO_MS), move || {
        let Some(w) = fraco.upgrade() else {
            return glib::ControlFlow::Break;
        };
        if !w.is_mapped() && marca.elapsed() > Duration::from_millis(350) {
            return glib::ControlFlow::Break;
        }
        if iter.advance(inicio + marca.elapsed().mul_f64(40. / PASSO_DEMO_MS as f64)) {
            w.set_paintable(Some(&gdk::Texture::for_pixbuf(&iter.pixbuf())));
        }
        glib::ControlFlow::Continue
    });
    Ok(())
}
fn exemplo(i: usize, escala_dica: Option<f64>) -> gtk::Box {
    let item = &EXEMPLOS[i];
    let curto = escala_dica.is_some();
    let px = |n: f64| (escala_dica.unwrap_or(1.) * n).round() as i32;
    let boxe = coluna(if curto { 0 } else { 10 });
    let titulo = linha(5);
    let t = legenda(item.titulo);
    if curto {
        // Mesmas margens, linha de título e área de texto da dica desenhada em Direct2D.
        boxe.add_css_class("cartao-dica");
        t.add_css_class("nome-ferramenta");
        titulo.set_margin_top(px(6.));
        titulo.set_margin_start(px(8.));
        titulo.set_margin_end(px(8.));
        titulo.set_height_request(px(28.));
    } else {
        t.add_css_class("titulo");
    }
    titulo.append(&t);
    titulo.append(&esticar());
    if !item.tecla.is_empty() {
        let k = legenda(item.tecla);
        k.add_css_class("tecla-dica");
        k.set_wrap(false);
        k.set_xalign(0.5);
        k.set_valign(gtk::Align::Center);
        k.set_height_request(px(22.));
        titulo.append(&k)
    }
    let figura = gtk::Picture::builder()
        .can_shrink(true)
        .content_fit(gtk::ContentFit::Contain)
        .width_request(if curto { px(288.) } else { 400 })
        .height_request(if curto { px(156.) } else { 236 })
        .build();
    let dica = legenda(item.dica);
    if curto {
        dica.add_css_class("explicacao-dica");
        dica.set_margin_start(px(8.));
        dica.set_margin_end(px(8.));
        dica.set_margin_bottom(px(4.));
        dica.set_height_request(px(50.));
        // A largura é dada pela área da demonstração, não pela frase mais extensa.
        dica.set_max_width_chars(24);
    } else {
        dica.set_max_width_chars(56);
    }
    if animar(&figura, i).is_ok() {
        boxe.append(&figura)
    } else {
        boxe.set_vexpand(true);
        boxe.set_valign(gtk::Align::Center);
    }
    boxe.append(&titulo);
    boxe.append(&dica);
    boxe
}
pub fn rotulo_ferramenta(i: usize) -> (&'static str, &'static str) {
    EXEMPLOS[..FERRAMENTAS].get(i).map(|e| (e.titulo, e.tecla)).unwrap_or(("Configurações", ""))
}
impl Ui {
    pub fn ajuda(self: &Rc<Self>) {
        let (w, b) = dialogo(&self.win, "Ajuda do Nexo", 800);
        w.set_default_height(548);
        let topo = linha(10);
        let tit = legenda("Guia de ferramentas");
        tit.add_css_class("titulo");
        topo.append(&self.desenho(34, 23, false));
        topo.append(&tit);
        topo.append(&esticar());
        let grupos = gtk::DropDown::from_strings(&GRUPOS.iter().map(|t| t.0).collect::<Vec<_>>());
        topo.append(&grupos);
        b.append(&topo);
        separar(&b);
        let corpo = linha(16);
        corpo.set_vexpand(true);
        let lista = gtk::ListBox::new();
        let direita = coluna(10);
        let rolagem = rolar(&lista);
        // A rolagem horizontal é desativada. A caixa precisa reservar a largura dos ícones e nomes.
        rolagem.set_width_request(204);
        rolagem.set_hexpand(false);
        corpo.append(&rolagem);
        separar(&corpo);
        corpo.append(&rolar(&direita));
        b.append(&corpo);
        let atual = Rc::new(Cell::new(0usize));
        let parte = atual.clone();
        lista.connect_row_selected(move |_, item| {
            if let Some(row) = item {
                limpar(&direita);
                let painel = exemplo(GRUPOS[parte.get()].1 + row.index() as usize, None);
                espaco(&painel, 8);
                direita.append(&painel);
            }
        });
        let fraco = Rc::downgrade(self);
        let preencher = move |grupo: usize| {
            let Some(ui) = fraco.upgrade() else { return };
            while let Some(w) = lista.first_child() {
                lista.remove(&w);
            }
            atual.set(grupo);
            let (_, a, n) = GRUPOS[grupo];
            for x in &EXEMPLOS[a..a + n] {
                let entrada = linha(8);
                espaco(&entrada, 5);
                entrada.append(&ui.desenho(x.icone, 19, false));
                let t = legenda(x.titulo);
                t.set_max_width_chars(22);
                entrada.append(&t);
                lista.append(&entrada)
            }
            lista.select_row(lista.row_at_index(0).as_ref());
            rolagem.vadjustment().set_value(0.);
        };
        preencher(0);
        grupos.connect_selected_notify(move |x| preencher(x.selected() as usize));
        let rodape = linha(8);
        let versao = legenda(concat!("Nexo ", env!("CARGO_PKG_VERSION"), "  ·  Linux"));
        versao.set_wrap(false);
        versao.add_css_class("legenda");
        rodape.append(&versao);
        rodape.append(&esticar());
        rodape.append(&fechar(&w, "Fechar"));
        b.append(&rodape);
        w.present()
    }
    pub fn dica(self: &Rc<Self>, b: &gtk::Button, i: usize) {
        let cfg = self.pref.borrow();
        if !cfg.dicas {
            return;
        }
        let escala = cfg.zoom_ui;
        // O botão de configurações fica depois da última ferramenta e só recebe dica curta.
        if !cfg.animadas || i >= FERRAMENTAS {
            let dica = linha(8);
            let (titulo, tecla) = rotulo_ferramenta(i);
            dica.append(&legenda(titulo));
            if !tecla.is_empty() {
                let k = legenda(tecla);
                k.add_css_class("tecla-dica");
                k.set_xalign(0.5);
                dica.append(&k);
            }
            b.set_has_tooltip(true);
            b.connect_query_tooltip(move |_, _, _, _, t| {
                t.set_custom(Some(&dica));
                true
            });
            return;
        }
        let eventos = gtk::EventControllerMotion::new();
        let versao = Rc::new(Cell::new(0usize));
        let cancelar = versao.clone();
        let fraco = Rc::downgrade(self);
        let bt = b.downgrade();
        let pop: Rc<RefCell<Option<gtk::Popover>>> = Default::default();
        let ativo = pop.clone();
        eventos.connect_enter(move |_, _, _| {
            let Some(u) = fraco.upgrade() else { return };
            let curto = u
                .ultimo
                .get()
                .is_some_and(|t| t.elapsed().as_millis() < 600);
            let turno = versao.get() + 1;
            versao.set(turno);
            let b = bt.clone();
            let vez = versao.clone();
            let pop = ativo.clone();
            glib::timeout_add_local_once(
                Duration::from_millis(if curto { 20 } else { 500 }),
                move || {
                    if turno != vez.get() || pop.borrow().is_some() {
                        return;
                    }
                    if let Some(b) = b.upgrade().filter(|w| w.is_mapped()) {
                        let p = gtk::Popover::builder()
                            .position(gtk::PositionType::Right)
                            .has_arrow(false)
                            .autohide(false)
                            .can_target(false)
                            .focusable(false)
                            .build();
                        p.add_css_class("dica-nexo");
                        p.set_parent(&b);
                        p.set_offset((18. * escala).round() as i32, 0);
                        let exemplo = exemplo(i, Some(escala));
                        p.set_child(Some(&exemplo));
                        pop.replace(Some(p.clone()));
                        p.popup();
                    }
                },
            );
        });
        let fraco = Rc::downgrade(self);
        let ocultar = Rc::new(move || {
            cancelar.set(cancelar.get() + 1);
            if let Some(p) = pop.take() {
                p.popdown();
                p.unparent();
                if let Some(u) = fraco.upgrade() {
                    u.ultimo.set(Some(Instant::now()))
                }
            }
        });
        let sair = ocultar.clone();
        eventos.connect_leave(move |_| sair());
        let sair = ocultar.clone();
        b.connect_clicked(move |_| sair());
        b.connect_unrealize(move |_| ocultar());
        b.add_controller(eventos);
    }
}
