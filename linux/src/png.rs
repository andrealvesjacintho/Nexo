//! Exportação por faixas. A thread recebe apenas uma cópia imutável do quadro, sem widgets.
use super::*;
use arquivos::Destino;
use std::{
    io::Write,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    time::Instant,
};

#[derive(Copy, Clone)]
struct Saida {
    a: Point,
    w: usize,
    h: usize,
    z: f64,
}
impl Saida {
    fn medir(a: Point, b: Point, divisor: u8) -> Self {
        let z = 2. / divisor as f64;
        Self {
            a: a - p(24., 24.),
            w: ((b.x - a.x + 48.) * z).ceil() as usize,
            h: ((b.y - a.y + 48.) * z).ceil() as usize,
            z,
        }
    }
    fn previsao(self) -> String {
        format!(
            "{} × {} px     ≈ {:.1} MB",
            self.w,
            self.h,
            self.w as f64 * self.h as f64 * 0.7 / 1e6
        )
    }
}
fn gravar(
    s: Saida,
    board: Board,
    midia: Assets,
    fundo: Ink,
    dest: Destino,
    cancelado: Arc<AtomicBool>,
    linhas: Arc<AtomicUsize>,
) -> Result<()> {
    use gtk::cairo::{Context, Format, ImageSurface};
    ensure!(
        s.w <= i32::MAX as usize && s.h <= i32::MAX as usize && s.w > 0 && s.h > 0,
        "{} ultrapassa o limite do PNG. Escolha uma resolução menor.",
        s.previsao()
    );
    let pasta = dest.caminho.parent().context("Pasta inválida")?;
    let mut arquivo = tempfile::NamedTempFile::new_in(pasta)?;
    let cache = arte::Cache::default();
    let altura = (48 * 1024 * 1024 / (s.w * 3)).clamp(1, 2048);
    let mut dados = Vec::new();
    let bytes = altura.min(s.h) * s.w * 3;
    dados
        .try_reserve_exact(bytes)
        .context("Sem memória para a faixa. Escolha uma resolução menor.")?;
    dados.resize(bytes, 0u8);
    {
        let mut codificador = ::png::Encoder::new(arquivo.as_file_mut(), s.w as u32, s.h as u32);
        codificador.set_color(::png::ColorType::Rgb);
        codificador.set_depth(::png::BitDepth::Eight);
        codificador.set_compression(::png::Compression::Fast);
        let mut w = codificador.write_header()?;
        {
            let mut fluxo = w.stream_writer_with_size(256 * 1024)?;
            for y in (0..s.h).step_by(altura) {
                let h = altura.min(s.h - y);
                for x in (0..s.w).step_by(4032) {
                    ensure!(!cancelado.load(Relaxed), "Exportação cancelada.");
                    let largura = (s.w - x).min(4032);
                    let tam = p((largura + 64) as f64, (h + 64) as f64);
                    let mut superficie =
                        ImageSurface::create(Format::Rgb24, tam.x as i32, tam.y as i32)?;
                    {
                        let c = Context::new(&superficie)?;
                        let cam = Camera {
                            center: s.a + (p(x as f64 - 32., y as f64 - 32.) + tam / 2.) / s.z,
                            zoom: s.z,
                        };
                        arte::pintar(&c, &board, &midia, &cache, cam, tam, fundo, None, true);
                        c.status()?;
                    }
                    let stride = superficie.stride() as usize;
                    let origem = superficie
                        .data()
                        .map_err(|_| anyhow::anyhow!("Falha na leitura da imagem."))?;
                    for linha in 0..h {
                        let ini = (linha + 32) * stride + 128;
                        let mut pos = (linha * s.w + x) * 3;
                        for bgra in origem[ini..ini + largura * 4].chunks_exact(4) {
                            dados[pos..pos + 3].copy_from_slice(&[bgra[2], bgra[1], bgra[0]]);
                            pos += 3;
                        }
                    }
                }
                fluxo.write_all(&dados[..h * s.w * 3])?;
                linhas.store(y + h, Relaxed);
            }
            fluxo.finish()?;
        }
        w.finish()?;
    }
    ensure!(!cancelado.load(Relaxed), "Exportação cancelada.");
    arquivo.as_file().sync_all()?;
    arquivo
        .persist_noclobber(&dest.caminho)
        .map_err(|e| e.error)?;
    dest.publicar()
}
impl Ui {
    pub fn exportar_png(self: &Rc<Self>) {
        let estado = self.sessao.borrow();
        let Some(s) = estado.as_ref() else { return };
        let Some((a, z)) = arte::limites(s.b(), None) else {
            return;
        };
        let sugestao = format!("{}.png", nome(&s.caminho));
        let (w, b) = dialogo(&self.win, "Exportar imagem em PNG", 422);
        for k in 1..=4 {
            let r = Saida::medir(a, z, k);
            let win = w.downgrade();
            let title = if k == 1 {
                "Inteira".into()
            } else {
                format!("1/{k}")
            };
            let nome = sugestao.clone();
            b.append(&botao(
                &format!("{title}     {}", r.previsao()),
                agir!(self, |u| {
                    if let Some(d) = win.upgrade() {
                        d.close()
                    }
                    u.escolher("Exportar imagem", Some(&nome), &["png"], move |u, dest| {
                        let estado = u.sessao.borrow();
                        let s = estado.as_ref().context("Abra um quadro.")?;
                        let fundo = u.pref.borrow().fundo(&s.caminho);
                        let destino = Destino::criar(dest)?;
                        let (progresso, painel) = dialogo(&u.win, "Exportando imagem", 406);
                        let t = legenda(&r.previsao());
                        painel.append(&t);
                        let medidor = gtk::ProgressBar::new();
                        painel.append(&medidor);
                        let detalhe = legenda("Preparando imagem…");
                        painel.append(&detalhe);
                        painel.append(&fechar(&progresso, "Cancelar"));
                        progresso.present();
                        let (tx, rx) = std::sync::mpsc::channel();
                        let cancelar = Arc::new(AtomicBool::new(false));
                        let c = cancelar.clone();
                        progresso.connect_close_request(move |_| {
                            c.store(true, Relaxed);
                            glib::Propagation::Proceed
                        });
                        let copia = s.b().clone();
                        let ativos = s.recursos.clone();
                        let linhas = Arc::new(AtomicUsize::new(0));
                        let l = linhas.clone();
                        let c = cancelar.clone();
                        let inicio = Instant::now();
                        std::thread::spawn(move || {
                            let _ = tx.send(gravar(r, copia, ativos, fundo, destino, c, l));
                        });
                        let fraco = Rc::downgrade(u);
                        glib::timeout_add_local(Duration::from_millis(105), move || {
                            let Some(u) = fraco.upgrade() else {
                                return glib::ControlFlow::Break;
                            };
                            match rx.try_recv() {
                                Ok(Ok(())) => u.avisar(17, "Imagem exportada."),
                                Ok(Err(e)) => {
                                    if !cancelar.load(Relaxed) {
                                        u.erro(e)
                                    }
                                }
                                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                    u.avisar(16, "Exportação interrompida.")
                                }
                                _ => {
                                    let t = inicio.elapsed().as_secs_f64();
                                    let f = linhas.load(Relaxed) as f64 / r.h as f64;
                                    medidor.set_fraction(f);
                                    detalhe.set_text(&if f > 0. {
                                        format!(
                                            "{:.0}%   ·   {t:.1} s   ·   Faltam cerca de {:.0} s",
                                            100. * f,
                                            t * (1. / f - 1.)
                                        )
                                    } else {
                                        format!("Preparando imagem   ·   {t:.1} s")
                                    });
                                    return glib::ControlFlow::Continue;
                                }
                            }
                            progresso.close();
                            glib::ControlFlow::Break
                        });
                        Ok(())
                    });
                }),
            ));
        }
        b.append(&fechar(&w, "Cancelar"));
        w.present();
    }
}
