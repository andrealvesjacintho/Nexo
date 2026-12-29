//! Janela de primeiro nível, temas, diálogos e controles comuns às duas telas.
use super::*;
use gtk::{
    Align,
    Orientation::{Horizontal, Vertical},
    gdk_pixbuf::Pixbuf,
};
use std::time::Instant;
pub const ART: [&[u8]; 60] = [
    include_bytes!("../../recursos/icones/selecionar.png"),
    include_bytes!("../../recursos/icones/mover.png"),
    include_bytes!("../../recursos/icones/nexo.png"),
    include_bytes!("../../recursos/icones/corda.png"),
    include_bytes!("../../recursos/icones/voltar.png"),
    include_bytes!("../../recursos/icones/crtlz.png"),
    include_bytes!("../../recursos/icones/crtly.png"),
    include_bytes!("../../recursos/icones/mais.png"),
    include_bytes!("../../recursos/icones/menos.png"),
    include_bytes!("../../recursos/icones/centralizar.png"),
    include_bytes!("../../recursos/icones/menu_pontos.png"),
    include_bytes!("../../recursos/icones/nuvem.png"),
    include_bytes!("../../recursos/icones/nota.png"),
    include_bytes!("../../recursos/icones/texto.png"),
    include_bytes!("../../recursos/icones/linha.png"),
    include_bytes!("../../recursos/icones/seta.png"),
    include_bytes!("../../recursos/icones/x.png"),
    include_bytes!("../../recursos/icones/confirmar.png"),
    include_bytes!("../../recursos/logo/nexo.png"),
    include_bytes!("../../recursos/icones/adicionar.png"),
    include_bytes!("../../recursos/icones/nova_nova_caneta.png"),
    include_bytes!("../../recursos/icones/exportar.png"),
    include_bytes!("../../recursos/icones/importar.png"),
    include_bytes!("../../recursos/icones/nova_borracha.png"),
    include_bytes!("../../recursos/icones/selecao_off.png"),
    include_bytes!("../../recursos/icones/selecao_on_3.png"),
    include_bytes!("../../recursos/icones/marca_texto.png"),
    include_bytes!("../../recursos/icones/transferir.png"),
    include_bytes!("../../recursos/icones/isqueiro.png"),
    include_bytes!("../../recursos/icones/caneta.png"),
    include_bytes!("../../recursos/icones/preencher.png"),
    include_bytes!("../../recursos/icones/seta_baixo.png"),
    include_bytes!("../../recursos/icones/cortar.png"),
    include_bytes!("../../recursos/releases/bug.png"),
    include_bytes!("../../recursos/icones/ajuda.png"),
    include_bytes!("../../recursos/icones/ajuda_alt.png"),
    include_bytes!("../../recursos/icones/info.png"),
    include_bytes!("../../recursos/icones/reconectar.png"),
    include_bytes!("../../recursos/icones/anfitriao.png"),
    include_bytes!("../../recursos/icones/board_compartilhado.png"),
    include_bytes!("../../recursos/icones/conexao_1.png"),
    include_bytes!("../../recursos/icones/conexao_2.png"),
    include_bytes!("../../recursos/icones/convidar.png"),
    include_bytes!("../../recursos/icones/convite.png"),
    include_bytes!("../../recursos/icones/editor.png"),
    include_bytes!("../../recursos/icones/encerrar_sessao.png"),
    include_bytes!("../../recursos/icones/espectador.png"),
    include_bytes!("../../recursos/icones/expulsar.png"),
    include_bytes!("../../recursos/icones/juntar-se.png"),
    include_bytes!("../../recursos/icones/link.png"),
    include_bytes!("../../recursos/icones/mouse1.png"),
    include_bytes!("../../recursos/icones/mouse2.png"),
    include_bytes!("../../recursos/icones/mouse3.png"),
    include_bytes!("../../recursos/icones/mouse4.png"),
    include_bytes!("../../recursos/icones/mouse5.png"),
    include_bytes!("../../recursos/icones/proibido.png"),
    include_bytes!("../../recursos/icones/relogio.png"),
    include_bytes!("../../recursos/icones/sair.png"),
    include_bytes!("../../recursos/icones/tranca_off.png"),
    include_bytes!("../../recursos/icones/tranca.png"),
];

pub const BARRA: [usize; 12] = [0, 1, 2, 3, 13, 12, 14, 15, 20, 26, 23, 10];
pub fn linha(n: i32) -> gtk::Box {
    gtk::Box::new(Horizontal, n)
}
pub fn coluna(n: i32) -> gtk::Box {
    gtk::Box::new(Vertical, n)
}
pub fn esticar() -> gtk::Box {
    let b = linha(0);
    b.set_hexpand(true);
    b
}
pub fn espaco(w: &impl IsA<gtk::Widget>, v: i32) {
    w.set_margin_top(v);
    w.set_margin_bottom(v);
    w.set_margin_start(v);
    w.set_margin_end(v)
}
pub fn limpar(b: &gtk::Box) {
    while let Some(w) = b.first_child() {
        b.remove(&w)
    }
}
pub fn botao(texto: &str, f: impl Fn() + 'static) -> gtk::Button {
    let x = gtk::Button::with_label(texto);
    x.connect_clicked(move |_| f());
    x
}
pub fn separar(b: &gtk::Box) {
    let l = gtk::Separator::new(if b.orientation() == Vertical {
        Horizontal
    } else {
        Vertical
    });
    espaco(&l, 5);
    b.append(&l);
}
pub fn legenda(s: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(s));
    l.set_wrap(true);
    l.set_xalign(0.);
    l
}
pub fn rolar(w: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    let b = gtk::ScrolledWindow::builder()
        .child(w)
        .vexpand(true)
        .hexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    b
}
pub fn rgba(t: Ink) -> gdk::RGBA {
    gdk::RGBA::new(
        ((t.rgb >> 16) & 255) as f32 / 255.,
        ((t.rgb >> 8) & 255) as f32 / 255.,
        (t.rgb & 255) as f32 / 255.,
        t.alpha,
    )
}
pub fn tinta_rgba(t: gdk::RGBA) -> Ink {
    let k = |v: f32| (v * 255.).round() as u32;
    Ink {
        rgb: k(t.red()) * 65536 + k(t.green()) * 256 + k(t.blue()),
        alpha: t.alpha(),
    }
}
pub fn amostra(t: Ink, dica: &str, f: impl Fn(Ink) + 'static) -> gtk::ColorButton {
    let b = gtk::ColorButton::with_rgba(&rgba(t));
    b.set_use_alpha(true);
    b.set_title(dica);
    b.set_tooltip_text(Some(dica));
    b.connect_color_set(move |x| f(tinta_rgba(x.rgba())));
    b
}
pub fn numero(
    v: f64,
    min: f64,
    max: f64,
    passo: f64,
    f: impl Fn(f64) + 'static,
) -> gtk::SpinButton {
    let n = gtk::SpinButton::with_range(min, max, passo);
    n.set_value(v);
    n.set_numeric(true);
    n.set_update_policy(gtk::SpinButtonUpdatePolicy::IfValid);
    n.connect_value_changed(move |x| f(x.value()));
    n
}
pub fn dialogo(pai: &impl IsA<gtk::Window>, titulo: &str, largura: i32) -> (gtk::Window, gtk::Box) {
    let w = gtk::Window::builder()
        .transient_for(pai)
        .modal(true)
        .destroy_with_parent(true)
        .title(titulo)
        .default_width(largura)
        .build();
    let b = coluna(12);
    espaco(&b, 20);
    w.set_child(Some(&b));
    w.add_css_class("nexo");
    let teclado = gtk::EventControllerKey::new();
    let fraco = w.downgrade();
    teclado.connect_key_pressed(move |_, k, _, _| {
        if k == gdk::Key::Escape
            && let Some(w) = fraco.upgrade()
        {
            w.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    w.add_controller(teclado);
    (w, b)
}
pub fn fechar(w: &gtk::Window, s: &str) -> gtk::Button {
    let fraco = w.downgrade();
    botao(s, move || {
        if let Some(w) = fraco.upgrade() {
            w.close()
        }
    })
}
pub fn confirmar(
    pai: &impl IsA<gtk::Window>,
    titulo: &str,
    aviso: &str,
    acao: &str,
    f: impl Fn() + 'static,
) {
    confirmar_dialogo(pai, titulo, aviso, acao, None, f)
}

// Mantém nome acessível, ação e dica quando a confirmação usa apenas símbolos.
pub fn confirmar_dialogo(
    pai: &impl IsA<gtk::Window>,
    titulo: &str,
    aviso: &str,
    acao: &str,
    icones: Option<&Ui>,
    f: impl Fn() + 'static,
) {
    let (w, b) = dialogo(pai, titulo, 410);
    if titulo=="Enviar feedback" && let Some(ui)=icones {
        let cabecalho=linha(8);
        cabecalho.append(&ui.desenho(33,20,false));
        cabecalho.append(&legenda(titulo));
        b.append(&cabecalho);
    }
    b.append(&legenda(aviso));
    let r = linha(8);
    r.append(&esticar());
    let cancelar = fechar(&w, "Cancelar");
    r.append(&cancelar);
    let fraco = w.downgrade();
    let x = botao(acao, move || {
        if let Some(w) = fraco.upgrade() {
            w.close();
            f()
        }
    });
    if let Some(ui) = icones {
        for (botao, nome, id) in [(&cancelar, "Cancelar", 16), (&x, acao, 17)] {
            botao.set_child(Some(&ui.desenho(id, 23, id == 17)));
            botao.set_width_request(92);
            botao.update_property(&[gtk::accessible::Property::Label(nome)]);
            if ui.pref.borrow().dicas {
                botao.set_tooltip_text(Some(nome));
            }
        }
    }
    x.add_css_class("principal");
    r.append(&x);
    b.append(&r);
    w.present()
}
pub fn perguntar(
    pai: &impl IsA<gtk::Window>,
    titulo: &str,
    valor: &str,
    acao: &str,
    f: impl Fn(String) -> Result<()> + 'static,
) {
    let (w, b) = dialogo(pai, titulo, 396);
    let input = gtk::Entry::builder()
        .text(valor)
        .activates_default(true)
        .build();
    b.append(&input);
    let erro = legenda("");
    erro.add_css_class("erro");
    erro.set_visible(false);
    b.append(&erro);
    let r = linha(8);
    r.append(&esticar());
    r.append(&fechar(&w, "Cancelar"));
    let fraco = w.downgrade();
    let entrada = input.clone();
    let x = botao(acao, move || {
        if let Some(w) = fraco.upgrade() {
            match f(entrada.text().trim().to_string()) {
                Ok(()) => w.close(),
                Err(e) => {
                    erro.set_visible(true);
                    erro.set_text(&e.to_string())
                }
            }
        }
    });
    x.add_css_class("principal");
    w.set_default_widget(Some(&x));
    r.append(&x);
    b.append(&r);
    w.present();
    input.grab_focus();
    input.select_region(0, -1);
}

// A textura é gerada em memória e compartilhada pelo tema e pelo indicador de abertura.
fn textura(claro: bool) -> String {
    let cor = if claro { 0 } else { 255 };
    let mut estado = 23u32;
    let mut dados = Vec::with_capacity(128 * 128 * 4);
    for _ in 0..128 * 128 {
        estado = estado.wrapping_mul(1664525).wrapping_add(1013904223);
        dados.extend([cor, cor, cor, if estado >> 16 < 7282 { 4u8 } else { 0 }]);
    }
    let p = Pixbuf::from_mut_slice(
        dados,
        gtk::gdk_pixbuf::Colorspace::Rgb,
        true,
        8,
        128,
        128,
        512,
    );
    match p.save_to_bufferv("png", &[]) {
        Ok(bytes) => format!(
            "url(\"data:image/png;base64,{}\")",
            glib::base64_encode(&bytes)
        ),
        Err(_) => "none".into(),
    }
}

pub struct Ui {
    pub win: gtk::ApplicationWindow,
    pub painel: gtk::Box,
    pub area: gtk::DrawingArea,
    pub contexto: gtk::Box,
    pub zoom: gtk::Label,
    pub titulo: gtk::Label,
    pub ferramentas: RefCell<Vec<gtk::Button>>,
    pub historico: [gtk::Button; 2],
    pub sessao: RefCell<Option<Sessao>>,
    pub pref: RefCell<Preferencias>,
    pub espaco: Cell<bool>,
    pub ctrl: Cell<bool>,
    pub arrastando: Cell<u32>,
    pub css: gtk::CssProvider,
    pub icones: RefCell<HashMap<(usize, bool, i32), Pixbuf>>,
    pub carga: gtk::Revealer,
    pub aviso: gtk::Revealer,
    pub mensagem: gtk::Label,
    pub simbolo: gtk::Image,
    pub seq: Cell<usize>,
    pub ultimo: Cell<Option<Instant>>,
    pub animando: Cell<bool>,
    pub miniaturas: Cell<usize>,
    pub fila: RefCell<std::collections::VecDeque<PathBuf>>,
    pub atividade: RefCell<atividade::Atividade>,
}
impl Ui {
    pub fn nova(app: &gtk::Application) -> Rc<Self> {
        let win = gtk::ApplicationWindow::builder()
            .application(app)
            .title("Nexo")
            .default_width(1180)
            .default_height(780)
            .icon_name(ID_APP)
            .build();
        win.add_css_class("nexo");
        let overlay = gtk::Overlay::new();
        let painel = coluna(0);
        overlay.set_child(Some(&painel));
        let carga = gtk::Revealer::builder()
            .halign(Align::Center)
            .valign(Align::Start)
            .can_target(false)
            .transition_type(gtk::RevealerTransitionType::Crossfade)
            .transition_duration(180)
            .build();
        overlay.add_overlay(&carga);
        let aviso = gtk::Revealer::builder()
            .halign(Align::End)
            .valign(Align::End)
            .transition_type(gtk::RevealerTransitionType::Crossfade)
            .transition_duration(195)
            .build();
        let msg = linha(8);
        msg.add_css_class("flutua");
        espaco(&aviso, 24);
        let simbolo = gtk::Image::new();
        msg.append(&simbolo);
        let mensagem = legenda("");
        mensagem.set_max_width_chars(48);
        msg.append(&mensagem);
        aviso.set_child(Some(&msg));
        overlay.add_overlay(&aviso);
        aviso.set_can_target(false);
        win.set_child(Some(&overlay));
        let area = gtk::DrawingArea::builder()
            .focusable(true)
            .vexpand(true)
            .hexpand(true)
            .build();
        let u = Rc::new(Self {
            win,
            painel,
            area,
            contexto: linha(5),
            zoom: gtk::Label::new(None),
            titulo: gtk::Label::new(None),
            ferramentas: Default::default(),
            historico: std::array::from_fn(|_| gtk::Button::new()),
            sessao: Default::default(),
            pref: RefCell::new(Preferencias::ler()),
            espaco: Cell::new(false),
            ctrl: Cell::new(false),
            arrastando: Cell::new(0),
            css: gtk::CssProvider::new(),
            icones: Default::default(),
            carga,
            aviso,
            mensagem,
            simbolo,
            seq: Cell::new(0),
            ultimo: Default::default(),
            animando: Cell::new(false),
            miniaturas: Cell::new(0),
            fila: Default::default(),
            atividade: Default::default(),
        });
        gtk::style_context_add_provider_for_display(
            &WidgetExt::display(&u.win),
            &u.css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        u.tema();
        u.eventos();
        for (indice, b) in u.historico.iter().enumerate() {
            let fraco = Rc::downgrade(&u);
            b.connect_clicked(move |_| {
                if let Some(u) = fraco.upgrade() {
                    u.fazer(|s| s.historico(indice == 1))
                }
            });
        }
        let fraco = Rc::downgrade(&u);
        u.win.connect_close_request(move |_| {
            if let Some(u) = fraco.upgrade() {
                if let Err(e) = u.concluir() {
                    u.erro(e);
                    return glib::Propagation::Stop;
                }
                u.resultado(u.pref.borrow().gravar());
                u.atividade.borrow_mut().parar();
            }
            glib::Propagation::Proceed
        });
        if let Err(e) = std::fs::create_dir_all(biblioteca()) {
            u.erro(e.into());
        }
        u.inicio();
        u.win.fullscreen();
        u.win.present();
        u
    }
    pub fn tema(&self) {
        let cfg = self.pref.borrow();
        if let Some(s) = gtk::Settings::default() {
            s.set_gtk_application_prefer_dark_theme(!cfg.claro)
        }
        let (fundo, bloco, hover, borda, frente, leve) = if cfg.claro {
            (
                "#ededed", "#fafafa", "#dfdfdf", "#cecece", "#161616", "#59595f",
            )
        } else {
            (
                "#000000", "#131313", "#2c2c2c", "#2a2a2a", "#f4f4f4", "#ababaf",
            )
        };
        // Só as subopções bloqueadas no tema claro recebem a paleta atenuada.
        let subopcoes = if cfg.claro {
            ".nexo colorbutton colorswatch {box-shadow:inset 0 0 0 1px #aaa;}
             .nexo .subopcao:disabled switch {background:#e4e4e4;border-color:#e4e4e4;box-shadow:none;}
             .nexo .subopcao:disabled switch slider {background:#fafafa;border-color:#dedede;box-shadow:none;}
             .nexo .subopcao:disabled label, .nexo .subopcao:disabled spinbutton {color:#858585;}"
        } else { "" };
        let fonte = (14. * cfg.zoom_ui).round() as i32;
        // A dica rica repete as cores e a tipografia do painel de ferramentas do Windows.
        let (fundo_dica, contorno, nome, texto, tecla, filete, atalho) = if cfg.claro {
            (
                "#fafafa", "#dadada", "#191919", "#565656", "#dadada", "#cacaca", "#191919",
            )
        } else {
            (
                "#101010", "#262626", "#ffffff", "#dddddd", "#242424", "#363636", "#f2f2f2",
            )
        };
        let escala = |n: f64| (n * cfg.zoom_ui).round() as i32;
        let margem = escala(8.) - 1;
        let relevo = escala(2.).max(1);
        let sombra_tecla = if cfg.claro { "#a8a8a8" } else { "#505055" };
        let margem_tecla = escala(12.) - 1;
        let raio = escala(12.);
        let raio_tecla = escala(6.);
        let corpo = escala(12.);
        let tamanho_tecla = escala(13.);
        // Os alvos de ícone usam o mesmo lado nos dois eixos, inclusive com zoom fracionário.
        let lateral = escala(40.);
        let topo = escala(44.);
        let ruido = if cfg.grain {
            textura(cfg.claro)
        } else {
            "none".into()
        };
        let pontos = self.desenho(10, 28, false);
        pontos.add_css_class("flutua");
        pontos.add_css_class("carregamento");
        pontos.update_property(&[gtk::accessible::Property::Label("Abrindo quadro")]);
        self.carga.set_margin_top(49);
        self.carga.set_child(Some(&pontos));
        self.css.load_from_data(&format!("
        .nexo {{ background: {fundo}; color: {frente}; font-family: 'Inter', 'Cantarell', 'DejaVu Sans', sans-serif; font-size: {fonte}px; }}
        .nexo button, .nexo menubutton > button {{ background: transparent; border: none; color: {frente}; border-radius: 8px; padding: 5px 8px; min-height: 22px; box-shadow: none; text-shadow: none; }}
        .nexo button:hover,.nexo button:active,.nexo button.ativo,.nexo button:checked {{ background: {hover}; }}
        .nexo button:disabled {{ opacity: 0.38; }}
        .nexo button.principal {{ background: {frente}; color: {bloco}; padding: 8px 15px; font-weight: bold; }}
        .nexo button.principal:hover {{ opacity: 0.84; }}
        .nexo .ferramentas button {{ min-height:{lateral}px; min-width:{lateral}px; padding:0; }}
        .nexo .topo button.icone {{ min-height:{topo}px; min-width:{topo}px; padding:0; }}
        .nexo entry,.nexo spinbutton {{ background: {hover}; color: {frente}; border: none; border-radius: 7px; min-height: 26px; }}
        .nexo .flutua,.nexo .cartao {{background-color:{bloco};border: 1px solid {borda};border-radius:13px;padding:7px;}}
        .nexo .topo,.nexo .flutua,.nexo .cartao {{background-image:{ruido};background-repeat:repeat;}}
        .nexo .carregamento {{border-radius: 100px;}}
        {subopcoes}
        popover.dica-nexo, popover.dica-nexo > contents {{background:transparent; padding:0; margin:0; border:none; box-shadow:none;}}
        .cartao-dica {{background-color:{fundo_dica};background-image:{ruido};background-repeat:repeat;border:1px solid {contorno};border-radius:{raio}px;padding:{margem}px;}}
        .cartao-dica label.nome-ferramenta {{color:{nome};font-size:{fonte}px;font-weight:600;}}
        .cartao-dica label.explicacao-dica {{color:{texto};font-size:{corpo}px;font-weight:400;}}
        label.tecla-dica {{box-shadow:0 {relevo}px {sombra_tecla};margin-bottom:{relevo}px;background-color:{tecla};color:{atalho};border:1px solid {filete};border-radius:{raio_tecla}px;padding:0 {margem_tecla}px;font-size:{tamanho_tecla}px;font-weight:400;}}
        .nexo .cartao:hover {{border-color:{leve};}}
        .nexo .topo {{background-color:{bloco};border-bottom:1px solid {borda};padding: 16px 34px;}}
        .nexo separator {{background-color:{borda};}}
        .nexo .legenda {{color:{leve};font-size:0.91em;}}
        .nexo .titulo {{font-size:1.2em;font-weight:700;}}
        .nexo label.erro {{color:#e05252;}}
        .nexo list,.nexo row {{background-color:transparent; color:{frente}; border-radius:8px;}}
        .nexo row:selected,.nexo row:hover {{background:{hover};}}
        .nexo textview, .nexo textview text {{background:transparent;}}
        "));
    }
    pub fn desenho(&self, id: usize, px: i32, alternativo: bool) -> gtk::Image {
        let cfg = self.pref.borrow();
        let esc = (cfg.zoom_ui * px as f64).round() as i32;
        let claro = cfg.claro ^ alternativo;
        let chave = (id, claro, esc);
        let mut cache = self.icones.borrow_mut();
        if !cache.contains_key(&chave)
            && let Some(d) = ART.get(id)
            && let Ok(g) = arte::imagem(d, 2 * esc)
        {
            cache.insert(
                chave,
                arte::tingir(&g, if claro { 0x151515 } else { 0xf4f4f4 }, false),
            );
        }
        let w = gtk::Image::from_pixbuf(cache.get(&chave));
        w.set_pixel_size(esc);
        w
    }
    pub fn icone(&self, id: usize, dica: &str, f: impl Fn() + 'static) -> gtk::Button {
        let x = gtk::Button::builder()
            .css_classes(["icone"])
            .child(&self.desenho(id, 23, false))
            .focus_on_click(false)
            .build();
        if !dica.is_empty() && self.pref.borrow().dicas {
            x.set_tooltip_text(Some(dica));
        }
        x.update_property(&[gtk::accessible::Property::Label(dica)]);
        x.connect_clicked(move |_| f());
        x
    }
    pub fn menu(&self, id: usize, dica: &str) -> (gtk::MenuButton, gtk::Popover, gtk::Box) {
        let b = gtk::MenuButton::new();
        let pop = gtk::Popover::new();
        let items = coluna(4);
        pop.set_child(Some(&items));
        b.set_child(Some(&self.desenho(id, 23, false)));
        b.set_popover(Some(&pop));
        pop.set_has_arrow(false);
        if self.pref.borrow().dicas {
            b.set_tooltip_text(Some(dica))
        }
        (b, pop, items)
    }
    pub fn avisar(&self, id: usize, texto: &str) {
        self.mensagem.set_text(texto);
        self.simbolo
            .set_paintable(self.desenho(id, 23, false).paintable().as_ref());
        self.simbolo.set_pixel_size(24);
        self.aviso.set_reveal_child(true);
        let n = self.seq.get() + 1;
        self.seq.set(n);
        let a = self.aviso.downgrade();
        let m = self.mensagem.downgrade();
        let token = format!("aviso-{n}");
        self.mensagem.set_widget_name(&token);
        glib::timeout_add_local_once(
            Duration::from_millis(if id == 16 { 5200 } else { 2350 }),
            move || {
                if let (Some(a), Some(m)) = (a.upgrade(), m.upgrade())
                    && m.widget_name() == token
                {
                    a.set_reveal_child(false)
                }
            },
        );
    }
    pub fn erro(&self, e: anyhow::Error) {
        self.avisar(16, &format!("{e:#}"));
    }
    pub fn resultado(&self, res: Result<()>) {
        if let Err(e) = res {
            self.erro(e)
        }
    }
    pub fn prefere(&self, f: impl FnOnce(&mut Preferencias)) {
        let r = {
            let mut cfg = self.pref.borrow_mut();
            f(&mut cfg);
            cfg.gravar()
        };
        self.resultado(r);
        self.area.queue_draw();
    }
    pub fn fazer(self: &Rc<Self>, f: impl FnOnce(&mut Sessao) -> Result<()>) {
        let r = {
            let mut s = self.sessao.borrow_mut();
            let Some(s) = s.as_mut() else { return };
            f(s)
        };
        self.resultado(r);
        self.atualiza();
    }
    pub fn atuante(&self) {
        let s = self.sessao.borrow();
        self.atividade
            .borrow_mut()
            .atualizar(&self.pref.borrow(), s.as_ref());
    }
    pub fn animar(self: &Rc<Self>) {
        if self.animando.get() {
            return;
        }
        let ativa = self.pref.borrow().fisica;
        if !self
            .sessao
            .borrow_mut()
            .as_mut()
            .is_some_and(|s| s.fisica(ativa))
        {
            return;
        }
        self.animando.set(true);
        let fraco = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(16), move || {
            if let Some(u) = fraco.upgrade() {
                let ativa = u.pref.borrow().fisica;
                if u.sessao
                    .borrow_mut()
                    .as_mut()
                    .is_some_and(|s| s.fisica(ativa))
                {
                    u.area.queue_draw();
                    return glib::ControlFlow::Continue;
                }
                u.animando.set(false);
                u.area.queue_draw();
            }
            glib::ControlFlow::Break
        });
    }
    // Guarda apenas o quadro anterior durante a troca. Sem captura, troca normalmente.
    pub fn revelar_tema(self: &Rc<Self>) {
        let (w,h)=(self.painel.width(),self.painel.height());
        let foto=gtk::Snapshot::new();
        if w>0 && h>0 && i64::from(w)*i64::from(h)<=9_000_000 {
            gtk::WidgetPaintable::new(Some(&self.painel)).snapshot(&foto,w as f64,h as f64);
        }
        self.atualizar_tema();
        let Some(no)=foto.to_node() else{return};
        let Some(overlay)=self.win.child().and_then(|c| c.downcast::<gtk::Overlay>().ok()) else{return};
        let Ok(img)=gtk::cairo::ImageSurface::create(gtk::cairo::Format::ARgb32,w,h) else{return};
        let Ok(ctx)=gtk::cairo::Context::new(&img) else{return};
        no.draw(&ctx);
        drop(ctx);
        let camada=gtk::DrawingArea::new();
        camada.set_can_target(false);
        let inicio=Instant::now();
        camada.set_draw_func(move |_,c,w,h|{
            let t=(inicio.elapsed().as_secs_f64()/0.22).min(1.);
            let (w,h)=(w as f64,h as f64);
            c.rectangle(0.,0.,w,h);
            c.new_sub_path();
            c.arc(w/2.,h/2.,w.hypot(h)*0.51*t*t*(3.-2.*t),0.,std::f64::consts::TAU);
            c.set_fill_rule(gtk::cairo::FillRule::EvenOdd);
            c.clip();
            if c.set_source_surface(&img,0.,0.).is_ok(){let _=c.paint();}
        });
        overlay.add_overlay(&camada);
        let pai=overlay.downgrade();
        camada.add_tick_callback(move |widget,_|{
            if inicio.elapsed().as_millis()>=220 {
                if let Some(pai)=pai.upgrade(){pai.remove_overlay(widget);}
                glib::ControlFlow::Break
            } else {widget.queue_draw();glib::ControlFlow::Continue}
        });
    }
    pub fn atualizar_tema(self: &Rc<Self>) {
        self.tema();
        self.ultimo.set(None);
        if self.sessao.borrow().is_some() {
            self.editor()
        } else {
            self.inicio()
        }
    }
    pub fn site(&self, url: &str) {
        if !rich::web_url(url) {
            self.avisar(16, "Use apenas um link HTTP ou HTTPS.");
            return;
        }
        if let Err(e) = gio::AppInfo::launch_default_for_uri(url, None::<&gio::AppLaunchContext>) {
            self.erro(e.into());
        }
    }
    pub fn concluir(&self) -> Result<()> {
        let mut s = self.sessao.borrow_mut();
        if let Some(t) = s.as_mut() {
            t.consolidar(true)?;
        }
        *s = None;
        Ok(())
    }
}
