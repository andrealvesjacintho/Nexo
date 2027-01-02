//! Exportação PNG local. Direct2D desenha com sangria e WIC recebe faixas em ordem.
use super::*;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    mpsc::Receiver,
};
use windows::{
    Win32::{
        Foundation::GENERIC_WRITE,
        Graphics::{
            Direct2D::{Common::*, *},
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Imaging::*,
        },
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::{Com::*, SystemInformation::*},
    },
    core::HSTRING,
};
const SCALE: f64 = 2.;
const EDGE: u32 = 24;
const BLEED: u32 = 32;
const TILE: u32 = 4096 - 2 * BLEED;
const MB: u64 = 1 << 20;
#[derive(Default)]
struct Progress {
    stop: AtomicBool,
    done: AtomicU32,
}
impl Progress {
    fn check(&self) -> Result<()> {
        anyhow::ensure!(!self.stop.load(Relaxed), "Exportação cancelada.");
        Ok(())
    }
}
#[derive(Clone, Copy)]
struct Plan {
    origin: Point,
    z: f64,
    w: u32,
    h: u32,
}
impl Plan {
    // A margem de saída é fixa nas quatro qualidades.
    fn new((lo, hi): (Point, Point), level: usize) -> Self {
        let z = SCALE / (level + 1) as f64;
        let dim = |v: f64| (v * z).ceil() as u32;
        Self {
            origin: lo - Point::new(EDGE as _, EDGE as _) / z,
            z,
            w: dim(hi.x - lo.x).saturating_add(2 * EDGE),
            h: dim(hi.y - lo.y).saturating_add(2 * EDGE),
        }
    }
    fn rows(self, tile: u32) -> u32 {
        tile.min(self.h)
            .min((64 * MB / (4 * self.w as u64)).max(1) as u32)
    }
    fn pixels(self) -> u64 {
        self.w as u64 * self.h as u64
    }
    // Estimativa para a interface. A reserva de disco considera PNG sem compressão útil.
    fn estimate(self) -> f64 {
        self.pixels() as f64 * 0.7 / MB as f64
    }
    fn validate(self, dir: &Path, images: u64) -> Result<()> {
        anyhow::ensure!(
            self.w <= i32::MAX as u32 / 4 && self.h <= i32::MAX as u32,
            "{} × {} px excede o limite PNG/WIC de linha ({} px) ou altura ({} px).",
            self.w,
            self.h,
            i32::MAX / 4,
            i32::MAX
        );
        unsafe {
            let mut ram = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as _,
                ..Default::default()
            };
            GlobalMemoryStatusEx(&mut ram)?;
            let need = (self.w as u64 * (self.rows(TILE) as u64 * 4 + 24) + 192 * MB)
                .saturating_add(images);
            anyhow::ensure!(
                ram.ullAvailPhys >= need,
                "RAM: {} MiB necessários, {} livres.",
                need / MB,
                ram.ullAvailPhys / MB
            );
            let mut free = 0;
            GetDiskFreeSpaceExW(&HSTRING::from(dir.as_os_str()), Some(&mut free), None, None)?;
            let disk = self.pixels().saturating_mul(5).saturating_add(MB);
            anyhow::ensure!(
                free >= disk,
                "Disco: {} MiB de reserva, {} livres.",
                disk / MB,
                free / MB
            );
        }
        Ok(())
    }
}
// Mede o maior uso de cada original, inclusive quando a mesma mídia é recortada várias vezes.
fn source_sizes(
    board: &Board,
    assets: &Assets,
    zoom: f64,
    limit: u32,
) -> Result<(HashMap<Id, u32>, u64)> {
    let mut sizes = HashMap::<Id, u32>::new();
    for i in &board.images {
        if i.asset == 0 {
            continue;
        }
        let full = i.full_photo().half * 2.;
        let desired = (full.x.max(full.y) * zoom).ceil().max(1.) as u32;
        let side = sizes.entry(i.asset).or_default();
        *side = (*side).max(desired);
    }
    let mut total = 0u64;
    let mut peak = 0;
    unsafe {
        let f: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        for (id, side) in &mut sizes {
            let bytes = assets
                .get(id)
                .ok_or_else(|| anyhow::anyhow!("Imagem ausente."))?;
            let stream = f.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder =
                f.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnLoad)?;
            let mut w = 0;
            let mut h = 0;
            decoder.GetFrame(0)?.GetSize(&mut w, &mut h)?;
            // Usa a resolução original sempre que cabe no dispositivo.
            let original = w.max(h);
            let needed = original.min(*side);
            anyhow::ensure!(
                needed <= limit,
                "PNG/WIC: imagem pede {needed} px, limite de {limit} px."
            );
            *side = original.min(limit);
            let size = (w as u64).min(*side as u64) * (h as u64).min(*side as u64) * 4;
            total = total.saturating_add(size);
            peak = peak.max(size);
        }
    }
    Ok((sizes, total.saturating_add(peak)))
}
// O dispositivo e as texturas pertencem exclusivamente à thread de exportação.
fn render(
    board: Board,
    assets: Assets,
    plan: Plan,
    path: &Path,
    tile: u32,
    progress: &Progress,
) -> Result<()> {
    let dir = path.parent().unwrap();
    progress.check()?;
    let rows = plan.rows(tile);
    let cols = tile.min(plan.w);
    let (w, h) = (cols + 2 * BLEED, rows + 2 * BLEED);
    let graphics = Graphics::new(Default::default(), w, h)?;
    let (sizes, images) = source_sizes(&board, &assets, plan.z, unsafe {
        graphics.context.GetMaximumBitmapSize()
    })?;
    plan.validate(dir, images)?;
    let mut app = App::renderer(graphics, dir.to_owned(), true)?;
    app.settings.grid = false;
    app.settings.physics = false;
    app.path = path.to_owned();
    app.cursor = Point::new(-1e20, -1e20);
    app.editor.board = board;
    app.camera.zoom = plan.z;
    let g = &app.graphics;
    let ctx = &g.context;
    for i in &app.editor.board.images {
        progress.check()?;
        if i.asset != 0 && !app.bitmaps.contains_key(&i.asset) {
            let bytes = assets
                .get(&i.asset)
                .ok_or_else(|| anyhow::anyhow!("Imagem ausente."))?;
            let px = crate::media::decode(bytes, sizes[&i.asset])?;
            app.bitmaps.insert(i.asset, g.upload(&px)?);
        }
    }
    let tmp = tempfile::Builder::new()
        .prefix(".nexo-")
        .tempfile_in(dir)?
        .into_temp_path();
    let stride = plan.w as usize * 4;
    let len = stride * rows as usize;
    let mut band = Vec::<u8>::new();
    band.try_reserve_exact(len)?;
    band.resize(len, 0);
    unsafe {
        let props = |flags| D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.,
            dpiY: 96.,
            bitmapOptions: flags,
            ..Default::default()
        };
        let size = D2D_SIZE_U {
            width: w,
            height: h,
        };
        let target = ctx.CreateBitmap(
            size,
            None,
            0,
            &props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW),
        )?;
        let cpu = ctx.CreateBitmap(
            size,
            None,
            0,
            &props(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW),
        )?;
        ctx.SetTarget(&target);
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromFilename(&HSTRING::from(tmp.as_os_str()), GENERIC_WRITE.0)?;
        let encoder = factory.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        encoder.Initialize(&stream, WICBitmapEncoderNoCache)?;
        let mut out = None;
        encoder.CreateNewFrame(&mut out, std::ptr::null_mut())?;
        let out = out.unwrap();
        out.Initialize(None)?;
        out.SetSize(plan.w, plan.h)?;
        let mut fmt = GUID_WICPixelFormat32bppBGRA;
        out.SetPixelFormat(&mut fmt)?;
        anyhow::ensure!(
            fmt == GUID_WICPixelFormat32bppBGRA,
            "Formato de cor PNG indisponível."
        );
        for y in (0..plan.h).step_by(rows as usize) {
            let height = rows.min(plan.h - y);
            for x in (0..plan.w).step_by(cols as usize) {
                progress.check()?;
                app.camera.center = plan.origin
                    + Point::new(x as f64 + cols as f64 / 2., y as f64 + rows as f64 / 2.) / plan.z;
                app.draw();
                ctx.EndDraw(None, None)?;
                cpu.CopyFromBitmap(None, &target, None)?;
                let map = cpu.Map(D2D1_MAP_OPTIONS_READ)?;
                // O passo de linha do Direct2D inclui alinhamento. Copiar apenas a área útil.
                let count = cols.min(plan.w - x) as usize * 4;
                for j in 0..height as usize {
                    let src = map
                        .bits
                        .add((j + BLEED as usize) * map.pitch as usize + BLEED as usize * 4);
                    let dst = band.as_mut_ptr().add(j * stride + x as usize * 4);
                    std::ptr::copy_nonoverlapping(src, dst, count);
                }
                cpu.Unmap()?;
            }
            progress.check()?;
            out.WritePixels(height, stride as u32, &band[..height as usize * stride])?;
            progress.done.store(y + height, Relaxed);
        }
        out.Commit()?;
        encoder.Commit()?;
    }
    progress.check()?;
    // Preserva também arquivos criados durante a exportação.
    tmp.persist_noclobber(path)?;
    Ok(())
}

// Estado transitório da interface. O gravador trabalha sobre uma cópia do quadro.
struct Job {
    rx: Receiver<Result<()>>,
    start: Instant,
    progress: Arc<Progress>,
    height: u32,
}
#[derive(Default)]
pub(super) struct Panel {
    pub(super) open: bool,
    level: usize,
    choose: bool,
    job: Option<Job>,
    warning: String,
    quit: bool,
}
impl App {
    pub(super) fn show_png(&mut self) {
        self.menu = false;
        if !self.board().images.is_empty() {
            self.png = Panel {
                open: true,
                ..Default::default()
            };
        }
    }
    pub(super) fn png_box(&self) -> BoxF {
        let v = self.view();
        rect(
            (v.x as f32 - 424.) / 2.,
            (v.y as f32 - 322.) / 2.,
            424.,
            322.,
        )
    }
    pub fn png_name(&mut self) -> Option<String> {
        std::mem::take(&mut self.png.choose).then(|| {
            format!(
                "{}.png",
                self.path.file_stem().unwrap_or_default().to_string_lossy()
            )
        })
    }
    pub fn start_png(&mut self, path: Result<Option<PathBuf>>) {
        let path = match path {
            Ok(Some(p)) => p,
            Ok(None) => return,
            Err(err) => {
                self.png.warning = if err.to_string() == crate::storage::EXISTING_FILE {
                    crate::storage::EXISTING_FILE.into()
                } else {
                    "Não foi possível abrir o destino.".into()
                };
                self.error(self.png.warning.clone());
                return;
            }
        };
        let Some(bounds) = content_bounds(self.board(), None, None) else {
            return;
        };
        let plan = Plan::new(bounds, self.png.level);
        let board = self.board().clone();
        let assets = self.assets.clone();
        let progress = Arc::new(Progress::default());
        let token = progress.clone();
        let rx = crate::media::spawn(move || render(board, assets, plan, &path, TILE, &token));
        self.png.job = Some(Job {
            rx,
            progress,
            height: plan.h,
            start: Instant::now(),
        });
    }
    pub(super) fn cancel_png(&mut self, quit: bool) {
        if let Some(job) = &self.png.job {
            job.progress.stop.store(true, Relaxed);
            self.png.quit |= quit;
        } else {
            self.png = Panel::default();
        }
    }
    pub(super) fn exporting(&self) -> bool {
        self.png.job.is_some()
    }
    pub(super) fn poll_png(&mut self) -> bool {
        let Some(job) = self.png.job.as_ref() else {
            return false;
        };
        let result = match job.rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return true,
            Err(_) => Err(anyhow::anyhow!("Exportação interrompida.")),
        };
        let stop = job.progress.stop.load(Relaxed);
        let quit = self.png.quit;
        self.png.job = None;
        if let Err(e) = result
            && !stop
        {
            let msg = e.to_string();
            self.png.warning = if msg.starts_with("Disco:")
                || msg.starts_with("RAM:")
                || msg.contains("PNG/WIC")
            {
                msg
            } else {
                "Falha ao gravar. Confira espaço, nome e permissão.".into()
            };
            let mut aviso=self.png.warning.clone();
            if aviso.contains("MiB") || aviso.contains("PNG/WIC") {
                aviso.push_str(" Escolha uma qualidade menor.");
            }
            self.error(aviso);
        } else {
            if !stop {self.library.confirmed=Some(Instant::now());}
            self.png = Panel::default();
        }
        if quit {
            self.request_quit();
        }
        true
    }
    pub(super) fn png_click(&mut self, p: Point) {
        let r = self.png_box();
        let x = p.x - r.left as f64;
        let y = p.y - r.top as f64;
        if (372.0..416.).contains(&x) && (6.0..50.).contains(&y) {
            self.cancel_png(false);
            return;
        }
        if self.exporting() {
            return;
        }
        if (16.0..408.).contains(&x) && (60.0..236.).contains(&y) {
            self.png.level = ((y - 60.) / 44.) as usize;
            self.png.warning.clear();
        }
        if (350.0..408.).contains(&x) && (264.0..306.).contains(&y) {
            self.png.choose = true;
        }
    }
    // O painel não depende do zoom ou do deslocamento do quadro.
    pub(super) fn draw_png(&self) {
        let r = self.png_box();
        let g = &self.graphics;
        let (x, y) = (r.left, r.top);
        let label =
            |s: &str, a, b, w, f, c| self.theme.text(g, s, rect(x + a, y + b, w, 32.), f, c);
        let _anim=self.expandir(abertura::Painel::Exportar,r);
        g.panel(r, self.settings.grain);
        g.icon(x + 394., y + 28., 20, 0xffffff);
        label("Exportar imagem   /   PNG", 20., 12., 340., 1, 0xffffff);
        if let Some(job) = &self.png.job {
            let ratio = job.progress.done.load(Relaxed) as f64 / job.height as f64;
            let t = job.start.elapsed().as_secs_f64();
            let eta = if ratio == 0. {
                "calculando…".into()
            } else {
                format!("{:.0} s", t * (1. - ratio) / ratio)
            };
            let state = if job.progress.stop.load(Relaxed) {
                "Cancelando…"
            } else {
                "Exportando"
            };
            label(
                &format!("{state}   {:.0}%", 100. * ratio),
                22.,
                85.,
                380.,
                1,
                0xffffff,
            );
            g.round(rect(x + 22., y + 133., 380., 6.), 3., 0x353535, 0);
            g.round(
                rect(x + 22., y + 133., 380. * ratio as f32, 6.),
                3.,
                0xffffff,
                0,
            );
            label(
                &format!("Decorrido: {t:.1} s"),
                22.,
                161.,
                380.,
                0,
                0xdddddd,
            );
            label(
                &format!("Restante estimado: {eta}"),
                22.,
                197.,
                380.,
                0,
                0xdddddd,
            );
            return;
        }
        let Some(bounds) = content_bounds(self.board(), None, None) else {
            return;
        };
        for (n, title) in ["Inteira", "1/2", "1/3", "1/4"].iter().enumerate() {
            let plan = Plan::new(bounds, n);
            let top = 60. + n as f32 * 44.;
            let active = n == self.png.level;
            g.round(
                rect(x + 16., y + top, 392., 40.),
                7.,
                if active { 0x303030 } else { 0x181818 },
                if active { 0x888888 } else { 0x262626 },
            );
            label(title, 30., top + 4., 76., 1, 0xffffff);
            label(
                &format!("{} × {} px", plan.w, plan.h),
                110.,
                top + 4.,
                175.,
                0,
                0xeeeeee,
            );
            label(
                &format!("≈ {:.2} MiB", plan.estimate()),
                290.,
                top + 4.,
                116.,
                0,
                0xcccccc,
            );
        }
        g.round(rect(x + 350., y + 264., 58., 42.), 8., 0xf5f5f5, 0);
        g.icon(x + 379., y + 285., 22, 0x111111);
    }
}

// Quadro de ensaio sem acesso à biblioteca pessoal.
#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        model::{Crop, Drawing, Ink},
        rich::RichText,
    };
    pub(crate) fn sample() -> (Board, Assets) {
        let mut b = Board::default();
        let p = Point::new;
        let pic = b.add_image(p(45., 105.), p(140., 132.));
        let i = b.image_mut(pic).unwrap();
        i.rotation = -14.;
        i.crop = Some(Crop {
            a: p(0.08, 0.02),
            b: p(0.98, 0.94),
        });
        let mut assets = Assets::new();
        assets.insert(
            pic,
            Arc::new(include_bytes!("../../../recursos/nexo_pino.png").to_vec()),
        );
        let mut label = RichText::new("Mapa de pistas");
        label.runs[0].style.size = 32;
        let id = b.add_text(p(15., 0.), label);
        b.image_mut(id).unwrap().size = p(320., 64.);
        let mut note = RichText::new("Pista 01\n\nRevisar fotos");
        note.note = 1;
        note.background = Ink {
            rgb: 0xffed91,
            alpha: 1.,
        };
        note.runs[0].style.ink.rgb = 0x292524;
        let n = b.add_text(p(310., 90.), note);
        b.image_mut(n).unwrap().size = p(190., 154.);
        b.toggle_pin(pic);
        b.toggle_pin(n);
        b.connect(pic, n);
        b.cords[0].rope = true;
        let (pos, size, d) = Drawing::build(
            &[p(20., 62.), p(118., 57.), p(242., 62.)],
            Ink {
                rgb: 0xfa584a,
                alpha: 1.,
            },
            3.,
        );
        let id = b.add_image(pos, size);
        let i = b.image_mut(id).unwrap();
        i.asset = 0;
        i.drawing = Some(Arc::new(d));
        (b, assets)
    }
    #[test]
    fn png050() -> Result<()> {
        crate::media::spawn(|| {
            let mut b = Board::default();
            let a = Assets::new();
            let dir = tempfile::tempdir_in("target")?; // Quadro pequeno com dois textos e nota atravessando os blocos.

            let mut note = RichText::new("Nota de teste");
            note.note = 1;
            note.background = Ink {
                rgb: 0xffed91,
                alpha: 1.,
            };
            b.add_text(Point::new(80., 80.), note);
            b.add_text(Point::new(0., 0.), RichText::new("Exportação em blocos"));
            let plan = Plan::new(content_bounds(&b, None, None).unwrap(), 0);
            let export = |tile| -> Result<Vec<u8>> {
                let path = dir.path().join(format!("{tile}.png"));
                render(
                    b.clone(),
                    a.clone(),
                    plan,
                    &path,
                    tile,
                    &Progress::default(),
                )?;
                let bytes = std::fs::read(&path)?;
                let px = crate::media::decode(&bytes, 4096)?;
                assert_eq!((px.w, px.h), (plan.w, plan.h));
                assert!(px.bytes.chunks_exact(4).filter(|p| p[2] > 100).count() > 1000);
                Ok(px.bytes)
            };
            let x = export(TILE)?;
            assert!(export(TILE).is_err());
            let original = std::fs::read(dir.path().join(format!("{TILE}.png")))?;
            assert_eq!(crate::media::decode(&original, 4096)?.bytes, x);
            let y = export(128)?;
            let diff = x
                .chunks_exact(4)
                .zip(y.chunks_exact(4))
                .filter(|(a, b)| a != b)
                .count();
            assert_eq!(diff, 0);
            let cancel = Progress::default();
            cancel.stop.store(true, Relaxed);
            let dst = dir.path().join("cancelado.png");
            std::fs::write(&dst, b"anterior")?;
            assert!(render(b, a, plan, &dst, TILE, &cancel).is_err());
            assert_eq!(std::fs::read(&dst)?, b"anterior");
            Ok(())
        })
        .recv()?
    }

    // Compara a cena mista e registra variações do rasterizador sem ocultar a contagem.
    #[test]
    fn misto050() -> Result<()> {
        crate::media::spawn(|| {
            let (board, assets) = sample();
            let plan = Plan::new(content_bounds(&board, None, None).unwrap(), 0);
            let folder = tempfile::tempdir_in("target")?;
            let export = |name: &str, tile| -> Result<Vec<u8>> {
                let path = folder.path().join(name);
                render(
                    board.clone(),
                    assets.clone(),
                    plan,
                    &path,
                    tile,
                    &Progress::default(),
                )?;
                let px = crate::media::decode(&std::fs::read(path)?, 4096)?;
                assert_eq!((px.w, px.h), (plan.w, plan.h));
                Ok(px.bytes)
            };
            let full = export("Inteira.png", TILE)?;
            let tiles = export("Blocos.png", 128)?;
            let dif = full
                .chunks_exact(4)
                .zip(tiles.chunks_exact(4))
                .filter(|(x, y)| x != y)
                .count();
            println!("Pixels diferentes na cena mista: {dif}");
            assert!(full.chunks_exact(4).any(|c| c[2] > 160 && c[1] < 100));
            assert!(tiles.chunks_exact(4).any(|c| c[2] > 230 && c[1] > 180));

            Ok(())
        })
        .recv()?
    }
    #[test]
    #[ignore = "Medição isolada de exportação PNG"]
    fn bench_png050() -> Result<()> {
        crate::media::spawn(|| {
            let (mut b, assets) = sample();
            let dir = tempfile::tempdir_in("target")?;
            b.add_text(Point::new(19600., 11820.), RichText::new("Fim"));
            let plan = Plan::new(content_bounds(&b, None, None).unwrap(), 0);
            let start = Instant::now();
            render(
                b,
                assets,
                plan,
                &dir.path().join("grande.png"),
                TILE,
                &Progress::default(),
            )?;
            let elapsed = start.elapsed().as_secs_f64();
            unsafe {
                use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
                let mut info = PROCESS_MEMORY_COUNTERS::default();
                GetProcessMemoryInfo(
                    GetCurrentProcess(),
                    &mut info,
                    std::mem::size_of_val(&info) as _,
                )?;
                println!(
                    "Medida {:.2} s | {:.1} MiB",
                    elapsed,
                    info.PeakWorkingSetSize as f64 / MB as f64
                );
            }
            Ok(())
        })
        .recv()?
    }
}
