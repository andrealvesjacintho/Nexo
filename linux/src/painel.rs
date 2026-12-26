//! Controles sobre o quadro. Todo comando reaproveita a seleção e a transação correntes.
use super::*;
use gtk::Align;
enum Propriedade {
    Pino,
    Corda,
    Trajeto,
    Corpo,
}
use Propriedade::*;

fn cor_item(i: &Image) -> Option<Ink> {
    if let Some(f) = i.shape {
        Some(f.stroke)
    } else if let Some(d) = &i.drawing {
        Some(d.ink)
    } else if let Some(t) = &i.text {
        if t.note == 0 {
            t.runs.first().map(|r| r.style.ink)
        } else {
            Some(t.background)
        }
    } else {
        None
    }
}
fn aplicar_cor(i: &mut Image, tinta: Ink) {
    if let Some(f) = &mut i.shape {
        f.stroke = tinta
    } else if let Some(d) = &mut i.drawing {
        Arc::make_mut(d).ink = tinta
    } else if let Some(t) = &mut i.text {
        let t = Arc::make_mut(t);
        if t.note == 0 {
            for r in &mut t.runs {
                r.style.ink = tinta;
            }
        } else {
            t.background = tinta
        }
    }
}
fn faixa(w: &impl IsA<gtk::Widget>, vertical: bool) -> gtk::ScrolledWindow {
    use gtk::PolicyType::{Automatic, Never};
    gtk::ScrolledWindow::builder()
        .child(w)
        .propagate_natural_height(true)
        .propagate_natural_width(true)
        .hscrollbar_policy(if vertical { Never } else { Automatic })
        .vscrollbar_policy(if vertical { Automatic } else { Never })
        .build()
}
impl Ui {
    pub fn editor(self: &Rc<Self>) {
        limpar(&self.painel);
        self.ferramentas.borrow_mut().clear();
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(&self.area));
        let topo = linha(5);
        topo.add_css_class("flutua");
        topo.set_halign(Align::Start);
        topo.set_valign(Align::Start);
        espaco(&topo, 16);
        topo.append(&self.icone(4, "Biblioteca", agir!(self, |u| u.voltar())));
        separar(&topo);
        let nome = botao(
            "",
            agir!(self, |u| {
                let caminho = u.sessao.borrow().as_ref().map(|s| s.caminho.clone());
                if let Some(p) = caminho {
                    u.mudar_nome(p)
                }
            }),
        );
        self.titulo.set_max_width_chars(22);
        self.titulo.set_ellipsize(gtk::pango::EllipsizeMode::End);
        nome.set_child(Some(&self.titulo));
        topo.append(&nome);
        separar(&topo);
        for k in 0..2 {
            let b = &self.historico[k];
            let dica = if k == 0 {
                "Desfazer  ·  Ctrl + Z"
            } else {
                "Refazer  ·  Ctrl + Y"
            };
            b.set_child(Some(&self.desenho(5 + k, 23, false)));
            b.set_focus_on_click(false);
            b.set_tooltip_text(self.pref.borrow().dicas.then_some(dica));
            b.update_property(&[gtk::accessible::Property::Label(dica)]);
            topo.append(b);
        }
        topo.append(&self.icone(35, "Ajuda  ·  F1", agir!(self, |u| u.ajuda())));
        overlay.add_overlay(&topo);
        let ferramentas = coluna(2);
        ferramentas.add_css_class("flutua");
        ferramentas.add_css_class("ferramentas");
        for (i, &id) in BARRA.iter().enumerate() {
            let b = self.icone(
                id,
                "",
                agir!(self, |u| {
                    if i == 11 {
                        u.configurar()
                    } else {
                        u.fazer(|s| {
                            s.cortar(true)?;
                            s.trocar(i);
                            Ok(())
                        })
                    }
                }),
            );
            b.update_property(&[gtk::accessible::Property::Label(
                catalogo::EXEMPLOS[i].titulo,
            )]);
            self.dica(&b, i);
            self.ferramentas.borrow_mut().push(b.clone());
            ferramentas.append(&b);
        }
        let painel = faixa(&ferramentas, true);
        painel.set_halign(Align::Start);
        painel.set_valign(Align::Center);
        painel.set_margin_start(16);
        painel.set_margin_top(96);
        painel.set_margin_bottom(82);
        overlay.add_overlay(&painel);
        let baixo = linha(8);
        baixo.set_valign(Align::End);
        espaco(&baixo, 16);
        self.contexto.add_css_class("flutua");
        let controles = faixa(&self.contexto, false);
        controles.set_halign(Align::Center);
        controles.set_hexpand(true);
        baixo.append(&controles);
        let zoom = linha(4);
        zoom.add_css_class("flutua");
        zoom.append(&self.icone(
            9,
            "Centralizar  ·  Ctrl + 0",
            agir!(self, |u| u.fazer(|s| s.desenquadrar(false, false))),
        ));
        separar(&zoom);
        zoom.append(&self.icone(
            8,
            "Diminuir zoom",
            agir!(self, |u| u.ampliar(1. / 1.2, false)),
        ));
        self.zoom.set_width_chars(6);
        zoom.append(&self.zoom);
        zoom.append(&self.icone(7, "Aumentar zoom", agir!(self, |u| u.ampliar(1.2, false))));
        baixo.append(&zoom);
        overlay.add_overlay(&baixo);
        self.painel.append(&overlay);
        self.area.grab_focus();
        self.atualiza();
    }
    pub fn ampliar(self: &Rc<Self>, f: f64, cursor: bool) {
        let res = {
            let mut estado = self.sessao.borrow_mut();
            let Some(s) = estado.as_mut() else { return };
            if s.gesto.is_some() {
                return;
            }
            s.camera
                .zoom_at(f, if cursor { s.cursor } else { s.vista / 2. }, s.vista);
            let (desfazer, refazer) = s.editor.history_available();
            self.historico[0].set_sensitive(desfazer);
            self.historico[1].set_sensitive(refazer);
            self.zoom
                .set_text(&format!("{}%", (s.camera.zoom * 100.).round()));
            s.salvar()
        };
        self.resultado(res);
        self.area.queue_draw();
    }
    pub fn atualiza(self: &Rc<Self>) {
        let estado = self.sessao.borrow();
        let Some(s) = estado.as_ref() else { return };
        let t = nome(&s.caminho);
        self.titulo.set_text(&t);
        self.win.set_title(Some(&format!("{t} — Nexo")));
        let (desfazer, refazer) = s.editor.history_available();
        self.historico[0].set_sensitive(desfazer);
        self.historico[1].set_sensitive(refazer);
        self.zoom
            .set_text(&format!("{}%", (s.camera.zoom * 100.).round()));
        let mut w = self
            .area
            .parent()
            .and_then(|w| w.downcast::<gtk::Overlay>().ok())
            .and_then(|o| o.first_child());
        while let Some(widget) = w {
            if widget != self.area {
                widget.set_visible(!s.foco)
            }
            w = widget.next_sibling();
        }
        for (k, b) in self.ferramentas.borrow().iter().enumerate() {
            if k == s.ferramenta {
                b.add_css_class("ativo")
            } else {
                b.remove_css_class("ativo")
            }
        }
        self.area
            .set_cursor_from_name(Some(s.cursor_nome(self.ctrl.get())));
        limpar(&self.contexto);
        let barra = &self.contexto;
        if s.recorte.is_some() {
            barra.append(&legenda("Recorte"));
            barra.append(&self.icone(
                16,
                "Cancelar",
                agir!(self, |u| u.fazer(|s| s.cortar(false))),
            ));
            barra.append(&self.icone(
                17,
                "Aplicar recorte",
                agir!(self, |u| u.fazer(|s| s.cortar(true))),
            ));
        } else if let Some(l) = s.conector() {
            barra.append(&self.icone(
                32,
                "Cortar corda",
                agir!(self, |u| u.fazer(Sessao::remover)),
            ));
            self.tamanho(l.width, Corda);
            barra.append(&self.icone(
                27,
                if l.rope {
                    "Usar linha simples"
                } else {
                    "Usar barbante"
                },
                agir!(self, |u| u.editar_corda(|l| l.rope = !l.rope)),
            ));
            if !l.rope {
                let b = self.icone(
                    5,
                    "Endireitar",
                    agir!(self, |u| u.editar_corda(|l| l.bend = Point::default())),
                );
                b.set_sensitive(l.bend.length() > 0.);
                barra.append(&b)
            }
            self.cor(
                Ink {
                    rgb: l.color,
                    alpha: l.opacity,
                },
                Corda,
            );
        } else if (6..=9).contains(&s.ferramenta) {
            let k = s.ferramenta - 6;
            let cfg = self.pref.borrow();
            let fraco = Rc::downgrade(self);
            barra.append(&numero(cfg.espessuras[k], 1., 64., 1., move |n| {
                if let Some(u) = fraco.upgrade() {
                    u.prefere(|c| c.espessuras[k] = n)
                }
            }));
            let fraco = Rc::downgrade(self);
            barra.append(&amostra(cfg.canetas[k], "Cor da ferramenta", move |cor| {
                if let Some(u) = fraco.upgrade() {
                    u.prefere(|c| c.canetas[k] = cor)
                }
            }));
        } else if s.ferramenta == 3 {
            barra.append(&legenda(if s.origens.is_empty() {
                "Clique na origem"
            } else {
                "Clique no destino"
            }));
            let t = if self.pref.borrow().barbante {
                "Barbante"
            } else {
                "Linha simples"
            };
            barra.append(&botao(
                t,
                agir!(self, |u| {
                    u.prefere(|p| p.barbante = !p.barbante);
                    u.atualiza()
                }),
            ));
        } else if !s.ids.is_empty() {
            self.selecao(s)
        }
        barra.set_visible(barra.first_child().is_some());
        if let Some(aviso) = s.banco.status().error {
            self.avisar(16, &aviso);
        }
        if s.banco.take_backup().is_some() {
            self.avisar(11, "Cópia de segurança criada.")
        }
        drop(estado);
        self.area.queue_draw();
        self.animar();
        self.atuante();
    }
    fn editar_corda(self: &Rc<Self>, f: impl FnOnce(&mut Cord)) {
        self.fazer(|s| {
            let antes = s.b().clone();
            let id = s.corda;
            if let Some(c) = s.m().cords.iter_mut().find(|l| Some(l.id) == id) {
                f(c)
            }
            s.terminar(antes)
        });
    }
    fn tamanho(self: &Rc<Self>, v: f64, campo: Propriedade) {
        let fraco = Rc::downgrade(self);
        let n = numero(
            v,
            1.,
            if matches!(campo, Pino) { 256. } else { 64. },
            1.,
            move |n| {
                let Some(u) = fraco.upgrade() else { return };
                let r = {
                    let mut estado = u.sessao.borrow_mut();
                    let Some(s) = estado.as_mut() else { return };
                    match campo {
                        Pino => s.aplicar(|i| {
                            if let Some(p) = &mut i.pin {
                                p.size = n
                            }
                        }),
                        Corda => {
                            let antes = s.b().clone();
                            let id = s.corda;
                            if let Some(c) = s.m().cords.iter_mut().find(|l| Some(l.id) == id) {
                                c.width = n
                            }
                            s.terminar(antes)
                        }
                        _ => s.aplicar(|i| {
                            if let Some(l) = &mut i.shape {
                                l.width = n as f32
                            }
                            if let Some(d) = &mut i.drawing {
                                Arc::make_mut(d).width = (n / i.size.x.min(i.size.y)).min(1.)
                            }
                        }),
                    }
                };
                u.resultado(r);
                u.area.queue_draw();
                u.animar()
            },
        );
        let inicio = Rc::new(Cell::new(0.));
        let base = inicio.clone();
        let arraste = gtk::GestureDrag::new();
        let x = n.downgrade();
        arraste.connect_drag_begin(move |_, _, _| {
            if let Some(n) = x.upgrade() {
                inicio.set(n.value())
            }
        });
        let x = n.downgrade();
        arraste.connect_drag_update(move |_, dx, _| {
            if let Some(n) = x.upgrade() {
                n.set_value(base.get() + (dx / 3.).round())
            }
        });
        n.add_controller(arraste);
        self.contexto.append(&n);
    }
    fn cor(self: &Rc<Self>, v: Ink, campo: Propriedade) {
        let fraco = Rc::downgrade(self);
        self.contexto.append(&amostra(
            v,
            match campo {
                Pino => "Cor do pino",
                Corda => "Cor da corda",
                _ => "Cor da seleção",
            },
            move |cor| {
                let Some(u) = fraco.upgrade() else { return };
                match campo {
                    Pino => u.fazer(|s| {
                        s.aplicar(|i| {
                            if let Some(p) = &mut i.pin {
                                p.color = cor.rgb;
                                p.opacity = cor.alpha
                            }
                        })
                    }),
                    Corda => u.editar_corda(|l| {
                        l.color = cor.rgb;
                        l.opacity = cor.alpha
                    }),
                    _ => u.fazer(|s| s.aplicar(|i| aplicar_cor(i, cor))),
                }
            },
        ))
    }
    fn selecao(self: &Rc<Self>, s: &Sessao) {
        let b = &self.contexto;
        let travado = !s.livre();
        if !travado {
            if let Some(i) = s.unica() {
                let id = i.id;
                if i.text.is_some() {
                    b.append(&self.icone(13, "Editar texto", agir!(self, |u| u.escrever(id))));
                }
                if i.asset != 0 {
                    b.append(&botao(
                        "Recortar",
                        agir!(self, |u| u.fazer(|s| {
                            if let Some(i) = s.unica() {
                                s.recorte = Some((i.id, i.crop.unwrap_or_default()))
                            }
                            Ok(())
                        })),
                    ));
                }
            }
            if s.escolhidas().all(|i| i.asset != 0)
                || s.escolhidas()
                    .all(|i| i.text.as_ref().is_some_and(|t| t.note != 0))
            {
                b.append(&self.icone(
                    27,
                    if s.escolhidas().all(|i| i.asset != 0) {
                        "Alternar moldura Polaroid"
                    } else {
                        "Alternar entre nota e papel"
                    },
                    agir!(self, |u| u.fazer(|s| s.aplicar(Sessao::trocar_nota))),
                ));
            }
            if s.escolhidas().all(|i| i.shape.is_some()) {
                let fis = s.escolhidas().next().unwrap().shape.unwrap();
                for (k, label) in ["←", if fis.dashed { "- - -" } else { "━━━" }, "→"]
                    .iter()
                    .enumerate()
                {
                    let x = botao(
                        label,
                        agir!(self, |u| u.fazer(|s| s.aplicar(|i| {
                            if let Some(f) = &mut i.shape {
                                if k == 1 {
                                    f.dashed = !fis.dashed;
                                    return;
                                }
                                let (mut inicio, mut fim) = (f.heads == 2, f.heads != 0);
                                if k == 0 {
                                    inicio = !inicio
                                } else {
                                    fim = !fim
                                }
                                f.heads = u8::from(inicio) + u8::from(fim);
                                if inicio && !fim {
                                    f.reverse_x = !f.reverse_x;
                                    f.reverse_y = !f.reverse_y;
                                    f.links.swap(0, 1);
                                    f.edge_uv.swap(0, 1);
                                }
                            }
                        }))),
                    );
                    if k == 0 && fis.heads == 2 || k == 2 && fis.heads > 0 {
                        x.add_css_class("ativo")
                    }
                    b.append(&x)
                }
                self.tamanho(fis.width as f64, Trajeto);
                let ajuste = self.icone(
                    5,
                    "Endireitar",
                    agir!(self, |u| u.fazer(|s| s.aplicar(|i| i
                        .shape
                        .as_mut()
                        .unwrap()
                        .bend = None))),
                );
                ajuste.set_sensitive(
                    s.escolhidas()
                        .any(|i| i.shape.is_some_and(|f| f.bend.is_some())),
                );
                b.append(&ajuste)
            }
            if s.escolhidas().all(|i| i.drawing.is_some()) {
                let i = s.escolhidas().next().unwrap();
                self.tamanho(
                    i.drawing.as_ref().unwrap().width * i.size.x.min(i.size.y),
                    Trajeto,
                )
            }
            if let Some(ink) = s.escolhidas().find_map(cor_item) {
                self.cor(ink, Corpo)
            }
            if s.escolhidas().any(|i| i.shape.is_none()) {
                if b.first_child().is_some() {
                    separar(b)
                }
                let pin = s.escolhidas().find_map(|i| i.pin.as_ref());
                let x = self.icone(
                    2,
                    if pin.is_some() {
                        "Alternar pino"
                    } else {
                        "Adicionar pino"
                    },
                    agir!(self, |u| u.fazer(Sessao::pinos)),
                );
                if let Some(pin) = pin {
                    x.add_css_class("ativo");
                    b.append(&x);
                    self.tamanho(pin.size, Pino);
                    self.cor(
                        Ink {
                            rgb: pin.color,
                            alpha: pin.opacity,
                        },
                        Pino,
                    )
                } else {
                    b.append(&x)
                }
            }
            if s.ids.len() > 1 {
                separar(b);
                let juntos = s
                    .escolhidas()
                    .next()
                    .is_some_and(|i| i.group != 0 && s.escolhidas().all(|j| j.group == i.group));
                b.append(&botao(
                    if juntos { "Desagrupar" } else { "Agrupar" },
                    agir!(self, |u| u.fazer(|s| s.grupo(juntos))),
                ));
            }
        }
        if b.first_child().is_some() {
            separar(b)
        }
        b.append(&botao(
            if travado { "Desbloquear" } else { "Bloquear" },
            agir!(self, |u| u.bloquear()),
        ));
    }
    pub fn bloquear(self: &Rc<Self>) {
        self.fazer(|s| {
            let antes = s.b().clone();
            let novo = s.livre();
            for i in &mut s.editor.board.images {
                if s.ids.contains(&i.id) {
                    i.locked = novo
                }
            }
            s.terminar(antes)
        });
    }
}
