//! Eventos de teclado, mouse e arrastar arquivos. Atalhos do quadro não entram na edição dos campos.
use super::*;
use gdk::{Key as K, ModifierType as M};
use glib::Propagation::{Proceed, Stop};

impl Ui {
    pub fn eventos(self: &Rc<Self>) {
        let fraco = Rc::downgrade(self);
        self.area.set_draw_func(move |_, c, w, h| {
            if let Some(u) = fraco.upgrade() {
                let pref = u.pref.borrow();
                let mut sess = u.sessao.borrow_mut();
                if let Some(s) = sess.as_mut() {
                    s.vista = p(w as f64, h as f64);
                    arte::pintar(
                        c,
                        s.b(),
                        &s.recursos,
                        &s.cache,
                        s.camera,
                        s.vista,
                        pref.fundo(&s.caminho),
                        Some((s, &pref)),
                        false,
                    )
                }
            }
        });
        let movimento = gtk::EventControllerMotion::new();
        let fraco = Rc::downgrade(self);
        movimento.connect_motion(move |ev, x, y| {
            if let Some(u) = fraco.upgrade() {
                let m = ev.current_event_state();
                let (tool, redesenhar) = {
                    let mut a = u.sessao.borrow_mut();
                    let Some(s) = a.as_mut() else { return };
                    let antes = s.ferramenta;
                    s.movimento(p(x, y), m.contains(M::SHIFT_MASK));
                    u.area
                        .set_cursor_from_name(Some(s.cursor_nome(m.contains(M::CONTROL_MASK))));
                    (
                        s.ferramenta != antes,
                        s.gesto.is_some() || !s.origens.is_empty() || u.pref.borrow().fade,
                    )
                };
                if tool {
                    u.atualiza()
                } else if redesenhar {
                    u.area.queue_draw();
                    if u.arrastando.get() != 0 {
                        u.animar()
                    }
                }
            }
        });
        let fraco = Rc::downgrade(self);
        movimento.connect_leave(move |_| {
            let Some(u) = fraco.upgrade() else { return };
            let mudou = {
                let mut a = u.sessao.borrow_mut();
                let Some(s) = a.as_mut() else { return };
                if s.gesto.is_some() { return }
                let antes = s.ferramenta;
                s.movimento(p(-1e9, -1e9), false);
                s.ferramenta != antes
            };
            if mudou { u.atualiza() } else { u.area.queue_draw() }
        });
        self.area.add_controller(movimento);
        let clique = gtk::GestureClick::new();
        clique.set_button(0);
        let fraco = Rc::downgrade(self);
        clique.connect_pressed(move |ev, n, x, y| {
            let Some(u) = fraco.upgrade() else { return };
            if u.arrastando.get() != 0 {
                return;
            }
            u.area.grab_focus();
            let botao = ev.current_button();
            let r = {
                let mut a = u.sessao.borrow_mut();
                let Some(s) = a.as_mut() else { return };
                let r = s.pressionar(
                    p(x, y),
                    botao,
                    n == 2,
                    ev.current_event_state(),
                    u.espaco.get(),
                    &u.pref.borrow(),
                );
                if s.gesto.is_some() {
                    u.arrastando.set(botao)
                }
                r
            };
            u.pedido(r)
        });
        let fraco = Rc::downgrade(self);
        clique.connect_released(move |ev, _, x, y| {
            let Some(u) = fraco.upgrade() else { return };
            if u.arrastando.get() == 0 || u.arrastando.get() != ev.current_button() {
                return;
            }
            u.arrastando.set(0);
            let r = {
                let mut a = u.sessao.borrow_mut();
                let Some(s) = a.as_mut() else { return };
                s.liberar(
                    p(x, y),
                    ev.current_event_state().contains(M::SHIFT_MASK),
                    &u.pref.borrow(),
                )
            };
            u.pedido(r);
        });
        let fraco = Rc::downgrade(self);
        clique.connect_cancel(move |_, _| {
            if let Some(u) = fraco.upgrade()
                && u.arrastando.replace(0) != 0
            {
                u.fazer(|s| {
                    s.cancelar();
                    Ok(())
                })
            }
        });
        self.area.add_controller(clique);
        let roda = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::BOTH_AXES);
        let fraco = Rc::downgrade(self);
        roda.connect_scroll(move |ev, dx, dy| {
            let Some(u) = fraco.upgrade() else {
                return Proceed;
            };
            if u.arrastando.get() != 0 {
                return Stop;
            }
            if !ev.current_event_state().contains(M::CONTROL_MASK)
                && let Some(s) = u.sessao.borrow_mut().as_mut()
            {
                let q = s.mundo(s.cursor);
                if let Some(id) = gestos::alvo(s.b(), q, s.camera.zoom)
                    && let Some(im) = s
                        .b()
                        .image(id)
                        .filter(|im| im.text.is_some() && !im.polaroid())
                    && let Some(max) = arte::rolagem_maxima(im).filter(|v| *v > 1.)
                {
                    let v = s.deslocamento.entry(id).or_default();
                    *v = (*v + dy * 38.).clamp(0., max);
                    u.area.queue_draw();
                    return Stop;
                }
            }
            let d = if dy.abs() >= dx.abs() { dy } else { dx };
            u.ampliar(1.14_f64.powf(-d.clamp(-8., 8.)), true);
            Stop
        });
        self.area.add_controller(roda);
        let teclado = gtk::EventControllerKey::new();
        teclado.set_propagation_phase(gtk::PropagationPhase::Capture);
        let fraco = Rc::downgrade(self);
        teclado.connect_key_pressed(move |_, k, _, m| {
            if let Some(u) = fraco.upgrade()
                && u.tecla(k, m)
            {
                Stop
            } else {
                Proceed
            }
        });
        let fraco = Rc::downgrade(self);
        teclado.connect_key_released(move |_, k, _, _| {
            if let Some(u) = fraco.upgrade() {
                if k == K::space {
                    u.espaco.set(false)
                }
                if k == K::Control_L || k == K::Control_R {
                    u.ctrl.set(false)
                }
                if let Some(s) = u.sessao.borrow_mut().as_mut() {
                    if k == K::Shift_L || k == K::Shift_R {
                        s.altar = false;
                        u.area.queue_draw()
                    }
                    u.area
                        .set_cursor_from_name(Some(s.cursor_nome(u.ctrl.get())));
                }
            }
        });
        self.win.add_controller(teclado);
        let fraco = Rc::downgrade(self);
        self.win.connect_is_active_notify(move |w| {
            if !w.is_active()
                && let Some(u) = fraco.upgrade()
            {
                u.espaco.set(false);
                u.ctrl.set(false);
                u.arrastando.set(0);
                if let Some(s) = u.sessao.borrow_mut().as_mut() {
                    s.cancelar();
                    s.altar = false;
                    u.area.queue_draw()
                }
            }
        });
        let alvo = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
        let fraco = Rc::downgrade(self);
        let painel = self.painel.downgrade();
        alvo.connect_drop(move |_, v, x, y| {
            let Ok(files) = v.get::<gdk::FileList>() else {
                return false;
            };
            let Some(u) = fraco.upgrade() else {
                return false;
            };
            if let Some(painel) = painel.upgrade()
                && let Some(pt) =
                    painel.compute_point(&u.area, &gtk::graphene::Point::new(x as f32, y as f32))
                && let Some(s) = u.sessao.borrow_mut().as_mut()
            {
                s.cursor = p(pt.x() as f64, pt.y() as f64);
            }
            u.arquivos(files.files().iter().filter_map(gio::File::path).collect());
            true
        });
        self.painel.add_controller(alvo);
    }
    fn pedido(self: &Rc<Self>, r: Result<Pedido>) {
        self.atualiza();
        match r {
            Ok(Pedido::Escrever(id)) => self.escrever(id),
            Ok(Pedido::Link(url)) => self.site(&url),
            Ok(Pedido::Nenhum) => {}
            Err(e) => self.erro(e),
        }
    }
    fn tecla(self: &Rc<Self>, k: K, m: M) -> bool {
        if k == K::F11 {
            if self.win.is_fullscreen() {
                self.win.unfullscreen()
            } else {
                self.win.fullscreen()
            }
            return true;
        }
        if k == K::F1 {
            self.ajuda();
            return true;
        }
        if !self.painel.is_sensitive() {
            return true;
        }
        let ctrl = m.contains(M::CONTROL_MASK);
        let shift = m.contains(M::SHIFT_MASK);
        let letra = k
            .to_unicode()
            .map(|c| c.to_ascii_lowercase())
            .unwrap_or_default();
        if self.sessao.borrow().is_none() {
            if ctrl && letra == 'n' {
                self.novo();
                return true;
            }
            if ctrl && letra == 'o' {
                self.backup();
                return true;
            }
            return false;
        }
        if gtk::prelude::GtkWindowExt::focus(&self.win).is_some_and(|w| {
            w.is::<gtk::Text>() || w.is::<gtk::Entry>() || w.is::<gtk::SpinButton>()
        }) {
            if k == K::Escape || k == K::Return {
                self.area.grab_focus();
                return true;
            }
            return false;
        }
        if k == K::Escape {
            self.arrastando.set(0);
            self.fazer(|s| {
                if s.gesto.is_some() {
                    s.cancelar();
                } else if s.recorte.is_some() {
                    s.cortar(false)?
                } else if s.foco {
                    s.foco = false
                } else {
                    s.trocar(0);
                    s.ids.clear();
                    s.corda = None;
                }
                Ok(())
            });
            return true;
        }
        if k == K::Shift_L
            || k == K::Shift_R
            || k == K::Control_L
            || k == K::Control_R
            || k == K::space
        {
            if k == K::space {
                self.espaco.set(true)
            }
            if k == K::Control_L || k == K::Control_R {
                self.ctrl.set(true)
            }
            if let Some(s) = self.sessao.borrow_mut().as_mut() {
                if k == K::Shift_L || k == K::Shift_R {
                    s.altar = true;
                    self.area.queue_draw()
                }
                self.area.set_cursor_from_name(Some(if self.espaco.get() {
                    "grab"
                } else {
                    s.cursor_nome(self.ctrl.get())
                }));
            }
            return true;
        }
        if self.arrastando.get() != 0 {
            return false;
        }
        if ctrl {
            match letra {
                'z' | 'y' => self.fazer(|s| s.historico(shift || letra == 'y')),
                'l' => self.bloquear(),
                'g' => self.fazer(|s| s.grupo(shift)),
                'd' => self.fazer(|s| {
                    if s.ids.is_empty() {
                        Ok(())
                    } else {
                        s.colar(s.fragmento()?, None)
                    }
                }),
                'a' => self.fazer(|s| {
                    s.trocar(0);
                    s.corda = None;
                    s.ids = s.b().images.iter().map(|i| i.id).collect();
                    Ok(())
                }),
                'c' | 'x' => self.resultado(self.copiar(letra == 'x')),
                'v' => self.colar(),
                's' => self.fazer(|s| s.consolidar(false)),
                'o' => self.importar_imagem(),
                'w' => self.voltar(),
                '0' | '2' | '3' => self.fazer(|s| s.desenquadrar(letra == '2', letra != '0')),
                '1' => self.fazer(|s| {
                    s.camera.zoom = 1.;
                    s.salvar()
                }),
                '+' | '=' => self.ampliar(1.2, false),
                '-' => self.ampliar(1. / 1.2, false),
                _ => return false,
            }
            return true;
        }
        if m.contains(M::ALT_MASK) {
            return false;
        }
        match k {
            K::Tab => self.fazer(|s| {
                s.foco = !s.foco;
                Ok(())
            }),
            K::Return | K::KP_Enter => self.fazer(|s| s.cortar(true)),
            K::F2 => {
                let p = self.sessao.borrow().as_ref().unwrap().caminho.clone();
                self.mudar_nome(p)
            }
            K::Delete | K::BackSpace => self.fazer(Sessao::remover),
            K::Page_Up | K::Page_Down => self.fazer(|s| s.nivel(k == K::Page_Up)),
            K::Left | K::Right | K::Up | K::Down => {
                let d = match k {
                    K::Left => p(-1., 0.),
                    K::Right => p(1., 0.),
                    K::Down => p(0., 1.),
                    _ => p(0., -1.),
                };
                let linhas = self.pref.borrow().grade == 2;
                self.fazer(|s| s.seta(d, shift, linhas))
            }
            _ => {
                let n = if shift && letra == 'b' {
                    9
                } else if let Some(n) = "vhpctnlab_e".find(letra) {
                    n
                } else {
                    return false;
                };
                self.fazer(|s| {
                    s.cortar(true)?;
                    s.trocar(n);
                    Ok(())
                });
            }
        }
        true
    }
}
