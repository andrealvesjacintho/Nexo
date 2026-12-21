// Biblioteca local e diálogos.
use super::*;
use crate::{
    media::{self, Pixels},
    storage::{self, Cover, Operation},
};
use anyhow::{Context, bail};
use std::sync::mpsc::{Receiver, TryRecvError};
pub(super) struct Library {
    backup_menu: bool,
    automatic: Vec<storage::backup::CopyInfo>,
    page: usize,
    confirm_copy: Option<(usize, storage::backup::Action)>,
    backup_pick: Option<bool>,
    backup_progress: Option<Arc<storage::backup::Progress>>,
    backup_seen: usize,
    backup_import: Option<storage::backup::Import>,
    pub folder: PathBuf,
    cards: Vec<Card>,
    scroll: f32,
    menu: Option<usize>,
    dialog: Option<Dialog>,
    input: Vec<u16>,
    replace: bool,
    job: Option<Receiver<Result<Done>>>,
    previews: Option<Receiver<(PathBuf, Preview)>>,
    pub pick: Option<PathBuf>,
    pub closing: bool,
    quit_after: bool,
}
struct Card {
    path: PathBuf,
    emoji: String,
    board: Miniature,
    art: HashMap<Id, ID2D1Bitmap1>,
}
// Preserva o tipo visual de cada membro, inclusive dentro de grupos.
enum MiniItem {
    Drawing(Arc<crate::model::Drawing>),
    Photo(Option<crate::model::Crop>),
    Caption(String, u32, crate::model::Ink, u8),
    Line(crate::model::Shape),
    Pin,
}
#[derive(Default)]
struct Miniature {
    images: Vec<(Id, Point, Point, f32, f64, MiniItem)>,
    pins: Vec<(Point, u32)>,
    cords: Vec<(Vec<Point>, u32)>,
    min: Point,
    max: Point,
}
impl Miniature {
    // Inicializa o tipo com os parâmetros de origem.
    fn new(board: &Board) -> Self {
        let mut art = Self {
            min: Point::new(f64::MAX, f64::MAX),
            max: Point::new(f64::MIN, f64::MIN),
            ..Self::default()
        };
        let mut anchors = HashMap::new();
        for i in &board.images {
            art.images.push((
                i.asset,
                i.position,
                i.position + i.size,
                i.opacity,
                i.angle(),
                if let Some(r) = &i.text {
                    MiniItem::Caption(
                        r.text.chars().take(32).collect(),
                        r.runs[0].style.ink.rgb,
                        r.background,
                        r.note,
                    )
                } else if let Some(d) = &i.drawing {
                    MiniItem::Drawing(d.clone())
                } else if let Some(f) = i.shape {
                    MiniItem::Line(f)
                } else if i.loose() {
                    MiniItem::Pin
                } else {
                    MiniItem::Photo(i.crop)
                },
            ));
            let (p, s) = i.frame().bounds();
            art.include(p);
            art.include(p + s);
            if let (Some(p), Some(pin)) = (board.knot(i), &i.pin) {
                anchors.insert(i.id, p);
                art.include(p);
                art.pins.push((p, pin.color));
            }
        }
        for c in &board.cords {
            if let (Some(&a), Some(&b)) = (anchors.get(&c.from), anchors.get(&c.to)) {
                let points = if c.rope {
                    crate::rope::rest(a, b, 10)
                } else {
                    connections::curve(a, b, c.bend)
                };
                for p in &points {
                    art.include(*p);
                }
                art.cords.push((points, c.color));
            }
        }
        art
    }
    // Amplia a área da miniatura para incluir o ponto.
    fn include(&mut self, p: Point) {
        self.min.x = self.min.x.min(p.x);
        self.min.y = self.min.y.min(p.y);
        self.max.x = self.max.x.max(p.x);
        self.max.y = self.max.y.max(p.y);
    }
}
type Preview = (String, Miniature, HashMap<Id, Pixels>);
enum Dialog {
    Link,
    Size,
    New,
    Rename(PathBuf),
    Emoji(PathBuf),
    Delete(PathBuf),
}
enum Done {
    BackupExport,
    BackupImport(storage::backup::Import),
    BackupApplied(storage::backup::Import, Result<()>),
    Refresh,
    Renamed(PathBuf, Storage, Option<anyhow::Error>),
    Opened(PathBuf, Storage, State, Assets, HashMap<Id, Pixels>),
    Imported(Vec<(Vec<u8>, Pixels)>, Point),
    Pasted(Fragment, HashMap<Id, Pixels>),
    Closed(Storage, Result<()>, Next),
}
enum Next {
    Home,
    Open(PathBuf),
    Rename(PathBuf),
    Quit,
}
// Determina a preferência local da biblioteca.
fn settings_path(folder: &Path) -> PathBuf {
    if !crate::window::portable()
        && folder.ends_with("boards")
        && let Some(parent) = folder.parent()
        && parent.join("app").is_dir()
    {
        return parent.join("app/preferencias.json");
    }
    folder.join(".preferencias.json")
}
// Carrega preferências ou usa os padrões.
pub(super) fn read_settings(folder: &Path) -> Settings {
    std::fs::read(settings_path(folder))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
// Persiste preferências locais.
pub(super) fn write_settings(folder: &Path, s: &Settings) {
    if let Ok(bytes) = serde_json::to_vec(s) {
        let _ = std::fs::write(settings_path(folder), bytes);
    }
}
impl Library {
    // Inicializa o tipo com os parâmetros de origem.
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            backup_menu: false,
            automatic: vec![],
            page: 0,
            confirm_copy: None,
            backup_pick: None,
            backup_progress: None,
            backup_seen: 0,
            backup_import: None,
            cards: vec![],
            scroll: 0.,
            menu: None,
            dialog: None,
            input: vec![],
            replace: false,
            job: None,
            previews: None,
            pick: None,
            closing: false,
            quit_after: false,
        }
    }
}
// Obtém o nome legível do quadro.
pub(super) fn name(p: &Path) -> String {
    let s = p.file_stem().unwrap_or_default().to_string_lossy();
    if s.len() == 36
        && s.chars().filter(|c| *c == '-').count() == 4
        && s.chars().all(|c| c == '-' || c.is_ascii_hexdigit())
    {
        "Sem título".into()
    } else {
        s.to_string()
    }
}
// Valida o nome antes de formar o caminho.
fn named(folder: &Path, text: &str) -> Result<PathBuf> {
    let text = text.trim();
    let base = text.split('.').next().unwrap_or("").to_uppercase();
    if text.is_empty()
        || text.ends_with('.')
        || text.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*'])
        || text.chars().any(char::is_control)
        || matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((base.starts_with("COM") || base.starts_with("LPT"))
            && base.len() == 4
            && base.ends_with(|c: char| c.is_ascii_digit()))
    {
        bail!("Nome de quadro inválido.")
    }
    let path = folder.join(format!("{text}.nexo"));
    if storage::backup::original(&path).is_some() {
        bail!("Nome reservado para cópia automática.");
    }
    Ok(path)
}
// Obtém os dados da miniatura do quadro.
fn preview(path: &Path) -> Result<Preview> {
    let (c, state, a) = storage::preview(path)?;
    let mut pics = HashMap::new();
    if !c.bytes.is_empty() {
        pics.insert(0, media::decode(&c.bytes, 480)?);
    }
    for (id, b) in a {
        if let Ok(p) = media::decode(&b, 240) {
            pics.insert(id, p);
        }
    }
    Ok((c.emoji, Miniature::new(&state.board), pics))
}
impl App {
    // Escolhe o tempo de espera conforme operações pendentes.
    pub(super) fn cloud_open(&self) -> bool {
        self.library.backup_menu
    }
    pub fn poll_delay(&self) -> u32 {
        if self.exporting() {
            return 100;
        }
        let l = &self.library;
        if self.busy() || l.previews.is_some() || l.quit_after {
            16
        } else if self.last_save.is_some()
            || self.storage.as_ref().is_some_and(|s| {
                let t = s.status();
                t.pending > 0 || t.error.is_some()
            })
        {
            100
        } else {
            self.tip.delay()
        }
    }
    // Indica se há operação de biblioteca pendente.
    pub fn busy(&self) -> bool {
        self.library.job.is_some()
    }
    // Indica se a biblioteca está aberta.
    pub fn home(&self) -> bool {
        self.storage.is_none()
    }
    // Indica se um diálogo bloqueia o quadro.
    pub fn modal(&self) -> bool {
        self.png.open
            || self.cropping()
            || self.library.backup_import.is_some()
            || self.picker.is_some()
            || self.library.dialog.is_some()
    }
    // Indica se a janela já pode ser fechada.
    pub fn should_quit(&self) -> bool {
        self.library.closing
    }
    // Retira a solicitação de escolha de capa.
    // Retira o pedido de diálogo nativo sem manter o empréstimo da janela.
    pub fn pick_backup(&mut self) -> Option<bool> {
        self.library.backup_pick.take()
    }
    // Inicia exportação ou validação em segundo plano.
    pub fn start_backup(&mut self, path: PathBuf, export: bool) {
        let folder = self.library.folder.clone();
        let progress = Arc::new(storage::backup::Progress::default());
        self.library.backup_progress = Some(progress.clone());
        self.library.backup_seen = usize::MAX;
        self.message = None;
        self.library.job = Some(media::spawn(move || {
            if export {
                storage::backup::export(&folder, &path, &progress)?;
                Ok(Done::BackupExport)
            } else {
                Ok(Done::BackupImport(storage::backup::inspect(
                    &path, &folder, &progress,
                )?))
            }
        }));
    }
    // Aplica a escolha confirmada e importa automaticamente os nomes que ainda não existem.
    fn continue_backup(
        &mut self,
        mut import: storage::backup::Import,
        choice: Option<storage::backup::Choice>,
    ) {
        let folder = self.library.folder.clone();
        if choice.is_none()
            && import
                .current(&folder)
                .is_some_and(|(_, collision)| collision)
        {
            self.library.backup_import = Some(import);
            return;
        }
        self.library.job = Some(media::spawn(move || {
            let result = (|| -> Result<()> {
                if let Some(choice) = choice {
                    import.apply(&folder, choice)?;
                }
                while import
                    .current(&folder)
                    .is_some_and(|(_, collision)| !collision)
                {
                    import.apply(&folder, storage::backup::Choice::Keep)?;
                }
                Ok(())
            })();
            Ok(Done::BackupApplied(import, result))
        }));
    }
    // Retira a solicitação de capa.
    pub fn pick_cover(&mut self) -> Option<PathBuf> {
        self.library.pick.take()
    }
    // Recarrega os dados locais para exibição.
    pub fn refresh(&mut self) {
        let l = &mut self.library;
        l.menu = None;
        l.backup_menu = false;
        l.confirm_copy = None;
        self.focus = false;
        l.cards.clear();
        l.dialog = None;
        let Ok(files) = std::fs::read_dir(&l.folder) else {
            self.error("Erro ao ler a pasta de quadros.");
            return;
        };
        for f in files.flatten() {
            let path = f.path();
            if path.is_file()
                && storage::backup::original(&path).is_none()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("nexo"))
            {
                l.cards.push(Card {
                    path,
                    emoji: String::new(),
                    board: Miniature::default(),
                    art: HashMap::new(),
                });
            }
        }
        l.cards.sort_by_key(|c| name(&c.path).to_lowercase());
        let paths: Vec<_> = l.cards.iter().map(|c| c.path.clone()).collect();
        let (tx, rx) = std::sync::mpsc::sync_channel(2);
        l.previews = Some(rx);
        media::spawn(move || {
            for p in paths {
                if let Ok(prev) = preview(&p)
                    && tx.send((p, prev)).is_err()
                {
                    break;
                }
            }
            Ok(())
        });
        self.scroll(0.);
    }
    // Prepara os bitmaps de todos os recursos recebidos.
    fn upload_all(&self, p: HashMap<Id, Pixels>) -> Result<HashMap<Id, ID2D1Bitmap1>> {
        p.iter()
            .map(|(&id, b)| Ok((id, self.graphics.upload(b)?)))
            .collect()
    }
    // Abre o arquivo e prepara imagens fora da interface.
    fn load_async(&mut self, path: PathBuf) {
        self.library.previews = None;
        self.library.menu = None;
        self.library.job = Some(media::spawn(move || {
            let (store, state, a) = Storage::open(&path)?;
            let pixels = a
                .iter()
                .map(|(&id, b)| Ok((id, media::decode(b, 8192)?)))
                .collect::<Result<_>>()?;
            Ok(Done::Opened(path, store, state, a, pixels))
        }));
    }
    // Inicia a transição para outro arquivo.
    pub fn request_open(&mut self, p: PathBuf) {
        if !self.busy() && self.path != p {
            self.transition(Next::Open(p));
        }
    }
    // Aguarda o salvamento antes de sair.
    pub fn request_quit(&mut self) {
        if self.exporting() {
            self.cancel_png(true);
            return;
        }
        if !self.busy() {
            self.transition(Next::Quit)
        } else {
            self.library.quit_after = true;
        }
    }
    // Organiza a saída do quadro antes da próxima operação.
    fn transition(&mut self, next: Next) {
        self.cropper = None;
        self.finish_edit();
        self.picker = None;
        self.missing = None;
        self.typeset.clear();
        self.cancel_gesture();
        self.tween = None;
        self.menu = false;
        self.cord_menu = false;
        self.ropes.clear();
        self.active = false;
        self.popup = 0;
        self.message = None;
        if self.home() {
            self.after_close(next);
            return;
        }
        self.save_view();
        let mut db = self.storage.take().unwrap();
        self.library.job = Some(media::spawn(move || {
            let result = db.flush(true);
            Ok(Done::Closed(db, result, next))
        }));
    }
    // Conclui a troca de quadro após gravar os dados.
    fn after_close(&mut self, next: Next) {
        let old = std::mem::take(&mut self.path);
        self.selected.clear();
        self.selection = None;
        if !matches!(next, Next::Rename(_)) {
            self.bitmaps.clear();
            self.assets.clear();
            self.editor = Editor::default();
        }
        match next {
            Next::Quit => self.library.closing = true,
            Next::Home => self.refresh(),
            Next::Open(p) => self.load_async(p),
            Next::Rename(p) => {
                let mut history_assets = self.assets.clone();
                self.library.job = Some(media::spawn(move || {
                    let err = storage::operate(&old, Operation::Rename(p.clone())).err();
                    let path = if err.is_some() { old } else { p };
                    let (db, state, live) = Storage::open(&path)?;
                    // O fechamento removeu a mídia usada só por ações de desfazer.
                    history_assets.retain(|id, _| !live.contains_key(id));
                    if !history_assets.is_empty() {
                        db.save(state, history_assets)?;
                    }
                    Ok(Done::Renamed(path, db, err))
                }));
            }
        }
    }
    // Prepara a seleção externa para o quadro atual.
    pub fn paste_selection(&mut self, raw: Vec<u8>, p: Point) {
        if self.modal() || self.busy() || self.home() || self.dragging() {
            return;
        }
        self.tween = None;
        let next = self.board().next_id;
        let assets = self.assets.clone();
        let camera = self.logical_camera();
        let view = self.view();
        self.library.job = Some(media::spawn(move || {
            let fragment = Fragment::decode(&raw)
                .context("A seleção do Nexo está incompleta ou é incompatível")?;
            drop(raw);
            let origin = fragment.origin();
            let delta = if hit(p, 0., 0., view.x, view.y) {
                camera.world(p, view) - origin
            } else {
                let fallback = camera.screen(origin, view) + Point::new(24., 24.);
                if hit(fallback, 0., 0., view.x, view.y) {
                    Point::new(24., 24.) / camera.zoom
                } else {
                    camera.world(view / 2., view) - origin
                }
            };
            let f = fragment.prepare(next, &assets, delta)?;
            let pixels = f
                .assets
                .iter()
                .map(|(&id, bytes)| Ok((id, media::decode(bytes, 8192)?)))
                .collect::<Result<_>>()?;
            Ok(Done::Pasted(f, pixels))
        }));
    }
    // Decodifica imagens fora da fila de desenho.
    pub fn import_async(&mut self, files: Vec<PathBuf>, bytes: Vec<Vec<u8>>, pos: Point) {
        if self.modal() || self.busy() || self.home() {
            return;
        }
        self.cancel_gesture();
        self.library.job = Some(media::spawn(move || {
            let mut images = vec![];
            for data in bytes
                .into_iter()
                .map(Ok)
                .chain(files.into_iter().map(std::fs::read))
            {
                let b = data?;
                let pix = media::decode(&b, 8192)?;
                images.push((b, pix));
            }
            Ok(Done::Imported(images, pos))
        }));
    }
    // Consome os resultados da biblioteca sem bloquear.
    pub(super) fn poll_library(&mut self) -> bool {
        if self.library.quit_after && !self.busy() {
            self.library.quit_after = false;
            self.request_quit();
            return true;
        }
        let l = &mut self.library;
        if let Some(rx) = &l.job {
            let job = match rx.try_recv() {
                Ok(j) => j,
                Err(TryRecvError::Empty) => {
                    if let Some(p) = &l.backup_progress {
                        use std::sync::atomic::Ordering::Relaxed;
                        let done = p.done.load(Relaxed);
                        if done != l.backup_seen {
                            l.backup_seen = done;
                            return true;
                        }
                    }
                    return false;
                }
                Err(_) => Err(anyhow::anyhow!("Falha na tarefa em segundo plano")),
            };
            l.job = None;
            l.backup_progress = None;
            match job {
                Err(e) => {
                    self.error(e);
                    if self.home() {
                        self.refresh();
                    }
                }
                Ok(Done::Renamed(path, db, err)) => {
                    self.path = path;
                    self.storage = Some(db);
                    self.sync_ropes();
                    if let Some(e) = err {
                        self.error(e);
                    }
                }
                Ok(Done::Refresh) => self.refresh(),
                Ok(Done::BackupExport) => {
                    self.error("Backup local exportado e verificado.");
                }
                Ok(Done::BackupImport(import)) => self.continue_backup(import, None),
                Ok(Done::BackupApplied(import, result)) => {
                    if let Err(e) = result {
                        self.error(e);
                        self.library.backup_import = Some(import);
                    } else if import.current(&self.library.folder).is_some() {
                        self.library.backup_import = Some(import);
                    } else {
                        self.refresh();
                        self.error("Importação concluída.");
                    }
                }
                Ok(Done::Opened(path, db, state, a, p)) => match self.upload_all(p) {
                    Ok(b) => {
                        self.path = path;
                        self.storage = Some(db);
                        self.camera = state.camera;
                        self.editor = Editor::new(state.board);
                        self.check_fonts();
                        self.bitmaps = b;
                        self.sync_ropes();
                        self.assets = a;
                        self.library.cards.clear();
                        self.tool = Tool::Select;
                        self.selected.clear();
                        self.selection = None;
                        self.displayed_status.clear();
                        self.last_save = None;
                        self.backup_cloud = false;
                        self.save_fade = Slide::default();
                    }
                    Err(e) => {
                        self.error(e);
                        self.refresh();
                    }
                },
                Ok(Done::Imported(images, pos)) => self.import(images, pos),
                Ok(Done::Pasted(fragment, pixels)) => match self.upload_all(pixels) {
                    Ok(bitmaps) => {
                        self.bitmaps.extend(bitmaps);
                        self.insert_fragment(fragment);
                    }
                    Err(e) => self.error(e),
                },
                Ok(Done::Closed(db, result, next)) => match result {
                    Ok(()) => self.after_close(next),
                    Err(e) => {
                        self.storage = Some(db);
                        // Um checkpoint pode falhar depois da limpeza de mídias órfãs.
                        self.persist(self.assets.clone());
                        self.sync_ropes();
                        self.library.quit_after = false;
                        self.error(e);
                    }
                },
            }
            return true;
        }
        if let Some(rx) = &l.previews {
            match rx.try_recv() {
                Ok((path, (emoji, board, p))) => {
                    if let Ok(art) = self.upload_all(p)
                        && let Some(card) = self.library.cards.iter_mut().find(|c| c.path == path)
                    {
                        card.art = art;
                        card.emoji = emoji;
                        card.board = board;
                    }
                    return true;
                }
                Err(TryRecvError::Disconnected) => l.previews = None,
                _ => {}
            }
        }
        false
    }
    // Calcula quantos cartões cabem na janela.
    fn cols(&self) -> usize {
        ((self.view().x - 76.) / 300.).floor().max(1.) as usize
    }
    // Calcula o retângulo do cartão pelo índice.
    fn card_box(&self, n: usize) -> BoxF {
        let cols = self.cols();
        let step = (self.view().x as f32 - 80.) / cols as f32;
        rect(
            50. + (n % cols) as f32 * step,
            155. + (n / cols) as f32 * 230. - self.library.scroll,
            step - 20.,
            208.,
        )
    }
    // Limita a rolagem ao conteúdo da biblioteca.
    pub fn scroll(&mut self, delta: f32) {
        if self.library.backup_menu {
            return;
        }
        let height = self.library.cards.len().div_ceil(self.cols()) as f32 * 230. + 175.;
        self.library.scroll =
            (self.library.scroll - delta).clamp(0., (height - self.view().y as f32).max(0.));
        self.library.menu = None;
    }
    // Calcula o retângulo do menu contextual.
    fn menu_box(&self, i: usize) -> BoxF {
        let r = self.card_box(i);
        rect(
            r.right - 202.,
            (r.bottom - 10.).min(self.view().y as f32 - 244.).max(30.),
            196.,
            220.,
        )
    }
    // Solicita a URL do trecho selecionado.
    pub(super) fn link_prompt(&mut self, value: String) {
        self.prompt(Dialog::Link, value);
    }
    // Solicita o tamanho da fonte.
    pub(super) fn size_prompt(&mut self, value: u16) {
        self.prompt(Dialog::Size, value.to_string());
    }
    // Prepara o diálogo com o valor inicial.
    fn prompt(&mut self, dialog: Dialog, value: String) {
        let l = &mut self.library;
        l.input = value.encode_utf16().collect();
        l.replace = true;
        l.dialog = Some(dialog);
        l.menu = None;
        self.message = None;
    }
    // Inicializa os recursos necessários à criação.
    pub fn create(&mut self) {
        self.prompt(Dialog::New, name(&path_for_new(&self.library.folder)));
    }
    // Abre o diálogo de alteração do nome.
    pub fn rename(&mut self) {
        if !self.home() {
            self.prompt(Dialog::Rename(self.path.clone()), name(&self.path));
        }
    }
    // Encaminha a unidade UTF-16 ao controle ativo.
    pub fn input_char(&mut self, c: u16) {
        if self.png.open {
            if c == 27 {
                self.cancel_png(false);
            }
            return;
        }
        if self.cropping() {
            return;
        }
        if self.library.backup_menu && c == 27 {
            self.library.backup_menu = false;
            self.library.confirm_copy = None;
            return;
        }
        if self.library.backup_import.is_some() {
            if c == 27 {
                self.library.backup_import = None;
                self.refresh();
            }
            return;
        }
        if self.picker.is_some() {
            self.picker_char(c);
            return;
        }
        if !self.modal() {
            if self.editing() {
                self.type_unit(c);
            }
            return;
        }
        if c == 27 {
            self.library.dialog = None;
            return;
        }
        if c == 13 {
            if let Err(e) = self.submit() {
                self.error(e);
            }
            return;
        }
        if matches!(self.library.dialog, Some(Dialog::Delete(_))) {
            return;
        }
        if c == 8 || c >= 32 {
            let l = &mut self.library;
            if l.replace {
                l.input.clear();
                l.replace = false;
            }
            if c == 8 {
                if l.input
                    .pop()
                    .is_some_and(|c| (0xdc00..=0xdfff).contains(&c))
                {
                    l.input.pop();
                }
            } else if l.input.len()
                < if matches!(l.dialog, Some(Dialog::Link)) {
                    8192
                } else {
                    112
                }
            {
                l.input.push(c);
            }
        }
    }
    // Valida e confirma o diálogo ativo.
    fn submit(&mut self) -> Result<()> {
        let l = &self.library;
        let text = String::from_utf16(&l.input)?;
        match l.dialog.as_ref().unwrap() {
            Dialog::Link => self.apply_link(&text)?,
            Dialog::Size => {
                let Ok(size @ 1..=2048) = text.parse::<u16>() else {
                    bail!("Escolha um tamanho de 1 a 2048.")
                };
                self.mark(|s| crate::rich::Style { size, ..s });
            }
            Dialog::New => {
                let p = named(&l.folder, &text)?;
                if p.exists() {
                    bail!("Já existe um quadro com esse nome.")
                }
                self.request_open(p);
            }
            Dialog::Rename(path) => {
                let p = named(path.parent().unwrap(), &text)?;
                if p != *path {
                    if p.exists() {
                        bail!("Já existe um quadro com esse nome.")
                    }
                    if self.home() {
                        self.operation(path.clone(), Operation::Rename(p));
                    } else {
                        self.transition(Next::Rename(p));
                    }
                }
            }
            Dialog::Delete(p) => self.operation(p.clone(), Operation::Delete),
            Dialog::Emoji(p) => {
                let path = p.clone();
                self.library.job = Some(media::spawn(move || {
                    storage::customize(
                        &path,
                        Cover {
                            emoji: text,
                            ..Default::default()
                        },
                    )?;
                    Ok(Done::Refresh)
                }));
            }
        }
        self.library.dialog = None;
        Ok(())
    }
    // Agenda a operação da biblioteca sem bloquear a janela.
    fn operation(&mut self, p: PathBuf, op: Operation) {
        self.library.job = Some(media::spawn(move || {
            storage::operate(&p, op)?;
            Ok(Done::Refresh)
        }));
    }
    // Atualiza a capa com a imagem escolhida.
    pub fn cover(&mut self, path: PathBuf, src: PathBuf) {
        self.library.job = Some(media::spawn(move || {
            let bytes = std::fs::read(src)?;
            media::decode(&bytes, 480)?;
            storage::customize(
                &path,
                Cover {
                    bytes,
                    ..Default::default()
                },
            )?;
            Ok(Done::Refresh)
        }));
    }
    // Centraliza o diálogo na área útil.
    fn dialog_box(&self) -> BoxF {
        rect(
            (self.view().x as f32 - 430.) / 2.,
            (self.view().y as f32 - 180.) / 2.,
            430.,
            180.,
        )
    }
    // Encaminha cliques para a biblioteca e a navegação.
    pub fn nav_click(&mut self, p: Point, double: bool) -> bool {
        if self.png.open {
            self.png_click(p);
            return true;
        }
        if self.cropping() {
            return false;
        }
        self.tip.motion(false);
        if self.home() && self.backup_click(p) {
            return true;
        }
        if self.busy() {
            return true;
        }
        if self.picker.is_some() {
            self.picker_click(p);
            return true;
        }
        if self.modal() {
            let r = self.dialog_box();
            // Apenas edição de campos aceita confirmação implícita.
            let edited = !inside(p, r)
                && matches!(
                    self.library.dialog,
                    Some(Dialog::Size | Dialog::Link | Dialog::Rename(_) | Dialog::Emoji(_))
                );
            if edited || inside(p, rect(r.left + 294., r.top + 122., 112., 38.)) {
                if let Err(e) = self.submit() {
                    self.error(e);
                }
            } else if !inside(p, r) || inside(p, rect(r.left + 180., r.top + 122., 105., 38.)) {
                self.library.dialog = None;
            }
            return true;
        }
        if !self.home() {
            if !self.focus && inside(p, rect(16., 15., 365., 46.)) {
                match p.x as i32 {
                    0..=62 => self.transition(Next::Home),
                    63..=292 => {
                        if double {
                            self.rename()
                        }
                    }
                    293..=335 => self.undo(),
                    336..=376 => self.redo(),
                    _ => {}
                }
                return true;
            }
            return false;
        }
        if let Some(i) = self.library.menu.take() {
            let r = self.menu_box(i);
            if inside(p, r) {
                let path = self.library.cards[i].path.clone();
                let title = name(&path);
                match ((p.y as f32 - r.top - 5.) / 35.) as usize {
                    0 => self.prompt(Dialog::Rename(path), title),
                    1 => self.prompt(Dialog::Emoji(path), self.library.cards[i].emoji.clone()),
                    2 => self.library.pick = Some(path),
                    3 => self.cover_reset(path),
                    4 => {
                        let mut dest = self.library.folder.join(format!("{title} - cópia.nexo"));
                        let mut n = 2;
                        while dest.exists() {
                            dest = self
                                .library
                                .folder
                                .join(format!("{title} - cópia {n}.nexo"));
                            n += 1;
                        }
                        self.operation(path, Operation::Duplicate(dest));
                    }
                    _ => self.prompt(Dialog::Delete(path), title),
                }
            }
            return true;
        }
        if inside(p, rect(self.view().x as f32 - 94., 28., 44., 44.)) {
            self.create();
            return true;
        }
        if p.y >= 135. {
            for (i, card) in self.library.cards.iter().enumerate() {
                let r = self.card_box(i);
                if inside(p, r) {
                    if p.x > r.right as f64 - 48. && p.y > r.bottom as f64 - 48. {
                        self.library.menu = Some(i);
                    } else {
                        self.request_open(card.path.clone());
                    }
                    break;
                }
            }
        }
        true
    }
    // Restaura a prévia automática do quadro.
    fn cover_reset(&mut self, p: PathBuf) {
        self.library.job = Some(media::spawn(move || {
            storage::customize(&p, Cover::default())?;
            Ok(Done::Refresh)
        }));
    }
}
impl App {
    // Desenha a navegação superior.
    pub(super) fn draw_top(&self) {
        let g = &self.graphics;
        let t = &self.theme;
        g.panel(rect(16., 15., 365., 46.), self.settings.grain);
        g.icon(40., 38., 4, 0xf4f4f4);
        g.fill(rect(64., 25., 1., 26.), rgb(0x303030));
        t.text(g, &name(&self.path), rect(80., 15., 202., 46.), 1, 0xfafafa);
        let (undo, redo) = self.editor.history_available();
        g.icon(316., 38., 5, if undo { 0xf5f5f5 } else { 0x909090 });
        g.icon(356., 38., 6, if redo { 0xf5f5f5 } else { 0x909090 });

        // Falhas continuam legíveis até a resolução.
        if let Some(error) = self.storage.as_ref().and_then(|s| s.status().error) {
            t.text(
                g,
                &format!("Erro ao salvar: {error}"),
                rect(400., 15., 550., 46.),
                0,
                0xe1b387,
            );
        } else if self.save_fade.amount() > 0. {
            let icon = if self.backup_cloud { 11 } else { 10 };
            g.chalk_alpha(408., 38., icon, 0xeeeeee, self.save_fade.amount() * 0.82);
        }
    }
    // Desenha os diálogos sobre o conteúdo.
    pub(super) fn overlay(&self) {
        if self.png.open {
            self.draw_png();
            return;
        }
        let g = &self.graphics;
        let t = &self.theme;
        if self.busy() {
            g.panel(rect(self.view().x as f32 / 2. - 86., 72., 172., 40.), false);
            t.text(
                g,
                "Processando…",
                rect(self.view().x as f32 / 2. - 62., 72., 145., 40.),
                0,
                0xffffff,
            );
        }
        if let Some(dialog) = &self.library.dialog {
            let r = self.dialog_box();
            let x = r.left;
            let y = r.top;
            g.fill(
                rect(0., 0., self.view().x as f32, self.view().y as f32),
                color(0., 0., 0., 0.7),
            );
            g.panel(r, self.settings.grain);
            let title = match dialog {
                Dialog::Link => "Link   ·   apague a URL para remover",
                Dialog::Size => "Tamanho da fonte",
                Dialog::New => "Novo quadro",
                Dialog::Rename(_) => "Renomear quadro",
                Dialog::Emoji(_) => "Ícone do quadro   ·   Win + . para emojis",
                Dialog::Delete(_) => "Excluir o quadro permanentemente?",
            };
            t.text(g, title, rect(x + 24., y + 12., 390., 38.), 5, 0xffffff);
            let del = matches!(dialog, Dialog::Delete(_));
            g.round(
                rect(x + 24., y + 56., 382., 42.),
                6.,
                if self.library.replace && !del {
                    0x223755
                } else {
                    0x060606
                },
                0x424242,
            );
            t.text(
                g,
                &String::from_utf16_lossy(&self.library.input),
                rect(x + 34., y + 56., 360., 42.),
                1,
                0xffffff,
            );
            g.icon(x + 233., y + 141., 20, 0xffffff);
            g.round(
                rect(x + 294., y + 122., 112., 38.),
                7.,
                if del { 0xf77373 } else { 0xf5f5f5 },
                0,
            );
            g.icon(x + 350., y + 141., 22, 0x111111);
        }
        if (self.modal() || self.home())
            && let Some(m) = &self.message
        {
            t.text(
                g,
                m,
                rect(30., self.view().y as f32 - 44., 850., 40.),
                0,
                0xff9977,
            );
        }
    }
    // Renderiza cartões e controles da biblioteca.
    pub(super) fn draw_library(&self) {
        let g = &self.graphics;
        let t = &self.theme;
        let w = self.view().x as f32;
        g.begin();
        for (i, card) in self.library.cards.iter().enumerate() {
            let r = self.card_box(i);
            if r.bottom < 135. || r.top > self.view().y as f32 {
                continue;
            }
            g.round(
                r,
                12.,
                0x101010,
                if inside(self.cursor, r) {
                    0x787878
                } else {
                    0x262626
                },
            );
            let width = r.right - r.left;
            let cx = r.left + width / 2.;
            let cy = r.top + 80.;
            g.round(
                rect(r.left + 7., r.top + 7., width - 14., 147.),
                8.,
                0x070707,
                0,
            );
            if let Some(bitmap) = card.art.get(&0) {
                let size = unsafe { bitmap.GetPixelSize() };
                let z = ((width - 20.) / size.width as f32).min(140. / size.height as f32);
                let dw = z * size.width as f32;
                let dh = z * size.height as f32;
                g.bitmap(bitmap, rect(cx - dw / 2., cy - dh / 2., dw, dh), 1.);
            } else if !card.emoji.is_empty() {
                t.text(
                    g,
                    &card.emoji,
                    rect(cx - 22., cy - 30., 90., 60.),
                    3,
                    0xffffff,
                );
            } else if !card.board.images.is_empty() {
                let (a, b) = (card.board.min, card.board.max);
                let z =
                    ((width - 48.) as f64 / (b.x - a.x).max(1.)).min(119. / (b.y - a.y).max(1.));
                let map = |p: Point| Point::new(cx as f64, cy as f64) + (p - (a + b) / 2.) * z;
                for &(asset, start, end, opacity, angle, ref item) in &card.board.images {
                    g.oriented(Frame::new(map(start), map(end) - map(start), angle), || {
                        let bounds = area(map(start), map(end));
                        match item {
                            MiniItem::Photo(crop) => {
                                if let Some(pic) = card.art.get(&asset) {
                                    g.photo(pic, bounds, opacity, *crop);
                                }
                            }
                            MiniItem::Caption(s, ink, bg, note) => {
                                let mut paper = rgb(bg.rgb);
                                paper.a = bg.alpha * opacity;
                                if *note == 1 {
                                    g.round(bounds, 2., bg.rgb, 0);
                                } else {
                                    g.fill(bounds, paper);
                                }
                                if *note == 3 {
                                    let mut y = bounds.top + 9.;
                                    while y < bounds.bottom {
                                        g.fill(
                                            rect(bounds.left, y, bounds.right - bounds.left, 0.6),
                                            rgb(0xb4cee8),
                                        );
                                        y += 9.;
                                    }
                                    g.fill(
                                        rect(
                                            bounds.left + (bounds.right - bounds.left) * 0.12,
                                            bounds.top,
                                            0.7,
                                            bounds.bottom - bounds.top,
                                        ),
                                        rgb(0xeea5aa),
                                    );
                                }
                                let pad = if *note == 0 { 0. } else { 5. };
                                if bounds.right - bounds.left > 2. * pad
                                    && bounds.bottom - bounds.top > 2. * pad
                                {
                                    t.text(
                                        g,
                                        s,
                                        rect(
                                            bounds.left + pad,
                                            bounds.top + pad,
                                            bounds.right - bounds.left - pad * 2.,
                                            bounds.bottom - bounds.top - pad * 2.,
                                        ),
                                        4,
                                        *ink,
                                    );
                                }
                            }
                            MiniItem::Line(f) => {
                                self.draw_vector(*f, map(start), map(end) - map(start), opacity, z)
                            }
                            MiniItem::Drawing(d) => {
                                let _ = d.render(g, map(start), map(end) - map(start), opacity);
                            }
                            MiniItem::Pin => {}
                        }
                    });
                }
                for (points, c) in &card.board.cords {
                    for pair in points.windows(2) {
                        g.line(map(pair[0]), map(pair[1]), rgb(*c), 1.2);
                    }
                }
                for &(pos, c) in &card.board.pins {
                    let p = map(pos);
                    g.dot(p.x as f32, p.y as f32, 3., c);
                }
            } else {
                g.icon(cx, cy, 2, 0x676767);
            }
            t.text(
                g,
                &name(&card.path),
                rect(r.left + 18., r.bottom - 53., width - 75., 52.),
                1,
                0xffffff,
            );
            g.icon(r.right - 27., r.bottom - 26., 10, 0xd0d0d0);
        }
        g.fill(rect(0., 0., w, 134.), rgb(0));
        // O cabeçalho compartilha o acabamento e a preferência de granulação da lateral.
        g.panel(rect(-12., -12., w + 24., 112.), self.settings.grain);
        g.chalk(72., 50., 18, 0);
        g.round(rect(w - 94., 28., 44., 44.), 9., 0xf2f2f2, 0);
        g.icon(w - 72., 50., 7, 0x111111);
        if self.library.cards.is_empty() {
            t.text(
                g,
                "Crie seu primeiro quadro para começar.",
                rect(50., 145., 430., 48.),
                0,
                0x999999,
            );
        }
        if let Some(i) = self.library.menu {
            let r = self.menu_box(i);
            g.panel(r, self.settings.grain);
            for (j, label) in [
                "Renomear",
                "Escolher emoji",
                "Usar imagem de capa",
                "Restaurar miniatura",
                "Duplicar",
                "Excluir…",
            ]
            .iter()
            .enumerate()
            {
                let row = rect(r.left + 6., r.top + 5. + 35. * j as f32, 184., 35.);
                if inside(self.cursor, row) {
                    g.round(row, 5., 0x242424, 0);
                }
                t.text(
                    g,
                    label,
                    rect(row.left + 10., row.top, 170., 35.),
                    0,
                    if j == 5 { 0xff8080 } else { 0xffffff },
                );
            }
        }
        self.backup_draw();
        self.overlay();
        let _ = g.finish();
    }
}
#[test]
// Teste de regressão de biblioteca local e diálogos com verificação das condições esperadas.
fn safe_board_names() {
    for s in ["", "../out", "a:b", "NUL", "aux.nexo", "LPT2", "bad."] {
        assert!(named(Path::new("."), s).is_err());
    }
}

// Verifica que as miniaturas não recebem os instantâneos da migração.
#[cfg(test)]
impl App {
    pub(super) fn visible_boards(&self) -> usize {
        self.library.cards.len()
    }
}
#[path = "aplicacao_backup.rs"]
mod backup_ui;

// Uma entrada por tipo, incluindo um grupo, duas pontas de conexão e pino livre.
#[test]
fn mini040() {
    use crate::model::{Kind, Shape};
    let mut b = Board::default();
    let p = Point::default();
    let pic = b.add_image(p, Point::new(90., 90.));
    for note in [0, 1, 3] {
        let mut r = crate::rich::RichText::new("A");
        r.note = note;
        b.add_text(p, r);
    }
    for arrow in [false, true] {
        let id = b.add_image(p, Point::new(8., 8.));
        let i = b.image_mut(id).unwrap();
        i.asset = 0;
        i.shape = Some(Shape::new(Kind::Line, arrow));
    }
    let pin = b.add_pin(Point::new(100., 0.));
    b.toggle_pin(pic);
    b.connect(pic, pin);
    let group = b.next_id;
    b.next_id += 1;
    b.images[0].group = group;
    b.images[1].group = group;
    let (pos, sz, d) = crate::model::Drawing::build(
        &[p],
        crate::model::Ink {
            rgb: 0xffffff,
            alpha: 1.,
        },
        4.,
    );
    let id = b.add_image(pos, sz);
    let i = b.image_mut(id).unwrap();
    i.asset = 0;
    i.drawing = Some(Arc::new(d));
    let m = Miniature::new(&b);
    let kinds: Vec<_> = m
        .images
        .iter()
        .map(|v| match &v.5 {
            MiniItem::Photo(_) => 10,
            MiniItem::Caption(_, _, _, n) => *n,
            MiniItem::Line(s) => 20 + s.heads,
            MiniItem::Pin => 30,
            MiniItem::Drawing(_) => 40,
        })
        .collect();
    assert_eq!(kinds, [10, 0, 1, 3, 20, 21, 30, 40]);
    assert_eq!(m.cords.len(), 1);
    assert_eq!(m.pins.len(), 2);
}
