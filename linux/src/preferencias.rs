//! Categorias de configuração com subopções vinculadas e preferências por instalação.
use super::*;
fn item(b: &gtk::Box, s: &str) -> gtk::Box {
    let r = linha(7);
    let t = legenda(s);
    t.set_hexpand(true);
    r.append(&t);
    b.append(&r);
    r
}
fn interruptor(r: &gtk::Box, v: bool, f: impl Fn(bool) + 'static) -> gtk::Switch {
    let x = gtk::Switch::builder()
        .valign(gtk::Align::Center)
        .active(v)
        .build();
    x.connect_active_notify(move |s| f(s.is_active()));
    r.append(&x);
    x
}
fn vincular(chave: &gtk::Switch, alvo: &gtk::Box) {
    // O tema usa a sensibilidade do grupo sem apagar a preferência.
    alvo.add_css_class("subopcao");
    chave
        .bind_property("active", alvo, "sensitive")
        .sync_create()
        .build();
}
impl Ui {
    fn categoria(self: &Rc<Self>, b: &gtk::Box, k: usize, nome: &str) -> gtk::Box {
        let barra = linha(10);
        let t = legenda(nome);
        t.add_css_class("titulo");
        barra.append(&t);
        barra.append(&esticar());
        let seta = gtk::Image::new();
        barra.append(&seta);
        let campo = coluna(13);
        espaco(&campo, 9);
        let painel = gtk::Revealer::builder()
            .transition_type(gtk::RevealerTransitionType::SlideDown)
            .transition_duration(180)
            .child(&campo)
            .build();
        let aberto = self.pref.borrow().secoes[k];
        painel.set_reveal_child(aberto);
        let indicar = move |on: bool| {
            seta.set_icon_name(Some(if on {
                "pan-up-symbolic"
            } else {
                "pan-down-symbolic"
            }))
        };
        indicar(aberto);
        let parte = painel.clone();
        let rotulo = botao(
            "",
            agir!(self, |u| {
                let aberto = !parte.reveals_child();
                parte.set_reveal_child(aberto);
                indicar(aberto);
                u.prefere(|p| p.secoes[k] = aberto)
            }),
        );
        rotulo.set_child(Some(&barra));
        b.append(&rotulo);
        b.append(&painel);
        separar(b);
        campo
    }
    pub fn configurar(self: &Rc<Self>) {
        let (w, b) = dialogo(&self.win, "Configurações", 488);
        w.set_default_height((self.win.height() - 72).clamp(350, 640));
        let lista = coluna(6);
        b.append(&rolar(&lista));
        let cfg = self.pref.borrow();
        let caminho = self.sessao.borrow().as_ref().map(|s| s.caminho.clone());
        let a = self.categoria(&lista, 0, "Aparência");
        macro_rules! chave {
            ($linha:expr,$campo:ident,$acao:expr) => {{
                let fraco = Rc::downgrade(self);
                interruptor(&$linha, cfg.$campo, move |x| {
                    if let Some(u) = fraco.upgrade() {
                        u.prefere(|p| p.$campo = x);
                        ($acao)(&u)
                    }
                })
            }};
        }
        chave!(item(&a, "Tema claro"), claro, |u: &Rc<Ui>| u
            .revelar_tema());
        if caminho.is_some() {
        let fundo = item(&a, "Fundo");
        if let Some(caminho) = caminho.clone() {
            let fraco = Rc::downgrade(self);
            fundo.append(&amostra(cfg.fundo(&caminho), "Cor do quadro", move |cor| {
                if let Some(u) = fraco.upgrade() {
                    u.prefere(|p| {
                        p.cores.insert(nome(&caminho), tinta(cor.rgb));
                    })
                }
            }));
        }
        let fraco = Rc::downgrade(self);
        let grade = amostra(tinta(cfg.linhas), "Cor da grade", move |cor| {
            if let Some(u) = fraco.upgrade() {
                u.prefere(|p| p.linhas = cor.rgb)
            }
        });
        grade.set_sensitive(cfg.grade != 0);
        fundo.append(&grade);
        let modos = linha(0);
        modos.add_css_class("linked");
        fundo.append(&modos);
        let mut primeiro = None;
        for (k, (simbolo, dica)) in [("×", "Desligado"), ("⠿", "Pontilhado"), ("▦", "Grade")]
            .into_iter()
            .enumerate()
        {
            let x = gtk::ToggleButton::with_label(simbolo);
            x.set_tooltip_text(Some(dica));
            if primeiro.is_some() {
                x.set_group(primeiro.as_ref())
            } else {
                primeiro = Some(x.clone())
            }
            x.set_active(cfg.grade == k as u8);
            let fraco = Rc::downgrade(self);
            let cor = grade.clone();
            x.connect_toggled(move |t| {
                if t.is_active()
                    && let Some(u) = fraco.upgrade()
                {
                    u.prefere(|p| p.grade = k as u8);
                    cor.set_sensitive(k != 0)
                }
            });
            modos.append(&x);
        }
        }
        chave!(item(&a, "Granulação"), grain, |u: &Rc<Ui>| u.tema());
        let fraco = Rc::downgrade(self);
        let barra = item(&a, "Zoom da interface");
        barra.append(&numero(cfg.zoom_ui * 100., 75., 150., 5., move |n| {
            if let Some(u) = fraco.upgrade() {
                u.prefere(|p| p.zoom_ui = n / 100.);
                u.atualizar_tema()
            }
        }));
        barra.append(&legenda("%"));
        if caminho.is_some() {
        let t = chave!(item(&a, "Transparência ao passar"), fade, |_: &Rc<Ui>| {});
        let it = item(&a, "Intensidade");
        vincular(&t, &it);
        let fraco = Rc::downgrade(self);
        it.append(&numero(cfg.intensidade * 100., 0., 100., 5., move |n| {
            if let Some(u) = fraco.upgrade() {
                u.prefere(|p| p.intensidade = n / 100.)
            }
        }));
        it.append(&legenda("%"));
        }
        let c = self.categoria(&lista, 1, "Comportamento");
        if caminho.is_some() {
        chave!(item(&c, "Física do barbante"), fisica, |u: &Rc<Ui>| u
            .animar());
        }
        let dicas = chave!(item(&c, "Dicas dos controles"), dicas, |u: &Rc<Ui>| u
            .atualizar_tema());
        let extra = item(&c, "Dicas animadas");
        vincular(&dicas, &extra);
        chave!(extra, animadas, |u: &Rc<Ui>| u.atualizar_tema());
        if caminho.is_none() {
            chave!(item(&c, "Inverter botão de fechar o Nexo"), direita, |u: &Rc<Ui>| u
                .inicio());
        }
        let i = self.categoria(&lista, 2, "Integrações e arquivos");
        let r = item(&i, "Discord Rich Presence");
        r.append(&self.icone(
            37,
            "Reconectar ao Discord",
            agir!(self, |u| {
                u.atividade.borrow_mut().parar();
                u.atuante()
            }),
        ));
        let discord = chave!(r, discord, |u: &Rc<Ui>| u.atuante());
        let sub = item(&i, "Mostrar nome no Discord");
        vincular(&discord, &sub);
        chave!(sub, nome_discord, |u: &Rc<Ui>| u.atuante());
        let assoc = item(&i, "Arquivos .nexo");
        if Path::new("/.flatpak-info").is_file() {
            let l = legenda("Use “Abrir com” no gerenciador de arquivos.");
            l.set_max_width_chars(25);
            l.add_css_class("legenda");
            assoc.append(&l)
        } else {
            let dlg = w.downgrade();
            assoc.append(&botao(
                "Associar",
                agir!(self, |u| if let Some(d) = dlg.upgrade() {
                    u.associar(&d)
                }),
            ));
        }
        let d = w.downgrade();
        let enviar=linha(6);
        enviar.append(&legenda("Enviar feedback"));
        enviar.append(&self.icone(33,"Relatar um problema",agir!(self,|u|{
            if let Some(d)=d.upgrade(){
                confirmar_dialogo(&d,"Enviar feedback","A issue do GitHub pode ser pública. Revise o texto e evite informações pessoais. O Nexo não envia dados automaticamente.","Abrir GitHub",Some(&u),agir!(&u,|u|u.site("https://github.com/andrealvesjacintho/Nexo/issues/new")));
            }
        })));
        let rodape = linha(8);
        if caminho.is_some() {
            let d = w.downgrade();
            let x = botao(
                "Exportar imagem",
                agir!(self, |u| {
                    if let Some(d) = d.upgrade() {
                        d.close()
                    }
                    u.exportar_png()
                }),
            );
            let ok = self
                .sessao
                .borrow()
                .as_ref()
                .is_some_and(|s| !s.b().images.is_empty());
            x.set_sensitive(ok);
            rodape.append(&x);
        }
        rodape.append(&enviar);
        rodape.append(&esticar());
        rodape.append(&fechar(&w, "Fechar"));
        b.append(&rodape);
        w.present();
    }
    fn associar(self: &Rc<Self>, pai: &gtk::Window) {
        const TIPO: &str = "application/x-nexo";
        let anterior = gio::AppInfo::default_for_type(TIPO, false)
            .map(|a| a.executable().display().to_string())
            .unwrap_or_else(|| "Nenhum".into());
        let d = pai.downgrade();
        confirmar(
            pai,
            "Associar quadros",
            &format!("Aplicativo atual — {anterior}\nAbrir arquivos .nexo com esta instalação?"),
            "Associar",
            agir!(self, |u| {
                if let Some(d) = d.upgrade() {
                    d.close()
                }
                #[cfg(unix)]
                match gio::DesktopAppInfo::new(&format!("{ID_APP}.desktop")) {
                    Some(app) => match app.set_as_default_for_type(TIPO) {
                        Ok(()) => u.avisar(36, "Associação atualizada."),
                        Err(e) => u.erro(e.into()),
                    },
                    None => u.avisar(16, "A entrada do aplicativo não está instalada."),
                }
                #[cfg(not(unix))]
                u.avisar(36, "Use as configurações do sistema.");
            }),
        );
    }
}
