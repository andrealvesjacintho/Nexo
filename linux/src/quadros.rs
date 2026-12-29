//! Biblioteca no diretório de dados do usuário. Miniaturas são lidas sem abrir o arquivo para escrita.
use super::*;
use std::time::Instant;
use storage::{Cover, Operation, backup};

pub fn caminho(s: &str) -> Result<PathBuf> {
    let s = s.strip_suffix(".nexo").unwrap_or(s).trim();
    ensure!(
        !s.is_empty()
            && s.len() < 200
            && !s.starts_with('.')
            && !s.ends_with('.')
            && !s
                .chars()
                .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c)),
        "Escolha um nome válido para o quadro."
    );
    let p = biblioteca().join(format!("{s}.nexo"));
    ensure!(
        backup::original(&p).is_none(),
        "Esse nome está reservado para cópias de segurança."
    );
    ensure!(!p.try_exists()?, "Já existe um quadro com esse nome.");
    Ok(p)
}
pub fn livre(base: &str) -> String {
    for n in 1.. {
        let v = if n == 1 {
            base.into()
        } else {
            format!("{base} {n}")
        };
        if !biblioteca().join(format!("{v}.nexo")).exists() {
            return v;
        }
    }
    unreachable!()
}
impl Ui {
    fn marca(self: &Rc<Self>) -> gtk::Button {
        let b = botao("", agir!(self, |u| u.win.close()));
        let cfg = self.pref.borrow();
        let z = cfg.zoom_ui;
        let lado = |n: f64| (z * n).round() as i32;
        let claro = cfg.claro;
        let area = gtk::DrawingArea::builder()
            .content_width(lado(92.))
            .content_height(lado(54.))
            .build();
        let inicio = Rc::new(Cell::new(None::<Instant>));
        let fase = Rc::new(Cell::new(0.0f64));
        let chama = inicio.clone();
        let valor = fase.clone();
        let cor = if claro { 0x181818 } else { 0xf8f8f8 };
        // O cabeçalho claro usa a versão preta da marca, sem inverter os pixels.
        let logo = if claro {
            arte::imagem(include_bytes!("../../recursos/logo/nexo_preto.png"), lado(96.))
        } else {
            arte::imagem(ART[18], lado(96.)).map(|g| arte::tingir(&g, cor, false))
        }.ok();
        let fogo = arte::imagem(
            if claro {
                include_bytes!("../../recursos/icones/isqueiro_preto.png")
            } else {
                include_bytes!("../../recursos/icones/isqueiro_fogo.png")
            },
            1008,
        )
        .ok();
        let isqueiro = arte::imagem(ART[28], lado(100.))
            .map(|g| arte::tingir(&g, cor, false))
            .ok();
        area.set_draw_func(move |_, c, _, _| {
            let t = valor.get();
            let t = t * t * (3. - 2. * t);
            c.scale(z, z);
            let _ = c.save();
            c.translate(23., 22.);
            c.rotate((-18. * t).to_radians());
            if let Some(g) = &logo {
                arte::bitmap(c, g, p(-22., -22.), p(44., 44.), 1.)
            }
            let _ = c.restore();
            let w = 39. + t * 9.;
            let pos = p(83. - w, 49. - w * 0.8);
            if let Some(g) = &isqueiro {
                arte::bitmap(
                    c,
                    g,
                    pos,
                    p(w, w),
                    if claro {
                        0.65 + 0.35 * t
                    } else {
                        0.25 + 0.75 * t
                    },
                )
            }
            if let (Some(g), Some(h)) = (&fogo, chama.get()) {
                let n = (h.elapsed().as_millis() * 3 / 1000).min(20) as i32;
                if g.width() >= 1008 && g.height() >= 432 {
                    let img = g.new_subpixbuf((n % 7) * 144, (n / 7) * 144, 144, 144);
                    arte::bitmap(c, &img, pos, p(w, w), t);
                }
            }
        });
        let motion = gtk::EventControllerMotion::new();
        let ativa = Rc::new(Cell::new(false));
        let alvo = area.downgrade();
        let alternar = move |on: bool| {
            inicio.set(on.then(Instant::now));
            if ativa.replace(true) {
                return;
            }
            let inicio = inicio.clone();
            let fase = fase.clone();
            let ativa = ativa.clone();
            let a = alvo.clone();
            let mut antes = Instant::now();
            glib::timeout_add_local(Duration::from_millis(16), move || {
                if let Some(a) = a.upgrade() {
                    let k = inicio.get();
                    let v = (fase.get()
                        + antes.elapsed().as_secs_f64() * if k.is_some() { 4. } else { -4. })
                    .clamp(0., 1.);
                    fase.set(v);
                    antes = Instant::now();
                    a.queue_draw();
                    if k.is_some_and(|i| i.elapsed().as_secs_f64() < 7.) || k.is_none() && v > 0. {
                        return glib::ControlFlow::Continue;
                    }
                }
                ativa.set(false);
                glib::ControlFlow::Break
            });
        };
        let entrar = alternar.clone();
        motion.connect_enter(move |_, _, _| entrar(true));
        motion.connect_leave(move |_| alternar(false));
        b.add_controller(motion);
        if cfg.dicas {
            b.set_tooltip_text(Some("Fechar o Nexo"))
        }
        b.set_child(Some(&area));
        b
    }
    pub fn inicio(self: &Rc<Self>) {
        self.miniaturas.set(self.miniaturas.get() + 1);
        limpar(&self.painel);
        self.ferramentas.borrow_mut().clear();
        self.win.set_title(Some("Nexo"));
        self.espaco.set(false);
        self.ctrl.set(false);
        let topo = linha(10);
        topo.add_css_class("topo");
        let direita = self.pref.borrow().direita;
        if !direita {
            topo.append(&self.marca())
        }
        topo.append(&esticar());
        // A altura da marca animada não deve esticar os quatro atalhos do cabeçalho.
        let acao = |b: &gtk::Button| {
            b.set_valign(gtk::Align::Center);
            topo.append(b);
        };
        acao(&self.icone(35, "Ajuda  ·  F1", agir!(self, |u| u.ajuda())));
        acao(&self.icone(11, "Backup local", agir!(self, |u| u.backup())));
        let novo = self.icone(7, "Novo quadro  ·  Ctrl + N", agir!(self, |u| u.novo()));
        novo.set_child(Some(&self.desenho(7, 24, true)));
        novo.add_css_class("principal");
        acao(&novo);
        separar(&topo);
        let ajustes = self.icone(10, "Configurações", agir!(self, |u| u.configurar()));
        acao(&ajustes);
        if direita {
            separar(&topo);
            topo.append(&self.marca())
        }
        self.painel.append(&topo);
        let grade = gtk::FlowBox::builder()
            .selection_mode(gtk::SelectionMode::None)
            .min_children_per_line(1)
            .max_children_per_line(20)
            .column_spacing(15)
            .row_spacing(15)
            .homogeneous(true)
            .valign(gtk::Align::Start)
            .halign(gtk::Align::Start)
            .build();
        espaco(&grade, 36);
        self.painel.append(&rolar(&grade));
        self.atuante();
        let mut arquivos = Vec::new();
        match std::fs::read_dir(biblioteca()) {
            Ok(pasta) => {
                for ent in pasta.flatten() {
                    let p = ent.path();
                    if p.extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("nexo"))
                        && !nome(&p).starts_with('.')
                        && backup::original(&p).is_none()
                        && ent.file_type().is_ok_and(|t| t.is_file())
                    {
                        arquivos.push((ent.metadata().ok().and_then(|m| m.modified().ok()), p))
                    }
                }
            }
            Err(e) => {
                self.erro(e.into());
                return;
            }
        }
        arquivos.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut cartoes = Vec::new();
        let mut lista = Vec::new();
        let z = self.pref.borrow().zoom_ui;
        for (_, path) in arquivos {
            let cartao = coluna(3);
            cartao.add_css_class("cartao");
            let img = gtk::DrawingArea::builder()
                .content_width((270. * z) as i32)
                .content_height((142. * z) as i32)
                .build();
            let p = path.clone();
            let abrir = botao("", agir!(self, |u| u.abrir(p.clone())));
            abrir.set_child(Some(&img));
            cartao.append(&abrir);
            let rodape = linha(6);
            let p = path.clone();
            let nome_b = botao("", agir!(self, |u| u.abrir(p.clone())));
            let texto = legenda(&nome(&path));
            texto.set_wrap(false);
            texto.set_ellipsize(gtk::pango::EllipsizeMode::End);
            texto.set_max_width_chars(20);
            nome_b.set_child(Some(&texto));
            rodape.append(&nome_b);
            rodape.append(&esticar());
            let (op, pop, items) = self.menu(10, "Opções do quadro");
            for (i, s) in [
                "Renomear",
                "Escolher ícone",
                "Usar imagem de capa",
                "Restaurar miniatura",
                "Duplicar",
                "Exportar quadro (.nexo)",
                "Excluir…",
            ]
            .iter()
            .enumerate()
            {
                let p = path.clone();
                let menu = pop.downgrade();
                let x = botao(
                    s,
                    agir!(self, |u| {
                        if let Some(m) = menu.upgrade() {
                            m.popdown()
                        }
                        u.acao_quadro(p.clone(), i)
                    }),
                );
                items.append(&x)
            }
            rodape.append(&op);
            cartao.append(&rodape);
            grade.insert(&cartao, -1);
            lista.push(path);
            cartoes.push(img);
        }
        if cartoes.is_empty() {
            return;
        }
        // A fila de uma miniatura evita manter as imagens originais de todos os quadros em memória.
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        std::thread::spawn(move || {
            for (n, path) in lista.into_iter().enumerate() {
                let mini = storage::preview(&path);
                if tx.send((n, path, mini)).is_err() {
                    break;
                }
            }
        });
        let fraco = Rc::downgrade(self);
        let versao = self.miniaturas.get();
        glib::timeout_add_local(Duration::from_millis(18), move || {
            let Some(u) = fraco.upgrade().filter(|u| u.miniaturas.get() == versao) else {
                return glib::ControlFlow::Break;
            };
            match rx.try_recv() {
                Ok((n, arquivo, res)) => {
                    let area = &cartoes[n];
                    let fundo = u.pref.borrow().fundo(&arquivo);
                    if let Ok((capa, s, ativos)) = res {
                        let w = area.content_width() * 2;
                        let h = area.content_height() * 2;
                        if let Ok(sup) =
                            gtk::cairo::ImageSurface::create(gtk::cairo::Format::Rgb24, w, h)
                            && let Ok(c) = gtk::cairo::Context::new(&sup)
                        {
                            let vista = p(w as f64, h as f64);
                            let icone = capa
                                .emoji
                                .strip_prefix("nexo:")
                                .and_then(|n| n.parse::<usize>().ok())
                                .and_then(|k| ART.get(k));
                            if icone.is_some() || !capa.bytes.is_empty() {
                                arte::cor(&c, fundo.rgb, 1.);
                                let _ = c.paint();
                                if let Ok(mut f) =
                                    arte::imagem(icone.copied().unwrap_or(&capa.bytes), w)
                                {
                                    if icone.is_some() {
                                        f = arte::tingir(
                                            &f,
                                            contraste_capa(fundo.rgb),
                                            false,
                                        )
                                    }
                                    let tam = p(f.width() as f64, f.height() as f64);
                                    let tam = tam
                                        * if icone.is_some() {
                                            vista.y * 0.52 / tam.y
                                        } else {
                                            (vista.x / tam.x).max(vista.y / tam.y)
                                        };
                                    arte::bitmap(&c, &f, (vista - tam) / 2., tam, 1.);
                                }
                            } else {
                                arte::pintar(
                                    &c,
                                    &s.board,
                                    &ativos,
                                    &Default::default(),
                                    arte::adaptar(&s.board, vista),
                                    vista,
                                    fundo,
                                    None,
                                    false,
                                );
                            }
                            area.set_draw_func(move |_, c, x, y| {
                                arte::caixa(c, p(0., 0.), p(x as f64, y as f64), 9.);
                                c.clip();
                                c.scale(x as f64 / w as f64, y as f64 / h as f64);
                                let _ = c.set_source_surface(&sup, 0., 0.);
                                let _ = c.paint();
                            });
                            area.queue_draw();
                        }
                    } else {
                        area.set_tooltip_text(Some("Não foi possível gerar a miniatura."))
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return glib::ControlFlow::Break;
                }
                _ => {}
            }
            glib::ControlFlow::Continue
        });
    }
    pub fn novo(self: &Rc<Self>) {
        let fraco = Rc::downgrade(self);
        perguntar(
            &self.win,
            "Novo quadro",
            &livre("Quadro"),
            "Criar",
            move |s| {
                let p = caminho(&s)?;
                if let Some(u) = fraco.upgrade() {
                    let sessao = Sessao::abrir(p)?;
                    sessao.salvar()?;
                    u.entrar(sessao);
                }
                Ok(())
            },
        );
    }
    pub fn abrir(self: &Rc<Self>, p: PathBuf) {
        if self.sessao.borrow().is_some() || !self.painel.is_sensitive() {
            return;
        }
        // Centraliza os pontos na junção do cabeçalho com a biblioteca, inclusive com zoom.
        if let Some(topo) = self.painel.first_child() {
            let raio = (14. * self.pref.borrow().zoom_ui).round() as i32 + 8;
            self.carga
                .set_margin_top((topo.allocated_height() - raio).max(0));
        }
        let fraco = Rc::downgrade(self);
        self.painel.set_sensitive(false);
        self.carga.set_reveal_child(true);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let a = Storage::open(&p);
            let _ = tx.send((p, a));
        });
        glib::timeout_add_local(Duration::from_millis(18), move || {
            let Some(u) = fraco.upgrade() else {
                return glib::ControlFlow::Break;
            };
            match rx.try_recv() {
                Ok((p, Ok((b, s, a)))) => {
                    u.painel.set_sensitive(true);
                    u.carga.set_reveal_child(false);
                    u.entrar(Sessao::carregar(p, b, s, a));
                }
                Ok((_, Err(e))) => {
                    u.painel.set_sensitive(true);
                    u.carga.set_reveal_child(false);
                    u.erro(e);
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    u.painel.set_sensitive(true);
                    u.carga.set_reveal_child(false);
                    u.avisar(16, "Não foi possível abrir o quadro.")
                }
                _ => return glib::ControlFlow::Continue,
            }
            glib::ControlFlow::Break
        });
    }
    pub fn entrar(self: &Rc<Self>, s: Sessao) {
        if self.sessao.borrow().is_some() {
            return;
        }
        self.miniaturas.set(self.miniaturas.get() + 1);
        let aviso = s.banco.take_backup();
        *self.sessao.borrow_mut() = Some(s);
        self.editor();
        if aviso.is_some() {
            self.avisar(11, "Cópia de segurança criada.")
        }
    }
    pub fn voltar(self: &Rc<Self>) {
        match self.concluir() {
            Ok(()) => self.inicio(),
            Err(e) => self.erro(e),
        }
    }
    pub fn mudar_nome(self: &Rc<Self>, antigo: PathBuf) {
        let fraco = Rc::downgrade(self);
        perguntar(
            &self.win,
            "Renomear quadro",
            &nome(&antigo),
            "Renomear",
            move |s| {
                let Some(u) = fraco.upgrade() else {
                    return Ok(());
                };
                if s == nome(&antigo) {
                    return Ok(());
                }
                let dest = caminho(&s)?;
                let aberto = u.sessao.borrow().is_some();
                if aberto {
                    u.concluir()?
                }
                let resultado = storage::operate(&antigo, Operation::Rename(dest.clone()));
                if resultado.is_ok() {
                    u.prefere(|cfg| {
                        if let Some(c) = cfg.cores.remove(&nome(&antigo)) {
                            cfg.cores.insert(nome(&dest), c);
                        }
                    });
                }
                if aberto {
                    u.abrir(if resultado.is_ok() {
                        dest
                    } else {
                        antigo.clone()
                    })
                } else {
                    u.inicio()
                }
                resultado
            },
        )
    }
    fn capa(self: &Rc<Self>, p: &Path, c: Cover) {
        match storage::customize(p, c) {
            Ok(()) => self.inicio(),
            Err(e) => self.erro(e),
        }
    }
    fn acao_quadro(self: &Rc<Self>, p: PathBuf, indice: usize) {
        match indice {
            0 => self.mudar_nome(p),
            1 => {
                let (w, b) = dialogo(&self.win, "Escolher ícone", 388);
                let grade = gtk::Grid::new();
                for (pos,k) in (0..ART.len()).filter(|k|!(50..=54).contains(k)).enumerate() {
                    let dest = p.clone();
                    let d = w.downgrade();
                    let x = self.icone(
                        k,
                        "",
                        agir!(self, |u| {
                            if let Some(d) = d.upgrade() {
                                d.close()
                            }
                            u.capa(
                                &dest,
                                Cover {
                                    emoji: format!("nexo:{k}"),
                                    bytes: vec![],
                                },
                            );
                        }),
                    );
                    grade.attach(&x, pos as i32 % 6, pos as i32 / 6, 1, 1);
                }
                grade.set_column_homogeneous(true);
                grade.set_row_spacing(5);
                b.append(&grade);
                w.present();
            }
            2 => self.escolher(
                "Usar imagem de capa",
                None,
                &["png", "jpg", "jpeg", "gif", "bmp", "webp"],
                move |u, src| {
                    let bytes = std::fs::read(src)?;
                    arte::dimensoes(&bytes)?;
                    u.capa(
                        &p,
                        Cover {
                            emoji: String::new(),
                            bytes,
                        },
                    );
                    Ok(())
                },
            ),
            3 => self.capa(&p, Cover::default()),
            4 => {
                let s = livre(&format!("{} - cópia", nome(&p)));
                match caminho(&s).and_then(|dest| storage::operate(&p, Operation::Duplicate(dest)))
                {
                    Ok(()) => {
                        self.prefere(|cfg| {
                            if let Some(c) = cfg.cores.get(&nome(&p)).copied() {
                                cfg.cores.insert(s, c);
                            }
                        });
                        self.inicio();
                    }
                    Err(e) => self.erro(e),
                }
            }
            5 => {
                let sugestao = format!("{}.nexo", nome(&p));
                self.escolher(
                    "Exportar quadro",
                    Some(&sugestao),
                    &["nexo"],
                    move |u, dest| {
                        let cor = u.pref.borrow().fundo(&p);
                        storage::export_one(&p, &dest, cor)?;
                        u.avisar(17, "Quadro exportado.");
                        Ok(())
                    },
                )
            }
            _ => confirmar(
                &self.win,
                "Excluir quadro",
                &format!(
                    "Excluir “{}” da biblioteca? Esta ação não pode ser desfeita.",
                    nome(&p)
                ),
                "Excluir",
                agir!(self, |u| {
                    match storage::operate(&p, Operation::Delete) {
                        Ok(()) => {
                            u.prefere(|cfg| {
                                cfg.cores.remove(&nome(&p));
                            });
                            u.inicio();
                        }
                        Err(e) => u.erro(e),
                    }
                }),
            ),
        }
    }
}

// Luminância relativa sRGB. O limiar maximiza o contraste com preto ou branco.
pub(super) fn contraste_capa(rgb:u32)->u32 {
    let linear=|n:u32| {
        let x=((rgb>>n)&255) as f32/255.;
        if x<=0.04045 { x/12.92 } else { ((x+0.055)/1.055).powf(2.4) }
    };
    if 0.2126*linear(16)+0.7152*linear(8)+0.0722*linear(0)>0.179 {0} else {0xfefefe}
}
