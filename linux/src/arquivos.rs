//! Seletores nativos, portal de arquivos do Flatpak e intercâmbio com outros aplicativos.
use super::*;
use quadros::{caminho, livre};
use std::{fs, io::Write, sync::atomic::Ordering};
use storage::backup::{self, Action, Choice, Progress};

const MIME: &str = "application/x-nexo-selection";
const FORMATOS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif"];
pub struct Destino {
    final_: PathBuf,
    pub caminho: PathBuf,
    pasta: Option<tempfile::TempDir>,
}
impl Destino {
    // O portal pode autorizar somente o nome escolhido, sem permissão para criar arquivos vizinhos.
    pub fn criar(dest: PathBuf) -> Result<Self> {
        ensure!(!dest.try_exists()?, "Já existe um arquivo com este nome.");
        let portal = dest.starts_with(glib::user_runtime_dir().join("doc"));
        let pasta = if portal {
            Some(tempfile::tempdir_in(biblioteca())?)
        } else {
            None
        };
        let caminho = if let Some(d) = &pasta {
            d.path().join(dest.file_name().context("Nome inválido.")?)
        } else {
            dest.clone()
        };
        Ok(Self {
            final_: dest,
            caminho,
            pasta,
        })
    }
    pub fn publicar(self) -> Result<()> {
        if self.pasta.is_some() {
            let mut a = fs::File::open(&self.caminho)?;
            let mut b = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&self.final_)?;
            if let Err(e) = std::io::copy(&mut a, &mut b)
                .and_then(|_| b.flush())
                .and_then(|_| b.sync_all())
            {
                drop(b);
                let _ = fs::remove_file(&self.final_);
                return Err(e.into());
            }
        }
        Ok(())
    }
}
fn extensao(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
fn destino(s: &Sessao) -> Point {
    let q = s.cursor;
    if q.x >= 0. && q.y >= 0. && q.x < s.vista.x && q.y < s.vista.y {
        s.mundo(q)
    } else {
        s.camera.center
    }
}
enum Conteudo {
    Interno(Fragment),
    Foto(Vec<u8>),
    Texto(String),
    Lista(Vec<PathBuf>),
}
async fn ler(c: gdk::Clipboard) -> Result<Conteudo> {
    let f = c.formats();
    if f.contain_mime_type(MIME) {
        let (stream, _) = c.read_future(&[MIME], glib::Priority::DEFAULT).await?;
        let mut bytes = vec![];
        loop {
            let bloco = stream
                .read_bytes_future(1024 * 1024, glib::Priority::DEFAULT)
                .await?;
            if bloco.is_empty() {
                break;
            }
            bytes.try_reserve(bloco.len())?;
            bytes.extend_from_slice(&bloco);
        }
        return Ok(Conteudo::Interno(Fragment::decode(&bytes)?));
    }
    if f.contains_type(gdk::FileList::static_type()) || f.contain_mime_type("text/uri-list") {
        if let Ok(v) = c
            .read_value_future(gdk::FileList::static_type(), glib::Priority::DEFAULT)
            .await
            && let Ok(files) = v.get::<gdk::FileList>()
        {
            let paths: Vec<_> = files.files().iter().filter_map(gio::File::path).collect();
            if !paths.is_empty() {
                return Ok(Conteudo::Lista(paths));
            }
        }
    }
    if let Ok(Some(t)) = c.read_texture_future().await {
        return Ok(Conteudo::Foto(t.save_to_png_bytes().to_vec()));
    }
    if let Some(s) = c.read_text_future().await? {
        return Ok(Conteudo::Texto(s.to_string()));
    }
    bail!("Sem imagem, texto ou elementos para colar.")
}
impl Ui {
    pub fn escolher(
        self: &Rc<Self>,
        titulo: &str,
        arquivo: Option<&str>,
        ext: &[&str],
        acao: impl Fn(&Rc<Self>, PathBuf) -> Result<()> + 'static,
    ) {
        use gtk::FileChooserAction::{Open, Save};
        let save = arquivo.is_some();
        let w = gtk::FileChooserNative::new(
            Some(titulo),
            Some(&self.win),
            if save { Save } else { Open },
            Some(if save { "Salvar" } else { "Abrir" }),
            Some("Cancelar"),
        );
        if let Some(s) = arquivo {
            w.set_current_name(s)
        }
        let filtro = gtk::FileFilter::new();
        for e in ext {
            filtro.add_suffix(e)
        }
        filtro.set_name(Some(&ext.join(", ")));
        w.add_filter(&filtro);
        let ext = ext.first().copied().unwrap_or("").to_owned();
        let fraco = Rc::downgrade(self);
        // A janela nativa só é destruída após a resposta do seletor ou do portal.
        let controle = Rc::new(RefCell::new(Some(w.clone())));
        w.connect_response(move |janela, r| {
            if let Some(u) = fraco.upgrade()
                && r == gtk::ResponseType::Accept
            {
                if let Some(mut path) = janela.file().and_then(|x| x.path()) {
                    if save && path.extension().is_none() {
                        path.set_extension(&ext);
                    }
                    u.resultado(acao(&u, path));
                } else {
                    u.avisar(16, "Escolha um arquivo local acessível.")
                }
            }
            janela.destroy();
            controle.take();
        });
        w.show()
    }
    pub fn copiar(self: &Rc<Self>, cortar: bool) -> Result<()> {
        let estado = self.sessao.borrow();
        let Some(s) = estado.as_ref() else {
            return Ok(());
        };
        if s.ids.is_empty() {
            return Ok(());
        }
        let bytes = s.fragmento()?.encode()?;
        let mut formatos = vec![gdk::ContentProvider::for_bytes(
            MIME,
            &glib::Bytes::from_owned(bytes),
        )];
        if let Some(i) = s.unica() {
            if let Some(bytes) = s.recursos.get(&i.asset) {
                let pix = arte::imagem(bytes, i32::MAX)?;
                let c = i.crop.unwrap_or_default();
                let w = pix.width() as f64;
                let h = pix.height() as f64;
                let x = ((c.a.x * w).floor() as i32).clamp(0, pix.width() - 1);
                let y = ((c.a.y * h).floor() as i32).clamp(0, pix.height() - 1);
                let img = pix.new_subpixbuf(
                    x,
                    y,
                    ((c.b.x * w).ceil() as i32 - x).clamp(1, pix.width() - x),
                    ((c.b.y * h).ceil() as i32 - y).clamp(1, pix.height() - y),
                );
                formatos.push(gdk::ContentProvider::for_value(
                    &gdk::Texture::for_pixbuf(&img).to_value(),
                ));
            } else if let Some(t) = &i.text {
                formatos.push(gdk::ContentProvider::for_value(&t.text.to_value()))
            }
        }
        self.area
            .clipboard()
            .set_content(Some(&gdk::ContentProvider::new_union(&formatos)))?;
        drop(estado);
        if cortar {
            self.fazer(|s| {
                s.pino_ativo = None;
                s.remover()
            })
        }
        Ok(())
    }
    pub fn colar(self: &Rc<Self>) {
        let (path, p) = {
            let a = self.sessao.borrow();
            let Some(s) = a.as_ref() else { return };
            (s.caminho.clone(), destino(s))
        };
        let c = self.area.clipboard();
        let fraco = Rc::downgrade(self);
        glib::MainContext::default().spawn_local(async move {
            let conteudo = ler(c).await;
            let Some(u) = fraco.upgrade().filter(|u| {
                u.sessao
                    .borrow()
                    .as_ref()
                    .is_some_and(|s| s.caminho == path)
            }) else {
                return;
            };
            match conteudo {
                Ok(Conteudo::Interno(f)) => u.fazer(|s| s.colar(f, Some(p))),
                Ok(Conteudo::Foto(bytes)) => u.fazer(|s| s.inserir_imagem(bytes, p)),
                Ok(Conteudo::Texto(t)) => u.fazer(|s| {
                    s.inserir_texto(&t, p, super::p(420., 200.), false)
                        .map(|_| ())
                }),
                Ok(Conteudo::Lista(arquivos)) => u.arquivos(arquivos),
                Err(e) => u.erro(e),
            }
        });
    }
    pub fn importar_imagem(self: &Rc<Self>) {
        self.escolher("Adicionar imagem", None, FORMATOS, |u, p| {
            u.arquivos(vec![p]);
            Ok(())
        })
    }
    pub fn arquivos(self: &Rc<Self>, arquivos: Vec<PathBuf>) {
        if arquivos.is_empty() {
            return;
        }
        let mut fotos = vec![];
        let mut pacotes = vec![];
        for arquivo in arquivos {
            let ext = extensao(&arquivo);
            if matches!(&*ext, "nexo" | "zip") {
                pacotes.push(arquivo)
            } else if FORMATOS.contains(&ext.as_str()) {
                fotos.push(arquivo)
            } else {
                self.avisar(
                    16,
                    "Escolha uma imagem, um arquivo .nexo ou um backup .zip.",
                )
            }
        }
        if !fotos.is_empty() {
            if self.sessao.borrow().is_none() {
                match caminho(&livre("Quadro")).and_then(Sessao::abrir) {
                    Ok(s) => self.entrar(s),
                    Err(e) => {
                        self.erro(e);
                        return;
                    }
                }
            }
            let (path, centro) = {
                let a = self.sessao.borrow();
                let Some(s) = a.as_ref() else { return };
                (s.caminho.clone(), destino(s))
            };
            self.avisar(10, "Carregando imagens");
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            std::thread::spawn(move || {
                for (j, f) in fotos.into_iter().enumerate() {
                    let r = fs::read(f)
                        .map_err(anyhow::Error::from)
                        .and_then(|d| Ok((arte::dimensoes(&d)?, d)));
                    if tx.send((j, r)).is_err() {
                        return;
                    }
                }
            });
            let fraco = Rc::downgrade(self);
            let serial = self.seq.get();
            glib::timeout_add_local(Duration::from_millis(12), move || {
                let Some(u) = fraco.upgrade().filter(|u| {
                    u.sessao
                        .borrow()
                        .as_ref()
                        .is_some_and(|s| s.caminho == path)
                }) else {
                    return glib::ControlFlow::Break;
                };
                match rx.try_recv() {
                    Ok((i, Ok((tam, d)))) => {
                        u.fazer(|s| s.imagem_medida(d, centro + super::p(26., 26.) * i as f64, tam))
                    }
                    Ok((_, Err(e))) => u.erro(e),
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        if serial == u.seq.get() {
                            u.aviso.set_reveal_child(false)
                        }
                        return glib::ControlFlow::Break;
                    }
                    _ => {}
                }
                glib::ControlFlow::Continue
            });
        }
        if pacotes.is_empty() {
            return;
        }
        if self.sessao.borrow().is_some() {
            confirmar(
                &self.win,
                "Importar arquivos",
                "Salvar o quadro atual e voltar à biblioteca para importar?",
                "Importar",
                agir!(self, |u| {
                    u.voltar();
                    if u.sessao.borrow().is_none() {
                        u.arquivos(pacotes.clone())
                    }
                }),
            );
            return;
        }
        if pacotes.len() == 1
            && pacotes[0].parent() == Some(biblioteca().as_path())
            && extensao(&pacotes[0]) == "nexo"
            && backup::original(&pacotes[0]).is_none()
        {
            self.abrir(pacotes.remove(0));
            return;
        }
        let livre = self.fila.borrow().is_empty();
        self.fila.borrow_mut().extend(pacotes);
        if livre {
            self.proximo()
        }
    }
    fn proximo(self: &Rc<Self>) {
        let Some(p) = self.fila.borrow().front().cloned() else {
            self.inicio();
            return;
        };
        self.painel.set_sensitive(false);
        self.avisar(10, "Conferindo arquivo");
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(backup::inspect(&p, &biblioteca(), &Progress::default()));
        });
        let fraco = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(48), move || {
            let Some(u) = fraco.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let r = match rx.try_recv() {
                Ok(r) => r,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    Err(anyhow::anyhow!("Importação interrompida."))
                }
                _ => return glib::ControlFlow::Continue,
            };
            u.painel.set_sensitive(true);
            match r {
                Ok(pacote) => u.resolver(pacote, None),
                Err(e) => {
                    u.fila.borrow_mut().pop_front();
                    u.proximo();
                    u.erro(e);
                }
            }
            glib::ControlFlow::Break
        });
    }
    fn resolver(self: &Rc<Self>, mut pacote: backup::Import, mut escolha: Option<Choice>) {
        while let Some((quadro, existe)) = pacote.current(&biblioteca()) {
            if existe && escolha.is_none() {
                let (w, b) = dialogo(&self.win, "Quadro já existente", 405);
                b.append(&legenda(&quadro));
                let atual = Rc::new(RefCell::new(Some(pacote)));
                for (n, txt) in [
                    "Manter o local",
                    "Substituir e guardar cópia local",
                    "Manter ambos",
                    "Ignorar",
                ]
                .iter()
                .enumerate()
                {
                    let d = w.downgrade();
                    let dados = atual.clone();
                    b.append(&botao(
                        txt,
                        agir!(self, |u| {
                            if let Some(a) = dados.take() {
                                if let Some(w) = d.upgrade() {
                                    w.close()
                                }
                                let c = match n {
                                    0 => Choice::Keep,
                                    1 => Choice::Replace,
                                    2 => Choice::Both,
                                    _ => Choice::Skip,
                                };
                                u.resolver(a, Some(c));
                            }
                        }),
                    ));
                }
                let fraco = Rc::downgrade(self);
                w.connect_close_request(move |_| {
                    if let Some(a) = atual.take()
                        && let Some(u) = fraco.upgrade()
                    {
                        u.fila.borrow_mut().clear();
                        u.fundos(a);
                        u.inicio();
                    }
                    glib::Propagation::Proceed
                });
                w.present();
                return;
            }
            if let Err(e) = pacote.apply(&biblioteca(), escolha.take().unwrap_or(Choice::Keep)) {
                self.fila.borrow_mut().clear();
                self.fundos(pacote);
                self.inicio();
                self.erro(e);
                return;
            }
        }
        let n = pacote.applied;
        self.fundos(pacote);
        self.fila.borrow_mut().pop_front();
        self.proximo();
        if n > 0 {
            self.avisar(36, "Importação concluída.")
        }
    }
    fn fundos(&self, pacote: backup::Import) {
        self.prefere(|cfg| {
            for (p, f) in pacote.fundos {
                cfg.cores.insert(nome(&p), f);
            }
        });
    }
    fn exportar_backup(self: &Rc<Self>) {
        self.escolher(
            "Exportar backup local",
            Some("Nexo-backup.zip"),
            &["zip"],
            |u, dest| {
                let dest = Destino::criar(dest)?;
                let cores = u.pref.borrow().cores.clone();
                let progresso = Arc::new(Progress::default());
                let p = progresso.clone();
                let (w, b) = dialogo(&u.win, "Exportar backup local", 360);
                let barra = gtk::ProgressBar::new();
                b.append(&barra);
                b.append(&fechar(&w, "Cancelar"));
                let cancela = progresso.clone();
                w.connect_close_request(move |_| {
                    cancela.cancel.store(true, Ordering::Relaxed);
                    glib::Propagation::Proceed
                });
                w.present();
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let r = backup::exportar_cores(&biblioteca(), &dest.caminho, &p, |x| {
                        cores.get(&nome(x)).copied()
                    })
                    .and_then(|_| dest.publicar());
                    let _ = tx.send(r);
                });
                let fraco = Rc::downgrade(u);
                glib::timeout_add_local(Duration::from_millis(75), move || {
                    let Some(u) = fraco.upgrade() else {
                        return glib::ControlFlow::Break;
                    };
                    barra.set_fraction(
                        (progresso.done.load(Ordering::Relaxed) as f64
                            / progresso.total.load(Ordering::Relaxed).max(1) as f64)
                            .min(1.),
                    );
                    match rx.try_recv() {
                        Ok(Ok(())) => u.avisar(17, "Backup exportado."),
                        Ok(Err(e)) => {
                            if !progresso.cancel.load(Ordering::Relaxed) {
                                u.erro(e)
                            }
                        }
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            u.avisar(16, "O backup foi interrompido.")
                        }
                        _ => return glib::ControlFlow::Continue,
                    }
                    w.close();
                    glib::ControlFlow::Break
                });
                Ok(())
            },
        )
    }
    pub fn backup(self: &Rc<Self>) {
        let (w, b) = dialogo(&self.win, "Backup local", 488);
        w.set_default_height(385);
        let r = linha(10);
        r.set_homogeneous(true);
        for (n, t) in ["Exportar backup", "Importar arquivo"].iter().enumerate() {
            let d = w.downgrade();
            r.append(&botao(
                t,
                agir!(self, |u| {
                    if let Some(w) = d.upgrade() {
                        w.close()
                    }
                    if n == 0 {
                        u.exportar_backup()
                    } else {
                        u.escolher(
                            "Importar backup ou quadro",
                            None,
                            &["zip", "nexo"],
                            |u, p| {
                                u.arquivos(vec![p]);
                                Ok(())
                            },
                        )
                    }
                }),
            ));
        }
        b.append(&r);
        separar(&b);
        let t = legenda("Cópias automáticas");
        t.add_css_class("titulo");
        b.append(&t);
        let lista = coluna(6);
        b.append(&rolar(&lista));
        let copias = match backup::copies(&biblioteca()) {
            Ok(v) => v,
            Err(e) => {
                self.erro(e);
                return;
            }
        };
        if copias.is_empty() {
            lista.append(&legenda("Nenhuma cópia disponível."))
        }
        for c in copias {
            let l = linha(5);
            l.add_css_class("flutua");
            let nome = coluna(3);
            let titulo = legenda(&c.board);
            titulo.set_max_width_chars(21);
            nome.append(&titulo);
            let d = legenda(&c.details);
            d.add_css_class("legenda");
            nome.append(&d);
            l.append(&nome);
            l.append(&esticar());
            let c = Rc::new(c);
            for (n, (id, dica)) in [
                (19, "Importar como novo"),
                (27, "Substituir e guardar cópia local"),
                (16, "Excluir cópia"),
            ]
            .into_iter()
            .enumerate()
            {
                let d = w.downgrade();
                let copia = c.clone();
                l.append(&self.icone(
                    id,
                    dica,
                    agir!(self, |u| {
                        if let Some(dlg) = d.upgrade() {
                            let d = d.clone();
                            let c = copia.clone();
                            let acao = agir!(&u, |u| {
                                let op = match n {
                                    0 => Action::New,
                                    1 => Action::Replace,
                                    _ => Action::Delete,
                                };
                                let r = backup::restore(&biblioteca(), &c, op);
                                if let Some(d) = d.upgrade() {
                                    d.close()
                                }
                                u.inicio();
                                if let Err(e) = r {
                                    u.erro(e)
                                } else {
                                    u.avisar(36, "Operação concluída.");
                                    u.backup();
                                }
                            });
                            if n == 0 {
                                acao()
                            } else {
                                confirmar(
                                    &dlg,
                                    dica,
                                    &format!("{dica} de “{}”?", copia.board),
                                    "Confirmar",
                                    acao,
                                )
                            }
                        }
                    }),
                ))
            }
            lista.append(&l)
        }
        b.append(&fechar(&w, "Fechar"));
        w.present();
    }
}
