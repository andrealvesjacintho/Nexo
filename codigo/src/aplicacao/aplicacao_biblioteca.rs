// Biblioteca local e diálogos.
use super::*;
use crate::{
    media::{self, Pixels},
    storage::{self, Cover, Operation},
};
use anyhow::{Context, bail};
use std::sync::mpsc::{Receiver, TryRecvError};
// Chaves internas antigas continuam legíveis. Novas capas usam os PNGs do Nexo.
// Mantém os identificadores das capas antigas e acrescenta os demais ícones.
const ICONS: [usize; 50] = [
    0, 1, 2, 3, 9, 11, 12, 13,
    14, 15, 17, 18, 19, 20, 21, 22,
    23, 26, 4, 5, 6, 7, 8, 10,
    16, 24, 25, 27, 28, 29, 30, 31,
    37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 55, 56, 57, 58, 59,
];
fn icon_slot(r: BoxF, index: usize) -> BoxF {
    rect(r.left + 23. + (index % 8) as f32 * 49., r.top + 59. + (index / 8) as f32 * 48., 39., 40.)
}
pub(super) struct Library {
    pub board_export: Option<PathBuf>,
    pub confirmed: Option<Instant>,
    backup_menu: bool,
    pub(super) configurando:bool,
    automatic: Vec<storage::backup::CopyInfo>,
    page: usize,
    confirm_copy: Option<(usize, storage::backup::Action)>,
    backup_pick: Option<bool>,
    backup_progress: Option<Arc<storage::backup::Progress>>,
    backup_seen: usize,
    backup_import: Option<storage::backup::Import>,
    fila_explorer: std::collections::VecDeque<PathBuf>,
    fotos_explorer: Vec<(Vec<u8>,Pixels)>,
    importados_explorer: usize,
    ignorados_explorer: usize,
    reopen_copies: bool,
    pub(super) image_loading: bool,
    pub(super) loading_since: Option<Instant>,
    abertura_quadro: Option<Instant>,
    lighter_since: Option<Instant>,
    lighter_slide: Slide,
    lighter_art: std::cell::OnceCell<Option<(ID2D1Bitmap1, ID2D1Bitmap1, ID2D1Bitmap1)>>,
    pub folder: PathBuf,
    cards: Vec<Card>,
    scroll: f32,
    menu: Option<usize>,
    dialog: Option<Dialog>,
    input: Vec<u16>,
    name_edit: names::NameEdit,
    job: Option<Receiver<Result<Done>>>,
    previews: Option<Receiver<(PathBuf, Preview)>>,
    pub pick: Option<PathBuf>,
    pub closing: bool,
    quit_after: bool,
}
mod cabecalho;
struct Card {
    path: PathBuf,
    emoji: String,
    board: Miniature,
    art: HashMap<Id, ID2D1Bitmap1>,
}
// Preserva o tipo visual de cada membro, inclusive dentro de grupos.
enum MiniItem {
    Drawing(Arc<crate::model::Drawing>),
    Photo(Option<crate::model::Crop>, f64),
    Caption(Box<Image>),
    Line(crate::model::Shape),
    Pin,
}
#[derive(Default)]
struct Miniature {
    images: Vec<(Id, Point, Point, f32, f64, MiniItem)>,
    pins: Vec<(Point, u32, f64, f32)>,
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
                if i.text.is_some() {
                    MiniItem::Caption(Box::new(i.clone()))
                } else if let Some(d) = &i.drawing {
                    MiniItem::Drawing(d.clone())
                } else if let Some(f) = i.shape {
                    MiniItem::Line(f)
                } else if i.loose() {
                    MiniItem::Pin
                } else {
                    MiniItem::Photo(i.crop, i.corner_radius)
                },
            ));
            let (p, s) = i.frame().bounds();
            art.include(p);
            art.include(p + s);
            if let Some(shape) = i.shape && let Some(bend) = shape.bend {
                let (a,b) = shape.ends(i.position, i.size);
                for point in connections::curve(a,b,bend) { art.include(point); }
            }
            for (id,pin) in i.pinos() {
                let p = board.ancora_pino(i, id, pin) + pin.neck_offset();
                anchors.insert(id, p);
                art.include(p);
                // Inclui a extensão real do pino na área da miniatura.
                let escala = pin.size / Pin::WIDTH;
                let origem = p - Pin::NECK * escala;
                art.include(origem);
                art.include(origem + Point::new(Pin::WIDTH, Pin::HEIGHT) * escala);
                art.pins.push((origem, pin.color, pin.size, pin.opacity));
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
    Associar(String),
    Feedback,
}
enum Done {
    BackupExport,
    BackupImport(storage::backup::Import),
    BackupApplied(storage::backup::Import, Result<()>),
    Refresh,
    Renamed(PathBuf, PathBuf, Storage, Option<anyhow::Error>),
    Alterado(PathBuf, Option<PathBuf>, bool),
    Opened(PathBuf, Storage, State, Assets, HashMap<Id, Pixels>),
    Imported(Vec<(Vec<u8>, Pixels)>, Point),
    Pasted(Fragment, HashMap<Id, Pixels>),
    Closed(Storage, Result<()>, Next),
}
enum Next {
    Importar,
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
    let mut settings:Settings=std::fs::read(settings_path(folder))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    // Um arquivo de preferências editado à mão não deve invalidar o quadro.
    settings.intensity=settings.intensity.min(100);
    settings.pin.size=settings.pin.size.clamp(4.,256.);
    settings.pin.opacity=settings.pin.opacity.clamp(0.,1.);
    settings.pin.offset.x=settings.pin.offset.x.clamp(0.,1.);
    settings.pin.offset.y=settings.pin.offset.y.clamp(0.,1.);
    settings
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
            board_export: None,
            confirmed: None,
            backup_menu: false,
            configurando:false,
            automatic: vec![],
            page: 0,
            confirm_copy: None,
            backup_pick: None,
            backup_progress: None,
            backup_seen: 0,
            backup_import: None,
            fila_explorer: Default::default(),
            fotos_explorer: vec![],
            importados_explorer: 0,
            ignorados_explorer: 0,
            cards: vec![],
            scroll: 0.,
            menu: None,
            dialog: None,
            input: vec![],
            name_edit: Default::default(),
            job: None,
            reopen_copies: false,
            image_loading:false,
            loading_since: None, abertura_quadro:None,
            lighter_since: None,
            lighter_slide: Slide { duration_ms: Some(250), ..Slide::default() },
            lighter_art: Default::default(),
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
        let normal=self.espera_biblioteca();
        self.exemplo.as_ref().map_or(normal,|a|normal.min(a.espera()))
    }
    fn espera_biblioteca(&self)->u32 {
        if self.detail.pending() {return 32}
        if self.exporting() {
            return 100;
        }
        let l = &self.library;
        if self.busy() || l.previews.is_some() || l.quit_after {
            16
        } else if self.aviso.is_some() || l.confirmed.is_some() || self.last_save.is_some()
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
    pub(super) fn painel_atual(&self)->abertura::Painel {
        use abertura::Painel::*;
        let l=&self.library;
        if self.ajuda_aberta(){Ajuda}
        else if self.png.open {Exportar}
        else if l.dialog.is_some(){Dialogo}
        else if l.backup_progress.is_some() || l.backup_import.is_some(){Backup}
        else if self.picker.is_some(){Cores}
        else if l.backup_menu{Copias}
        else if self.menu || self.config_inicio(){if self.ponteiro.aberto {Cursor}else{Config}}
        else if l.menu.is_some(){Menu}
        else if self.cord_menu{Cordas}
        else if self.popup!=0{Pinos}
        else {Nenhum}
    }
    pub(super) fn biblioteca_livre(&self)->bool {
        !self.busy() && !self.modal() && !self.library.configurando && !self.library.backup_menu && self.library.menu.is_none()
    }
    pub fn home(&self) -> bool {
        self.storage.is_none()
    }
    // Indica se um diálogo bloqueia o quadro.
    pub fn modal(&self) -> bool {
        self.ajuda_aberta() || self.png.open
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
    pub fn pick_board_export(&mut self) -> Option<PathBuf> {
        self.library.board_export.take()
    }
    pub fn pick_backup(&mut self) -> Option<bool> {
        self.library.backup_pick.take()
    }
    // Os quadros passam pelas mesmas verificações de integridade e conflito do backup.
    pub fn receber_arquivos(&mut self, arquivos:Vec<PathBuf>, pos:Point) {
        if arquivos.is_empty() || self.busy() || self.modal() || self.dragging() {return}
        let pacotes=arquivos.iter().filter(|p| p.extension().is_some_and(|ext|
            ext.eq_ignore_ascii_case("nexo") || ext.eq_ignore_ascii_case("zip"))).count();
        if pacotes!=0 && pacotes!=arquivos.len() {
            self.error("Solte imagens e quadros em operações separadas.");
            return;
        }
        self.finish_edit();
        self.library.menu=None;
        self.library.backup_menu=false;
        self.library.confirm_copy=None;
        self.library.configurando=false;
        if pacotes!=0 {
            self.library.fila_explorer=arquivos.into();
            self.library.importados_explorer=0;
            self.library.ignorados_explorer=0;
            // Aguarda a consolidação do arquivo aberto antes de importar outro de mesmo nome.
            self.transition(Next::Importar);
        } else {
            self.carregar_imagens(arquivos,vec![],pos);
        }
    }
    fn proximo_arquivo(&mut self) {
        if let Some(p)=self.library.fila_explorer.pop_front(){
            self.start_backup(p,false);
        }
    }
    // Exportação individual em segundo plano, incluindo a mídia.
    pub fn export_board(&mut self, path: PathBuf, dest: PathBuf) {
        self.message = None;
        let fundo=self.fundo_salvo(&path);
        self.library.job = Some(media::spawn(move || {
            storage::export_one(&path, &dest,fundo)?;
            Ok(Done::BackupExport)
        }));
    }
    pub fn start_backup(&mut self, path: PathBuf, export: bool) {
        let folder = self.library.folder.clone();
        let fundos=self.settings.fundos.clone();
        let padrao=self.settings.cores_quadro[0];
        let progress = Arc::new(storage::backup::Progress::default());
        self.library.backup_progress = Some(progress.clone());
        self.library.backup_seen = usize::MAX;
        self.message = None;
        self.library.job = Some(media::spawn(move || {
            if export {
                storage::backup::exportar_cores(&folder, &path, &progress, |p|
                    Some(fundos.get(&Self::chave_fundo(p)).copied().unwrap_or(padrao)))?;
                Ok(Done::BackupExport)
            } else {
                Ok(Done::BackupImport(storage::backup::inspect(
                    &path, &folder, &progress,
                ).map_err(|e|anyhow::anyhow!("Falha ao importar · {e:#}"))?))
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
        self.message=None;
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
        self.library.abertura_quadro=Some(Instant::now());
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
        self.library.configurando=false;
        self.origem_corda=None; self.pinos_area.clear();
        self.destino_corda=None;
        self.elemento_pinos=None;
        let old = std::mem::take(&mut self.path);
        self.selected.clear();
        self.selection = None;
        if !matches!(next, Next::Rename(_)) {
            self.detail=Default::default();
            self.bitmaps.clear();
            self.assets.clear();
            self.editor = Editor::default();
        }
        match next {
            Next::Quit => self.library.closing = true,
            Next::Home => self.refresh(),
            Next::Importar => self.proximo_arquivo(),
            Next::Open(p) => self.load_async(p),
            Next::Rename(p) => {
                let mut history_assets = self.assets.clone();
                self.library.job = Some(media::spawn(move || {
                    let err = storage::operate(&old, Operation::Rename(p.clone())).err();
                    let path = if err.is_some() { old.clone() } else { p };
                    let (db, state, live) = Storage::open(&path)?;
                    // O fechamento removeu a mídia usada só por ações de desfazer.
                    history_assets.retain(|id, _| !live.contains_key(id));
                    if !history_assets.is_empty() {
                        db.save(state, history_assets)?;
                    }
                    Ok(Done::Renamed(old, path, db, err))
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
        self.library.image_loading=true;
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
        self.carregar_imagens(files,bytes,pos);
    }
    fn carregar_imagens(&mut self,files:Vec<PathBuf>,bytes:Vec<Vec<u8>>,pos:Point) {
        self.cancel_gesture();
        self.library.image_loading=true;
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
            // A tarefa continua na outra thread. Só a apresentação aguarda o indicador.
            if self.settings.animacoes && l.abertura_quadro.is_some_and(|t| t.elapsed().as_millis()<250) {return false;}
            l.abertura_quadro=None;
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
            l.image_loading=false;
            l.backup_progress = None;
            let reopen_copies = std::mem::take(&mut l.reopen_copies);
            match job {
                Err(e) => {
                    self.library.fila_explorer.clear();
                    self.library.fotos_explorer.clear();
                    self.library.importados_explorer=0;
                    self.library.ignorados_explorer=0;
                    self.error(e);
                    if self.home() {
                        self.refresh();
                    }
                }
                Ok(Done::Alterado(origem,destino,copia))=>{
                    self.transferir_fundo(&origem,destino.as_deref(),copia);
                    self.refresh();
                }
                Ok(Done::Renamed(old,path, db, err)) => {
                    if err.is_none(){self.transferir_fundo(&old,Some(&path),false);}
                    self.path = path;
                    self.storage = Some(db);
                    self.sync_ropes();
                    if let Some(e) = err {
                        self.error(e);
                    }
                }
                Ok(Done::Refresh) => self.refresh(),
                Ok(Done::BackupExport) => {
                    self.library.confirmed = Some(Instant::now());
                }
                Ok(Done::BackupImport(import)) => self.continue_backup(import, None),
                Ok(Done::BackupApplied(mut import, result)) => {
                    if !import.fundos.is_empty() {
                        for (p,c) in import.fundos.drain(..) {
                            self.settings.fundos.insert(Self::chave_fundo(&p),c);
                        }
                        write_settings(&self.library.folder,&self.settings);
                    }
                    if let Err(e) = result {
                        self.error(format!("Falha ao importar · {e:#} · Já importados: {}",import.applied));
                        self.library.backup_import = Some(import);
                    } else if import.current(&self.library.folder).is_some() {
                        self.library.backup_import = Some(import);
                    } else {
                        self.library.importados_explorer+=import.applied;
                        self.library.ignorados_explorer+=import.index-import.applied;
                        if !self.library.fila_explorer.is_empty() {
                            self.proximo_arquivo();
                            return true;
                        }
                        let feitos=std::mem::take(&mut self.library.importados_explorer);
                        let pulados=std::mem::take(&mut self.library.ignorados_explorer);
                        self.refresh();
                        // Decidir manter o local ou ignorar não publica nenhum arquivo.
                        self.avisar(if feitos==0 {
                            "Nenhum quadro importado. Arquivos locais preservados.".into()
                        } else {
                            format!("Importação concluída · Importados: {feitos} · Ignorados: {pulados}")
                        },36);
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
                        if !self.library.fotos_explorer.is_empty() {
                            let fotos=std::mem::take(&mut self.library.fotos_explorer);
                            self.import(fotos,self.view()/2.);
                        }
                    }
                    Err(e) => {
                        self.library.fotos_explorer.clear();
                        self.error(e);
                        self.refresh();
                    }
                },
                // Só cria o quadro na biblioteca depois de validar todas as fotos.
                Ok(Done::Imported(images,_)) if self.home()=>{
                    self.library.fotos_explorer=images;
                    self.load_async(path_for_new(&self.library.folder));
                }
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
                        self.library.fila_explorer.clear();
                        self.storage = Some(db);
                        // Um checkpoint pode falhar depois da limpeza de mídias órfãs.
                        self.persist(self.assets.clone());
                        self.sync_ropes();
                        self.library.quit_after = false;
                        self.error(e);
                    }
                },
            }
            if reopen_copies {
                match storage::backup::copies(&self.library.folder) {
                    Ok(list) => self.library.automatic = list,
                    Err(err) => self.error(err),
                }
                self.library.backup_menu = true;
                let (_, rows) = self.copy_panel();
                self.library.page = self.library.page.min(self.library.automatic.len().saturating_sub(1) / rows);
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
            (r.bottom - 10.).min(self.view().y as f32 - 279.).max(30.),
            196.,
            255.,
        )
    }
    // Solicita a URL do trecho selecionado.
    pub(super) fn link_prompt(&mut self, value: String) {
        self.prompt(Dialog::Link, value);
    }
    fn cancelar_importacao(&mut self) {
        self.library.fila_explorer.clear();
        self.library.importados_explorer=0;
        self.library.ignorados_explorer=0;
        self.library.backup_import=None;
        self.refresh();
    }
    // O único destino é a página de composição. Nenhum dado do quadro compõe a URL.
    pub(super) fn pedir_feedback(&mut self) {
        self.library.configurando=false;
        self.menu=false;
        self.prompt(Dialog::Feedback,String::new());
    }
    pub(super) fn botao_feedback(r:BoxF,_deslocamento:f32)->BoxF {
        rect(r.left+8.,r.bottom-42.,300.,36.)
    }
    pub(super) fn desenhar_feedback(&self,b:BoxF,p:Point) {
        let g=&self.graphics;
        if inside(p,b) {g.hover_round(b);}
        self.theme.text(g,"Enviar feedback",rect(b.left+10.,b.top,220.,36.),0,0xffffff);
        g.chalk_scaled(b.left+272.,b.top+18.,33,0xf5f5f5,1.,0.84);
    }
    // Substituir o comando de outra cópia exige confirmação do caminho registrado.
    pub(super) fn pedir_associacao(&mut self)->Result<()> {
        if let Some(dono)=crate::window::outra_instalacao()? {
            self.associated=false;
            self.confirmar_associacao(dono);
            return Ok(())
        }
        self.aplicar_associacao(!self.associated,None)
    }
    pub(super) fn confirmar_associacao(&mut self, dono:String) {
        let caminho=dono.strip_prefix('"').and_then(|s|s.split_once('"')).map_or(&*dono,|(p,_)|p).to_owned();
        self.prompt(Dialog::Associar(dono),caminho);
    }
    fn aplicar_associacao(&mut self,ativar:bool,dono:Option<&str>)->Result<()> {
        crate::window::associate(ativar,dono)?;
        let on=crate::window::associated()?;
        self.animar_opcao(5,self.associated as u8 as f32);
        self.associated=on;
        Ok(())
    }
    // Solicita o tamanho da fonte.
    pub(super) fn size_prompt(&mut self, value: u16) {
        self.prompt(Dialog::Size, value.to_string());
    }
    // Prepara o diálogo com o valor inicial.
    fn prompt(&mut self, dialog: Dialog, value: String) {
        let l = &mut self.library;
        l.input = value.encode_utf16().collect();
        l.name_edit=names::NameEdit::new(l.input.len());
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
        if self.ajuda_aberta(){if c==27 {self.tecla_ajuda(27);} return}
        if self.png.open {
            if c == 27 {
                self.cancel_png(false);
            }
            return;
        }
        if self.cropping() {
            return;
        }
        if self.library.configurando && c==27 {self.library.configurando=false;return}
        if self.library.backup_menu && c == 27 {
            self.library.backup_menu = false;
            self.library.confirm_copy = None;
            return;
        }
        if self.library.backup_import.is_some() {
            if c == 27 {
                self.cancelar_importacao();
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
        if matches!(self.library.dialog, Some(Dialog::Emoji(_))) { return; }
        if c == 13 {
            if let Err(e) = self.submit() {
                self.error(e);
            }
            return;
        }
        if matches!(self.library.dialog, Some(Dialog::Delete(_) | Dialog::Associar(_) | Dialog::Feedback)) {
            return;
        }
        if self.naming() {
            if c==8 {self.name_key(8,false,false)}
            else if c>=32 && c!=127 {self.name_char(c)}
            return;
        }
    }
    // Valida e confirma o diálogo ativo.
    fn submit(&mut self) -> Result<()> {
        let l = &self.library;
        let text = String::from_utf16(&l.input)?;
        match l.dialog.as_ref().unwrap() {
            Dialog::Feedback => {
                self.open_url=Some("https://github.com/andrealvesjacintho/Nexo/issues/new".into());
            }
            Dialog::Associar(dono)=>self.aplicar_associacao(true,Some(&dono.clone()))?,
            Dialog::Link => {
                self.apply_link(&text)?;
                self.avisar(if text.trim().is_empty() {"Link removido"}else{"Link adicionado"}.to_owned(),17);
            },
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
    // A chave relativa mantém a biblioteca portátil sem gravar dados extras no quadro.
    pub(super) fn chave_fundo(p:&Path)->String {
        p.file_name().unwrap_or_default().to_string_lossy().to_lowercase()
    }
    pub(super) fn fundo_salvo(&self,p:&Path)->crate::model::Ink {
        self.settings.fundos.get(&Self::chave_fundo(p)).copied().unwrap_or(self.settings.cores_quadro[0])
    }
    fn transferir_fundo(&mut self,p:&Path,dest:Option<&Path>,copia:bool){
        let cor=self.fundo_salvo(p);
        if !copia {self.settings.fundos.remove(&Self::chave_fundo(p));}
        if let Some(d)=dest {self.settings.fundos.insert(Self::chave_fundo(d),cor);}
        write_settings(&self.library.folder,&self.settings);
    }
    // Agenda a operação da biblioteca sem bloquear a janela.
    fn operation(&mut self, p: PathBuf, op: Operation) {
        self.library.job = Some(media::spawn(move || {
            let (dest,copia)=match &op {Operation::Rename(d)=>(Some(d.clone()),false),Operation::Duplicate(d)=>(Some(d.clone()),true),Operation::Delete=>(None,false)};
            storage::operate(&p, op)?;
            Ok(Done::Alterado(p,dest,copia))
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
        let height = if matches!(self.library.dialog, Some(Dialog::Emoji(_))) { 408. } else { 180. };
        let width = if matches!(self.library.dialog, Some(Dialog::Size)) { 216. } else { 430. };
        rect(
            (self.view().x as f32 - width) / 2.,
            (self.view().y as f32 - height) / 2.,
            width,
            height,
        )
    }
    // Os campos e os alvos dos ícones acompanham a largura da janela de tamanho.
    fn dialog_field(&self) -> BoxF {
        let b = self.dialog_box();
        rect(b.left + 24., b.top + 56., b.right - b.left - 48., 42.)
    }
    fn dialog_actions(&self, b: BoxF) -> [BoxF; 2] {
        let y = b.top + 122.;
        if matches!(self.library.dialog, Some(Dialog::Size)) {
            let width = (b.right - b.left - 60.) / 2.;
            [rect(b.left + 24., y, width, 38.), rect(b.right - 24. - width, y, width, 38.)]
        } else {
            [rect(b.left + 180., y, 105., 38.), rect(b.left + 294., y, 112., 38.)]
        }
    }
    // Encaminha cliques para a biblioteca e a navegação.
    pub fn nav_click(&mut self, p: Point, double: bool) -> bool {
        if self.clique_ajuda(p){return true}
        if self.png.open {
            self.png_click(p);
            return true;
        }
        if self.cropping() {
            return false;
        }
        self.tip.motion(false);
        if self.home() && self.controles_inicio(p){return true}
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
            if matches!(self.library.dialog, Some(Dialog::Emoji(_))) {
                if let Some((_, id)) = ICONS.iter().enumerate().find(|(i,_)| inside(p, icon_slot(r,*i))) {
                    self.library.input = format!("nexo:{}", id).encode_utf16().collect();
                    if let Err(err) = self.submit() { self.error(err); }
                } else if !inside(p, r) || inside(p, rect(r.right - 48., r.top, 48., 48.)) {
                    self.library.dialog = None;
                }
                return true;
            }
            if self.name_field_at(p) {
                self.name_press(p,double);
                return true
            }
            // Apenas edição de campos aceita confirmação implícita.
            let edited = !inside(p, r)
                && matches!(
                    self.library.dialog,
                    Some(Dialog::Size | Dialog::Link | Dialog::Rename(_) | Dialog::Emoji(_))
                );
            let [cancelar, confirmar] = self.dialog_actions(r);
            if edited || inside(p, confirmar) {
                if let Err(e) = self.submit() {
                    self.error(e);
                }
            } else if !inside(p, r) || inside(p, cancelar) {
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
            if inside(p,rect(r.left+6.,r.top+5.,184.,245.)) {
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
                    5 => self.library.board_export = Some(path),
                    6 => self.prompt(Dialog::Delete(path), title),
                    _ => {}
                }
            }
            return true;
        }
        if inside(p, self.isqueiro()) {
            self.request_quit();
            return true;
        }
        if inside(p,self.botao_inicio(1)) {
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
        g.fill(rect(64., 25., 1., 26.), rgb(g.ui(0x262626)));
        t.text(g, &name(&self.path), rect(80., 15., 202., 46.), 1, 0xfafafa);
        let (undo, redo) = self.editor.history_available();
        g.icon(316., 38., 5, if undo { 0xf5f5f5 } else { 0x909090 });
        g.icon(356., 38., 6, if redo { 0xf5f5f5 } else { 0x909090 });

    }
    // Desenha os diálogos sobre o conteúdo.
    pub(super) fn overlay(&self) {
        if self.png.open {
            self.draw_png();
            return;
        }
        let g = &self.graphics;
        let t = &self.theme;
        let opacidade=self.carga.amount();
        if opacidade>0. {
            let x=self.view().x as f32/2.;
            let y=self.carga_y;
            let tempo=self.library.loading_since.map_or(0.,|at|at.elapsed().as_secs_f32());
            // A camada desaparece no mesmo ponto mesmo após a troca de tela.
            unsafe {g.context.PushLayer(&windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS1 {
                contentBounds:rect(x-36.,y-36.,72.,72.),opacity:opacidade,..Default::default()
            },None);}
            // Preserva o tema ativo no disco e nos pontos durante toda a transição.
            let fade=if self.settings.animacoes {0.92+0.08*(tempo*5.).cos()}else{1.};
            if self.library.image_loading {
                let phase=if self.settings.animacoes {tempo*5.}else{0.};
                for k in 0..12 {
                    let a=phase-k as f32*std::f32::consts::PI/6.;
                    let v=if g.claro.get() {25+17*k} else {255-17*k};
                    g.dot(x+30.*a.cos(),y+30.*a.sin(),3.,v*0x010101);
                }
            }
            g.panel_radius(rect(x - 22., y - 22., 44., 44.), self.settings.grain, 22.);
            g.chalk_alpha(x, y, 10, 0xffffff, fade);
            unsafe {g.context.PopLayer();}
        }
        if let Some(dialog) = &self.library.dialog {
            let r = self.dialog_box();
            let x = r.left;
            let y = r.top;
            let _anim = self.expandir(abertura::Painel::Dialogo,r);
            g.fill(
                rect(0., 0., self.view().x as f32, self.view().y as f32),
                color(0., 0., 0., 0.7),
            );
            g.panel(r, self.settings.grain);
            if matches!(dialog, Dialog::Emoji(_)) {
                t.text(g, "Ícone do quadro", rect(x + 24., y + 10., 300., 38.), 5, 0xffffff);
                g.icon(r.right - 24., y + 24., 20, 0xffffff);
                for (i, &id) in ICONS.iter().enumerate() {
                    let b = icon_slot(r, i);
                    g.round(b, 6., if inside(self.cursor,b) {0x373737} else {0x202020}, 0);
                    g.chalk(b.left + 19.5, b.top + 20., id, 0xffffff);
                }
                return;
            }
            let title = match dialog {
                Dialog::Feedback => "Enviar feedback",
                Dialog::Link => "Insira uma URL",
                Dialog::Size => "Tamanho da fonte",
                Dialog::New => "Novo quadro",
                Dialog::Rename(_) => "Renomear quadro",
                Dialog::Emoji(_) => "Ícone do quadro",
                Dialog::Associar(_) => "Trocar a instalação que abre .nexo?",
                Dialog::Delete(_) => "Excluir o quadro permanentemente?",
            };
            let margem=if matches!(dialog,Dialog::Feedback) {g.chalk_scaled(x+34.,y+31.,33,0xffffff,1.,0.84); 54.} else {24.};
            t.text(g, title, rect(x + margem, y + 12., r.right - x - margem - 16., 38.), 5, 0xffffff);
            let [cancelar, confirmar] = self.dialog_actions(r);
            if matches!(dialog,Dialog::Feedback) {
                t.text(g,"Seu relato no GitHub pode ficar público. Evite dados pessoais e capturas privadas. Você decide o que enviar.",rect(x+24.,y+44.,382.,66.),7,0xe5e5e5);
                let abrir = confirmar;
                g.round(cancelar,8.,if inside(self.cursor,cancelar){0x343434}else{0x222222},0);
                g.icon(x + 233., y + 141., 20, 0xffffff);
                g.round(abrir,8.,if inside(self.cursor,abrir){0xd0d0d0}else{0xf5f5f5},0);
                g.icon(x + 350., y + 141., 22, 0x111111);
                return;
            }
            g.round(self.dialog_field(),6.,0x060606,0x262626);
            if inside(self.cursor,cancelar) {g.hover_round(cancelar);}
            if matches!(dialog,Dialog::Associar(_)) {
                let registrado=String::from_utf16_lossy(&self.library.input);
                t.text(g,&format!("Instalação atual · {registrado}"),rect(x+32.,y+52.,366.,50.),7,0xffffff);
            } else if self.naming() {self.draw_name()} else {t.text(
                g,
                &String::from_utf16_lossy(&self.library.input),
                rect(x + 34., y + 56., 360., 42.),
                1,
                0xffffff,
            );}
            g.icon(((cancelar.left + cancelar.right) * 0.5).round(), y + 141., 20, 0xffffff);
            g.round(
                confirmar,
                7.,
                if inside(self.cursor,confirmar) {0xdddddd} else {0xffffff},
                0,
            );
            g.icon((confirmar.left + confirmar.right) * 0.5, y + 141., 22, 0x111111);
        }
    }
    // Renderiza cartões e controles da biblioteca.
    pub(super) fn lighter_playing(&self) -> bool {
        self.library.lighter_slide.start.is_some()
            || self.library.lighter_since.is_some_and(|at| at.elapsed().as_secs() < 7)
    }

    pub(super) fn update_lighter(&mut self) {
        if !self.settings.animacoes {self.library.lighter_slide=Default::default(); self.library.lighter_since=None;return;}
        let hover = self.home() && self.biblioteca_livre() && inside(self.cursor, self.isqueiro());
        let slide = &mut self.library.lighter_slide;
        if hover != slide.open {
            slide.flip();
        }
        slide.tick();
        if hover {
            self.library.lighter_since.get_or_insert_with(Instant::now);
        } else if slide.start.is_none() {
            self.library.lighter_since = None;
        }
    }

    fn draw_lighter(&self) {
        let g = &self.graphics;
        let art = self.library.lighter_art.get_or_init(|| Some((
            g.decode_bitmap(include_bytes!("../../../recursos/icones/isqueiro.png")).ok()?.0,
            g.decode_bitmap(include_bytes!("../../../recursos/icones/isqueiro_fogo.png")).ok()?.0,
            g.decode_bitmap(include_bytes!("../../../recursos/icones/isqueiro_preto.png")).ok()?.0,
        )));
        let Some((lighter, branca, preta)) = art else { return };
        // Os dois atlas têm a mesma sequência e o mesmo ponto de ignição.
        let flame=if g.claro.get(){preta}else{branca};
        // O isqueiro cresce para cima e para a esquerda até a ponta da folha.
        let t = self.library.lighter_slide.amount();
        let side = 39. + 9. * t;
        let b = rect(self.deslocamento_marca()+132. - side, 84. - side * 0.8, side, side);
        let hover = self.library.lighter_since;
        if g.claro.get() {
            // Mesma silhueta e pivô do fogo, com tinta escura no tema claro.
            g.chalk_scaled(b.left+side/2.,b.top+side/2.,28,0xffffff,0.65+0.35*t,side/28.);
        } else {g.bitmap(lighter, b, 0.25 + 0.75 * t);}
        if let Some(at) = hover {
            // Os 21 quadros preservam o alfa e a cadência de 3 fps do WEBM.
            let n = (at.elapsed().as_millis() * 3 / 1000).min(20) as usize;
            let src = rect((n % 7) as f32 * 144., (n / 7) as f32 * 144., 144., 144.);
            unsafe {
                g.context.DrawBitmap(flame, Some(&b), t,
                    windows::Win32::Graphics::Direct2D::D2D1_INTERPOLATION_MODE_LINEAR,
                    Some(&src), None);
            }
        }
    }

    pub(super) fn draw_library(&self) {
        let g = &self.graphics;
        let t = &self.theme;
        let w = self.view().x as f32;
        g.begin();
        g.claro.set(self.settings.claro);
        if self.settings.claro {g.fill(rect(0.,0.,w,self.view().y as _),rgb(0xeeeeee));}
        for (i, card) in self.library.cards.iter().enumerate() {
            let r = self.card_box(i);
            if r.bottom < 135. || r.top > self.view().y as f32 {
                continue;
            }
            g.round(
                r,
                12.,
                0x101010,
                if self.biblioteca_livre() && self.cursor.y>=135. && inside(self.cursor, r) {
                    0x787878
                } else {
                    0x262626
                },
            );
            let width = r.right - r.left;
            let cx = r.left + width / 2.;
            let cy = r.top + 80.;
            let fundo=self.fundo_salvo(&card.path);
            let canal=|n:u32| ((((fundo.rgb>>n)&255) as f32*fundo.alpha.clamp(0.,1.)).round() as u32)<<n;
            g.round_raw(
                rect(r.left + 7., r.top + 7., width - 14., 147.),
                8.,
                canal(16)|canal(8)|canal(0),
                0,
            );
            if let Some(bitmap) = card.art.get(&0) {
                let size = unsafe { bitmap.GetPixelSize() };
                let z = ((width - 20.) / size.width as f32).min(140. / size.height as f32);
                let dw = z * size.width as f32;
                let dh = z * size.height as f32;
                g.bitmap(bitmap, rect(cx - dw / 2., cy - dh / 2., dw, dh), 1.);
            } else if let Some(id) = card.emoji.strip_prefix("nexo:")
                .and_then(|s| s.parse::<usize>().ok()).filter(|id| ICONS.contains(id) || (50..=54).contains(id)) {
                // Escolhe o contraste pelo fundo composto da capa, independentemente do tema.
                let cor=contraste_capa(canal(16)|canal(8)|canal(0));
                g.chalk_scaled(cx, cy, id, cor, 1., 2.);
            } else if !card.emoji.is_empty() {
                t.text(
                    g,
                    &card.emoji,
                    rect(cx - 22., cy - 30., 90., 60.),
                    3,
                    0xffffff,
                );
            } else if !card.board.images.is_empty() {
                g.claro.set(false);
                let (a, b) = (card.board.min, card.board.max);
                let z =
                    ((width - 48.) as f64 / (b.x - a.x).max(1.)).min(119. / (b.y - a.y).max(1.));
                let map = |p: Point| Point::new(cx as f64, cy as f64) + (p - (a + b) / 2.) * z;
                for &(asset, start, end, opacity, angle, ref item) in &card.board.images {
                    g.oriented(Frame::new(map(start), map(end) - map(start), angle), || {
                        let bounds = area(map(start), map(end));
                        match item {
                            MiniItem::Photo(crop, radius) => {
                                if let Some(pic) = card.art.get(&asset) {
                                    g.photo(pic, bounds, opacity, *crop, *radius);
                                }
                            }
                            MiniItem::Caption(i) => {
                                if i.polaroid() && let Some(pic)=card.art.get(&asset){g.photo(pic,self.moldura_foto(i,bounds),opacity,i.crop,i.raio_visivel());}
                                self.draw_caption(i, bounds, z as f32, Frame::new(map(start), map(end) - map(start), angle), true);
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
                for &(pos, c, tamanho, opacidade) in &card.board.pins {
                    let p = map(pos);
                    // Usa a mesma projeção e textura do editor, sem raio mínimo.
                    let largura = tamanho * z;
                    let altura = largura * Pin::HEIGHT / Pin::WIDTH;
                    g.bitmap(&self.tinted_pin(c), rect(p.x as _, p.y as _, largura as _, altura as _), opacidade);
                }
            } else {
                g.icon(cx, cy, 2, 0x676767);
            }
            g.claro.set(self.settings.claro);
            t.text(
                g,
                &name(&card.path),
                rect(r.left + 18., r.bottom - 53., width - 75., 52.),
                1,
                0xffffff,
            );
            g.icon(r.right - 27., r.bottom - 26., 10, 0xd0d0d0);
        }
        g.fill(rect(0., 0., w, 134.), rgb(if self.settings.claro {0xeeeeee}else{0}));
        // O cabeçalho compartilha o acabamento e a preferência de granulação da lateral.
        g.panel(rect(-12., -12., w + 24., 124.), self.settings.grain);
        // Inclina a folha pelo centro, sincronizada com a chama.
        let turn = -18. * self.library.lighter_slide.amount() as f64;
        let dx=self.deslocamento_marca();
        let logo = Frame::new(Point::new(50.+dx as f64, 27.), Point::new(44., 44.), turn);
        g.oriented(logo, || {
            g.chalk(72.+dx, 49., 18, 0);
        });
        self.draw_lighter();
        self.desenhar_inicio();
        if let Some(i) = self.library.menu {
            let r = self.menu_box(i);
            let _anim=self.expandir(abertura::Painel::Menu,r);
            g.panel(r, self.settings.grain);
            for (j, label) in [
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
                let row = rect(r.left + 6., r.top + 5. + 35. * j as f32, 184., 35.);
                if !self.modal() && !self.busy() && inside(self.cursor, row) {
                    g.round(row, 5., 0x242424, 0);
                }
                t.text(
                    g,
                    label,
                    rect(row.left + 10., row.top, 170., 35.),
                    0,
                    0xffffff,
                );
            }
        }
        self.backup_draw();
        self.overlay();
        self.desenhar_ajuda();
        self.desenhar_aviso();
        g.revelar(if self.transicoes[11].1.start.is_some(){self.transicoes[11].1.amount()}else{1.});
        self.transicao_saida();
        self.draw_feedback();
        self.draw_local_pointer();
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
            MiniItem::Photo(..) => 10,
            MiniItem::Caption(i) => i.text.as_ref().unwrap().note,
            MiniItem::Line(s) => 20 + s.heads,
            MiniItem::Pin => 30,
            MiniItem::Drawing(_) => 40,
        })
        .collect();
    assert_eq!(kinds, [10, 0, 1, 3, 20, 21, 30, 40]);
    assert_eq!(m.cords.len(), 1);
    assert_eq!(m.pins.len(), 2);
    assert_eq!(m.pins[1].2, b.image(pin).unwrap().pin.as_ref().unwrap().size);
    let foto = b.images[0].id;
    if b.image(foto).unwrap().pin.is_none() { b.toggle_pin(foto); }
    let extra = b.adicionar_pino(foto, Pin { color:0xabcdef, ..Pin::default() }).unwrap();
    b.connect(extra, pin).unwrap();
    let mini = Miniature::new(&b);
    assert_eq!(mini.cords.len(), 2);
    assert!(mini.pins.iter().any(|p| p.1 == 0xabcdef));
}

#[path="edicao_nome.rs"]
mod names;

// Áreas da biblioteca compartilham a geometria com os cliques.
impl App {
    pub fn name_field_at(&self,p:Point)->bool {
        self.naming() && inside(p, self.dialog_field())
    }
    pub(super) fn library_hint(&self,p:Point)->Option<(BoxF,&'static str)> {
        if self.ajuda_aberta(){return None}
        if self.home()&&!self.modal()&&inside(p,self.botao_inicio(3)){return Some((self.botao_inicio(3),"Ajuda"))}
        if let Some(dialog)=&self.library.dialog {
            let r=self.dialog_box();
            if matches!(dialog,Dialog::Emoji(_)) {
                for i in 0..ICONS.len() {
                    let b=icon_slot(r,i);
                    if inside(p,b) {return Some((b,"Usar este ícone"))}
                }
                let x=rect(r.right-44.,r.top+4.,40.,40.);
                return inside(p,x).then_some((x,"Fechar"))
            }
            let [cancelar, confirmar] = self.dialog_actions(r);
            return [(cancelar,"Cancelar"),(confirmar,if matches!(dialog,Dialog::Feedback){"Abrir GitHub"}else{"Confirmar"})].into_iter().find(|(b,_)|inside(p,*b))
        }
        if !self.home() {return None}
        if inside(p,self.botao_inicio(0)) && !self.modal(){return Some((self.botao_inicio(0),"Configurações"))}
        if self.library.configurando {
            let dx=self.deslocamento_config();
            return self.dica_config(p-Point::new(dx as f64,0.)).map(|(mut b,txt)| {
                b.left+=dx; b.right+=dx; (b,txt)
            });
        }
        if let Some(i)=self.library.menu {
            let r=self.menu_box(i);
            return inside(p,r).then_some((r,""))
        }
        if let Some(hit)=self.backup_hint(p) {return Some(hit)}
        if self.modal() || self.cloud_open() {return None}
        if inside(p,self.isqueiro()) {
            // Centraliza a dica no isqueiro expandido, preservando a área de clique.
            let mut anchor=self.isqueiro();
            anchor.left-=10.;
            anchor.right-=11.;
            return Some((anchor,"Fechar o Nexo"))
        }
        let add=self.botao_inicio(1);
        if inside(p,add) {return Some((add,"Novo quadro"))}
        if p.y>=135. {
            for i in 0..self.library.cards.len() {
                let r=self.card_box(i);
                if inside(p,r) {
                    let more=rect(r.right-48.,r.bottom-48.,48.,48.);
                    return Some(if inside(p,more) {(more,"Opções do quadro")} else {(r,"")})
                }
            }
        }
        None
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

#[cfg(test)] include!("../../../testes/revisao_visual.rs");
