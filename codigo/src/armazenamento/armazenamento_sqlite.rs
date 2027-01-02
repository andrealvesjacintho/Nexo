//! Persistência SQLite isolada do editor.
use crate::{
    camera::Camera,
    model::{Board, Id},
};
use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;
use std::{
    collections::HashMap,
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::Duration,
};

const VERSION: i64 = 15;
const CHUNK_SIZE: usize = 1024 * 1024;
pub type Asset = Arc<Vec<u8>>;
pub type Assets = HashMap<Id, Asset>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub board: Board,
    pub camera: Camera,
}
impl Default for State {
    // Define os valores iniciais compatíveis com o formato.
    fn default() -> Self {
        Self {
            board: Board::default(),
            camera: Camera::default(),
        }
    }
}

pub struct Database {
    backup: Option<String>,
    conn: Connection,
}
impl Database {
    // Abre os recursos locais e propaga falhas de inicialização.
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_secs(3))?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version > VERSION {
            bail!("Arquivo .nexo de uma versão mais recente.");
        }
        if version == 0 {
            let tables: i64 = conn.query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type='table'",
                [],
                |r| r.get(0),
            )?;
            if tables != 0 {
                bail!("O arquivo não é um quadro Nexo.");
            }
            conn.execute_batch("BEGIN; CREATE TABLE document (id INTEGER PRIMARY KEY CHECK(id=1), json BLOB NOT NULL);
                CREATE TABLE media (asset_id INTEGER NOT NULL, part INTEGER NOT NULL, bytes BLOB NOT NULL,
                    PRIMARY KEY(asset_id,part)) WITHOUT ROWID;
                PRAGMA user_version=1; COMMIT;")?;
        }
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA wal_autocheckpoint=0;",
        )?;
        Ok(Self { conn, backup: None })
    }
    // Recupera o estado e as mídias do SQLite.
    pub fn load(&self) -> Result<(State, Assets)> {
        let data: Option<Vec<u8>> = self
            .conn
            .query_row("SELECT json FROM document WHERE id=1", [], |r| r.get(0))
            .optional()?;
        let state = match data {
            Some(data) => serde_json::from_slice::<State>(&data).context("Quadro inválido")?,
            None => State::default(),
        };
        let mut assets = Assets::new();
        for image in &state.board.images {
            if image.asset == 0 || assets.contains_key(&image.asset) {
                continue;
            }
            let mut stmt = self
                .conn
                .prepare("SELECT part,bytes FROM media WHERE asset_id=?1 ORDER BY part")?;
            let mut rows = stmt.query([image.asset])?;
            let mut bytes = Vec::new();
            let mut part = 0i64;
            while let Some(row) = rows.next()? {
                let index: i64 = row.get(0)?;
                if index != part {
                    bail!("Mídia incompleta no quadro.");
                }
                let chunk: Vec<u8> = row.get(1)?;
                bytes.extend(chunk);
                part += 1;
            }
            if bytes.is_empty() {
                bail!("Mídia ausente no quadro.");
            }
            // Corrige apenas cabeçalhos antigos com máscaras duplicadas.
            if bytes.starts_with(b"BM")
                && bytes.get(10..14) == Some(&138u32.to_le_bytes())
                && let Ok(fixed) = crate::clipboard::dib_to_bmp(&bytes[14..])
                && fixed[10..14] == 150u32.to_le_bytes()
            {
                bytes = fixed;
            }
            assets.insert(image.asset, Arc::new(bytes));
        }
        if !state.camera.zoom.is_finite()
            || !(Camera::MIN_ZOOM..=Camera::MAX_ZOOM).contains(&state.camera.zoom)
        {
            bail!("Zoom inválido no quadro.");
        }
        state.board.validate()?;
        Ok((state, assets))
    }
    // Registra o estado e as mídias para recuperação.
    pub fn save(&mut self, state: &State, assets: &Assets) -> Result<()> {
        self.write_version(state, assets, 0)
    }
    // Protege também a abertura de um quadro que continha formas.
    fn write_version(&mut self, state: &State, assets: &Assets, removed: usize) -> Result<()> {
        let json = serde_json::to_vec(state)?;
        // Marcar v3 apenas quando o quadro exigir texto. Nunca rebaixar um arquivo v3.
        let previous: i64 = self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?;
        // Só promover quando a hierarquia ou os eixos precisam ser persistidos.
        // Leitores antigos descartariam os vínculos suspensos ao salvar.
        let required = if state.board.images.iter().any(|i| !i.pinos_extras.is_empty()) {
            15
        } else if state.board.images.iter().any(|i|
            i.camada!=3 || i.text.iter().chain(i.legenda_oculta.iter()).any(|t| !t.alinhamentos.is_empty())
        ) { 14 } else if state.board.images.iter().any(|i|i.polaroid() || i.legenda_oculta.is_some()){13} else if !state.board.dormant.is_empty() || state.board.images.iter().any(|i| i.inactive_pin.is_some()) {
            12
        } else if state.board.images.iter().any(|i| i.corner_radius > 0.) {
            11
        } else if state.board.images.iter().any(|i| {
            i.text.as_ref().is_some_and(|t| t.other_background.is_some())
                || i.shape.is_some_and(|s| s.bend.is_some() || s.linked())
        }) {
            10
        } else if state
            .board
            .images
            .iter()
            .any(|i| i.group_angle != 0. || !i.inner.is_empty())
        {
            9
        } else if state
            .board
            .images
            .iter()
            .any(|i| i.crop.is_some() || i.drawing.is_some())
        {
            8
        } else if removed > 0 || state.board.images.iter().any(|i| i.shape.is_some()) {
            7
        } else if state.board.images.iter().any(|i| i.locked || i.group != 0) {
            6
        } else if state
            .board
            .images
            .iter()
            .any(|i| i.shape.is_some() || i.text.as_ref().is_some_and(|t| t.note == 3))
        {
            5
        } else if state.board.images.iter().any(|i| {
            i.text
                .as_ref()
                .is_some_and(|t| t.auto_size != 0 || t.note != 0)
        }) {
            4
        } else if state.board.images.iter().any(|i| i.text.is_some()) {
            3
        } else {
            2
        };
        // VACUUM INTO inclui o diário confirmado. Publicar sem substituir cópias existentes.
        if (previous < required || removed > 0)
            && required >= 3
            && self
                .conn
                .query_row("SELECT EXISTS(SELECT 1 FROM document)", [], |r| {
                    r.get::<_, bool>(0)
                })?
        {
            let path = PathBuf::from(self.conn.path().context("Quadro sem caminho")?);
            let from = previous.max(2);
            let mut backup = path.with_extension(format!("v{from}.bak.nexo"));
            for n in 1.. {
                if !backup.try_exists()? {
                    break;
                }
                backup = path.with_extension(format!("v{from}.bak.{n}.nexo"));
            }
            let tmp = backup.with_extension(format!("{}.parcial", std::process::id()));
            let file = File::create_new(&tmp)?;
            self.conn
                .execute(
                    "VACUUM INTO ?1",
                    [tmp.to_str().context("Caminho inválido")?],
                )
                .context("Falha ao copiar quadro anterior à migração")?;
            file.sync_all()?;
            drop(file);
            move_new(&tmp, &backup)?;
            self.backup = Some(backup.file_name().unwrap().to_string_lossy().into_owned());
        }
        let tx = self.conn.transaction()?;
        if previous < required {
            tx.pragma_update(None, "user_version", required)?;
        }
        for (&id, asset) in assets {
            for (index, bytes) in asset.chunks(CHUNK_SIZE).enumerate() {
                tx.execute(
                    "INSERT OR IGNORE INTO media VALUES (?1,?2,?3)",
                    params![id, index as i64, bytes],
                )?;
            }
        }
        tx.execute(
            "INSERT INTO document VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET json=excluded.json",
            [json],
        )?;
        tx.commit()?;
        Ok(())
    }
    // Consolida o diário SQLite e acusa bloqueios.
    pub fn checkpoint(&self) -> Result<()> {
        let (busy, _, _): (i64, i64, i64) =
            self.conn
                .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })?;
        if busy != 0 {
            bail!("Quadro em uso por outra sessão.");
        }
        Ok(())
    }
    // Reúne os dados confirmados no arquivo do quadro.
    pub fn consolidate(&mut self, state: &State, close: bool) -> Result<()> {
        if close {
            let used: std::collections::HashSet<_> =
                state.board.images.iter().map(|i| i.asset).collect();
            let ids: Vec<Id> = {
                let mut stmt = self.conn.prepare("SELECT DISTINCT asset_id FROM media")?;
                stmt.query_map([], |r| r.get(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?
            };
            let tx = self.conn.transaction()?;
            for id in ids {
                if !used.contains(&id) {
                    tx.execute("DELETE FROM media WHERE asset_id=?1", [id])?;
                }
            }
            tx.commit()?;
        }
        self.checkpoint()?;
        if close {
            self.conn.execute_batch("PRAGMA journal_mode=DELETE;")?;
        }
        Ok(())
    }
}

enum Request {
    Save(State, Assets),
    Flush(bool, mpsc::Sender<Result<(), String>>),
}

#[derive(Clone, Default)]
pub struct Status {
    pub backup: Option<String>,
    pub pending: usize,
    pub error: Option<String>,
}

/// A abertura exclusiva reserva o quadro para um editor.
/// Após uma falha, o Windows libera o identificador mesmo que reste o marcador.
struct BoardLock {
    #[cfg(windows)]
    path: PathBuf,
    handle: Option<File>,
}
impl BoardLock {
    // No Linux o marcador oculto é estável, evitando que outra instância bloqueie
    // um inode diferente durante a liberação. Ele não contém dados do quadro.
    #[cfg(unix)]
    fn acquire(path: &Path) -> Result<Self> {
        let mut nome = std::ffi::OsString::from(".");
        nome.push(path.file_name().context("Nome de quadro inválido")?);
        nome.push(".session");
        let handle = OpenOptions::new().read(true).write(true).create(true).truncate(false)
            .open(path.with_file_name(nome)).context("A pasta não permite gravação")?;
        handle.try_lock().context("Este quadro já está aberto")?;
        Ok(Self { handle: Some(handle) })
    }
    // Reserva o arquivo pelo identificador exclusivo do Windows.
    #[cfg(windows)]
    fn acquire(path: &Path) -> Result<Self> {
        let mut name = path.as_os_str().to_os_string();
        name.push(".session");
        let path = PathBuf::from(name);
        let handle = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .share_mode(0)
            .open(&path)
            .context("Este quadro já está aberto ou a pasta não permite gravação")?;
        Ok(Self {
            path,
            handle: Some(handle),
        })
    }
}
impl Drop for BoardLock {
    // Libera os recursos ao encerrar o proprietário.
    fn drop(&mut self) {
        self.handle.take();
        #[cfg(windows)]
        let _ = std::fs::remove_file(&self.path);
    }
}
pub struct Storage {
    _lock: Option<BoardLock>,
    sender: mpsc::Sender<Request>,
    status: Arc<Mutex<Status>>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Storage {
    // Abre os recursos locais e propaga falhas de inicialização.
    pub fn open(path: &Path) -> Result<(Self, State, Assets)> {
        let lock = BoardLock::acquire(path)?;
        let mut database = Database::open(path)?;
        let (mut state, assets) = database.load()?;
        let removed = state.board.retire_legacy();
        if removed > 0 {
            database.write_version(&state, &assets, removed)?;
            database.backup = None;
        }
        let initial = state.clone();
        let (sender, receiver) = mpsc::channel();
        let mut status_initial = Status::default();
        if removed > 0 {
            status_initial.backup = Some(format!(
                "{removed} formas antigas foram removidas; cópia salva ao lado"
            ));
        }
        let status = Arc::new(Mutex::new(status_initial));
        let shared = status.clone();
        let thread = thread::spawn(move || worker(database, initial, receiver, shared));
        Ok((
            Self {
                _lock: Some(lock),
                sender,
                status,
                thread: Some(thread),
            },
            state,
            assets,
        ))
    }
    // Registra o estado e as mídias para recuperação.
    pub fn save(&self, state: State, assets: Assets) -> Result<()> {
        self.status.lock().unwrap().pending += 1;
        self.sender
            .send(Request::Save(state, assets))
            .context("Serviço de salvamento indisponível")?;
        Ok(())
    }
    // Consulta o estado do salvamento.
    // Retira o nome da cópia após confirmar a migração.
    pub fn take_backup(&self) -> Option<String> {
        self.status.lock().unwrap().backup.take()
    }
    // Consulta a fila de gravação.
    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }
    // Solicita consolidação sem bloquear a interface.
    pub fn request_checkpoint(&self) -> Result<()> {
        let (tx, _) = mpsc::channel();
        self.sender
            .send(Request::Flush(false, tx))
            .context("Falha ao solicitar consolidação")
    }
    // Solicita a consolidação do salvamento pendente.
    pub fn flush(&mut self, close: bool) -> Result<()> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .send(Request::Flush(close, tx))
            .context("Serviço de salvamento indisponível")?;
        rx.recv()
            .context("Serviço de salvamento indisponível")?
            .map_err(anyhow::Error::msg)?;
        if close && let Some(thread) = self.thread.take() {
            thread
                .join()
                .map_err(|_| anyhow::anyhow!("Falha ao fechar quadro"))?;
        }
        if close {
            self._lock.take();
        }
        Ok(())
    }
}

// Processa o diário e as solicitações de consolidação.
fn worker(
    mut db: Database,
    mut last: State,
    rx: mpsc::Receiver<Request>,
    status: Arc<Mutex<Status>>,
) {
    let mut pending: Assets = Assets::new();
    let mut dirty = false;
    let mut saved_since_checkpoint = false;
    let mut count = 0;
    loop {
        let command = rx.recv_timeout(Duration::from_millis(600));
        let timed_out = matches!(&command, Err(mpsc::RecvTimeoutError::Timeout));
        let mut flush = None;
        match command {
            Ok(Request::Save(state, assets)) => {
                last = state;
                pending.extend(assets);
                dirty = true;
                count += 1;
            }
            Ok(Request::Flush(close, reply)) => {
                flush = Some((close, reply));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        let mut result = Ok(());
        if dirty {
            result = db.save(&last, &pending);
            if result.is_ok() {
                dirty = false;
                pending.clear();
                saved_since_checkpoint = true;
                let mut s = status.lock().unwrap();
                s.backup = s.backup.take().or_else(|| db.backup.take());
                s.pending = s.pending.saturating_sub(count);
                count = 0;
                s.error = None;
            }
        }
        if let Some((close, reply)) = flush {
            if result.is_ok() {
                result = db.consolidate(&last, close);
            }
            if result.is_ok() {
                saved_since_checkpoint = false;
                status.lock().unwrap().error = None;
            }
            let _ = reply.send(result.as_ref().map(|_| ()).map_err(|e| format!("{e:#}")));
            if close && result.is_ok() {
                break;
            }
        } else if saved_since_checkpoint && timed_out && result.is_ok() {
            result = db.checkpoint();
            if result.is_ok() {
                saved_since_checkpoint = false;
                status.lock().unwrap().error = None;
            }
        }
        if let Err(error) = result {
            status.lock().unwrap().error = Some(format!("{error:#}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Point;
    #[test]
    // Teste de regressão de persistência transacional e recuperação sqlite com verificação das condições esperadas.
    fn state_and_chunked_media_roundtrip_single_file() {
        let dir = tempfile::tempdir_in("target").unwrap();
        let path = dir.path().join("a.nexo");
        let mut state = State::default();
        let id = state
            .board
            .add_image(Point::new(1., 2.), Point::new(80., 60.));
        state.board.toggle_pin(id);
        let other = state
            .board
            .add_image(Point::new(200., 2.), Point::new(80., 60.));
        state.board.toggle_pin(other);
        state.board.connect(id, other).unwrap();
        let mut assets = Assets::new();
        assets.insert(id, Arc::new(vec![17; CHUNK_SIZE * 2 + 19]));
        assets.insert(other, Arc::new(vec![25; 10]));
        let (mut storage, _, _) = Storage::open(&path).unwrap();
        assert!(Storage::open(&path).is_err());
        storage.save(state.clone(), assets.clone()).unwrap();
        storage.flush(true).unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        let db = Database::open(&path).unwrap();
        let (loaded, media) = db.load().unwrap();
        assert_eq!(loaded, state);
        assert_eq!(media, assets);
    }
    #[test]
    // Teste de regressão de persistência transacional e recuperação sqlite com verificação das condições esperadas.
    fn committed_wal_is_recoverable_before_checkpoint() {
        let dir = tempfile::tempdir_in("target").unwrap();
        let path = dir.path().join("b.nexo");
        let mut db = Database::open(&path).unwrap();
        let mut state = State::default();
        state.camera.center = Point::new(-780., 500.);
        db.save(&state, &Assets::new()).unwrap();
        assert!(dir.path().join("b.nexo-wal").exists());
        let reopened = Database::open(&path).unwrap();
        assert_eq!(reopened.load().unwrap().0, state);
    }
}

#[cfg(test)]
mod interrupted_process {
    use super::*;
    use crate::camera::Point;

    #[test]
    #[ignore = "Helper launched by recovery test"]
    // Teste de regressão de persistência transacional e recuperação sqlite com verificação das condições esperadas.
    fn write_then_exit_without_destructors() {
        let path = std::env::var_os("NEXO_CRASH_TEST_BOARD").expect("test path");
        let mut db = Database::open(Path::new(&path)).unwrap();
        let mut state = State::default();
        let id = state
            .board
            .add_image(Point::new(8., 17.), Point::new(200., 100.));
        state.board.toggle_pin(id);
        let mut assets = Assets::new();
        assets.insert(id, Arc::new(vec![42; CHUNK_SIZE + 123]));
        db.save(&state, &assets).unwrap();
        std::process::exit(0);
    }

    #[test]
    // Teste de regressão de persistência transacional e recuperação sqlite com verificação das condições esperadas.
    fn recovers_document_and_media_after_process_exits_without_cleanup() {
        let dir = tempfile::tempdir_in("target").unwrap();
        let path = dir.path().join("interrupted.nexo");
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "storage::interrupted_process::write_then_exit_without_destructors",
                "--ignored",
            ])
            .env("NEXO_CRASH_TEST_BOARD", &path)
            .output()
            .unwrap();
        assert!(child.status.success(), "{:?}", child);
        assert!(dir.path().join("interrupted.nexo-wal").exists());
        let mut db = Database::open(&path).unwrap();
        let (state, assets) = db.load().unwrap();
        assert_eq!(state.board.images.len(), 1);
        assert_eq!(state.board.images[0].position, Point::new(8., 17.));
        assert_eq!(assets[&state.board.images[0].asset].len(), CHUNK_SIZE + 123);
        db.consolidate(&state, true).unwrap();
        drop(db);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
#[cfg(test)]
mod recovery_edges {
    use super::*;
    #[test]
    // Teste de regressão de persistência transacional e recuperação sqlite com verificação das condições esperadas.
    fn retry_after_interrupted_write() {
        let d = tempfile::tempdir_in("target").unwrap();
        let p = d.path().join("retry.nexo");
        let mut db = Database::open(&p).unwrap();
        let mut s = State::default();
        db.save(&s, &Assets::new()).unwrap();
        db.conn.execute_batch("CREATE TEMP TRIGGER fail BEFORE UPDATE ON document BEGIN SELECT RAISE(ABORT,'falha simulada'); END;").unwrap();
        s.camera.center.x = 999.;
        let mut assets = Assets::new();
        assets.insert(1, Arc::new(vec![42; 128]));
        assert!(db.save(&s, &assets).is_err());
        assert_eq!(db.load().unwrap().0, State::default());
        assert_eq!(
            db.conn
                .query_row("SELECT count(*) FROM media", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        db.conn.execute_batch("DROP TRIGGER fail").unwrap();
        db.save(&s, &assets).unwrap();
        assert_eq!(db.load().unwrap().0, s);
    }
    #[test]
    // Teste de regressão de persistência transacional e recuperação sqlite com verificação das condições esperadas.
    fn future_file_is_preserved() {
        let d = tempfile::tempdir_in("target").unwrap();
        let p = d.path().join("future.nexo");
        Connection::open(&p)
            .unwrap()
            .execute_batch("pragma user_version=9999")
            .unwrap();
        assert!(Database::open(&p).is_err());
    }
}
#[derive(Default)]
pub struct Cover {
    pub emoji: String,
    pub bytes: Vec<u8>,
}
// Verifica o arquivo antes de modificá-lo.
fn valid_existing(path: &Path) -> Result<Database> {
    if !path.is_file() {
        bail!("Quadro indisponível.");
    }
    Database::open(path)
}
// Obtém os dados da miniatura do quadro.
pub fn preview(path: &Path) -> Result<(Cover, State, Assets)> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='cover')",
        [],
        |r| r.get(0),
    )?;
    let cover = if exists {
        conn.query_row("SELECT emoji,bytes FROM cover WHERE id=1", [], |r| {
            Ok(Cover {
                emoji: r.get(0)?,
                bytes: r.get(1)?,
            })
        })
        .optional()?
        .unwrap_or_default()
    } else {
        Cover::default()
    };
    if !cover.bytes.is_empty() || !cover.emoji.is_empty() {
        return Ok((cover, State::default(), Assets::new()));
    }
    let (mut s, a) = Database { conn, backup: None }.load()?;
    s.board.retire_legacy();
    Ok((cover, s, a))
}
// Armazena capa e ícone sem modificar o conteúdo.
pub fn customize(path: &Path, cover: Cover) -> Result<()> {
    let _lock = BoardLock::acquire(path)?;
    let db = valid_existing(path)?;
    db.conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS cover(id INTEGER PRIMARY KEY,emoji TEXT,bytes BLOB)",
    )?;
    db.conn.execute(
        "INSERT OR REPLACE INTO cover VALUES(1,?1,?2)",
        params![cover.emoji, cover.bytes],
    )?;
    db.checkpoint()
}
// Aviso comum à biblioteca e ao editor.
pub(crate) const EXISTING_FILE: &str = "Já existe um arquivo com este nome.";

// Cria um .nexo autônomo somente em um destino novo.
pub fn export_one(source: &Path, dest: &Path, fundo: crate::model::Ink) -> Result<()> {
    if dest.try_exists()? {
        bail!(EXISTING_FILE);
    }
    let _dest = BoardLock::acquire(dest)?;
    // Não substituir um banco que tenha recuperação pendente.
    for suffix in ["-wal", "-journal", "-shm"] {
        let mut side = dest.as_os_str().to_owned();
        side.push(suffix);
        if Path::new(&side).try_exists()? {
            bail!("O quadro de destino tem dados pendentes. Abra e feche o quadro antes de substituir.");
        }
    }
    let _guard = BoardLock::acquire(source)?;
    let parent = dest.parent().context("Pasta inválida")?;
    let tmp = tempfile::Builder::new().prefix(".nexo-").tempdir_in(parent)?;
    let snapshot = tmp.path().join("quadro.nexo");
    let conn = Connection::open_with_flags(source, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.execute("VACUUM INTO ?1", [snapshot.to_str().context("Caminho inválido")?])?;
    gravar_fundo(&snapshot, fundo)?;
    std::fs::OpenOptions::new().write(true).open(&snapshot)?.sync_all()?;
    move_new(&snapshot, dest)?;
    Ok(())
}
// Metadado opcional na cópia exportada, sem alterar o documento original.
fn gravar_fundo(path: &Path, cor: crate::model::Ink) -> Result<()> {
    let db = Connection::open(path)?;
    db.execute_batch("DROP TABLE IF EXISTS nexo_fundo; CREATE TABLE nexo_fundo(rgb INTEGER, alfa REAL)")?;
    db.execute("INSERT INTO nexo_fundo VALUES(?1,?2)", params![cor.rgb,cor.alpha])?;
    Ok(())
}
fn ler_fundo(path: &Path) -> Option<crate::model::Ink> {
    let db = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    db.query_row("SELECT rgb,alfa FROM nexo_fundo LIMIT 1", [], |r|
        Ok(crate::model::Ink {rgb:r.get(0)?,alpha:r.get(1)?})
    ).ok().filter(|c| c.rgb<=0xffffff && (0.0..=1.0).contains(&c.alpha))
}
pub enum Operation {
    Rename(PathBuf),
    Duplicate(PathBuf),
    Delete,
}
// Executa a operação de arquivo após reservar o quadro.
pub fn operate(path: &Path, op: Operation) -> Result<()> {
    let _guard = BoardLock::acquire(path)?;
    let mut db = valid_existing(path)?;
    let (state, _) = db.load()?;
    db.consolidate(&state, true)?;
    drop(db);
    let duplicate = matches!(&op, Operation::Duplicate(_));
    match op {
        Operation::Delete => std::fs::remove_file(path)?,
        Operation::Rename(to) | Operation::Duplicate(to) => {
            let _dest = BoardLock::acquire(&to)?;
            if to.try_exists()? {
                bail!("Já existe um quadro com esse nome.")
            }
            if duplicate {
                let tmp = to.with_extension("nexo.copying");
                let mut f = File::create_new(&tmp)?;
                let result = (|| -> Result<()> {
                    std::io::copy(&mut File::open(path)?, &mut f)?;
                    f.sync_all()?;
                    drop(f);
                    move_new(&tmp, &to)
                })();
                if result.is_err() {
                    let _ = std::fs::remove_file(&tmp);
                }
                result?;
            } else {
                move_new(path, &to)?;
            }
        }
    }
    Ok(())
}
// Move o arquivo para destino ainda inexistente.
#[cfg(unix)]
fn move_new(from: &Path, to: &Path) -> Result<()> {
    use std::os::unix::ffi::OsStrExt;
    use std::ffi::CString;
    let a = CString::new(from.as_os_str().as_bytes())?;
    let b = CString::new(to.as_os_str().as_bytes())?;
    // A verificação de colisão e a publicação têm de ser uma única operação.
    let rc = unsafe { libc::renameat2(libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_NOREPLACE) };
    if rc != 0 { return Err(std::io::Error::last_os_error().into()); }
    Ok(())
}
#[cfg(windows)]
fn move_new(from: &Path, to: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{Win32::Storage::FileSystem::MoveFileW, core::PCWSTR};
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let a = wide(from);
    let b = wide(to);
    unsafe {
        MoveFileW(PCWSTR(a.as_ptr()), PCWSTR(b.as_ptr()))?;
    }
    Ok(())
}
#[test]
// Teste de regressão de persistência transacional e recuperação sqlite com verificação das condições esperadas.
fn library_preserves_cover_and_prevents_overwrite() {
    let dir = tempfile::tempdir_in("target").unwrap();
    let p = dir.path().join("a.nexo");
    let q = dir.path().join("b.nexo");
    let (mut st, _, _) = Storage::open(&p).unwrap();
    st.flush(true).unwrap();
    customize(
        &p,
        Cover {
            emoji: "🌙".into(),
            ..Default::default()
        },
    )
    .unwrap();
    operate(&p, Operation::Duplicate(q.clone())).unwrap();
    assert!(operate(&p, Operation::Rename(q.clone())).is_err());
    assert_eq!(preview(&q).unwrap().0.emoji, "🌙");
    operate(&q, Operation::Delete).unwrap();
    operate(&p, Operation::Rename(q.clone())).unwrap();
    assert!(q.exists());
}

#[test]
// Teste de regressão de persistência transacional e recuperação sqlite com verificação das condições esperadas.
fn legado_v1_e_conexoes_v2() -> Result<()> {
    use crate::{
        camera::Point,
        model::{line_red, pin_red, top},
    };
    let dir = tempfile::tempdir_in("target")?;
    let path = dir.path().join("Legado.nexo");
    let mut db = Database::open(&path)?;
    let legacy=br#"{"camera":{"center":{"x":0,"y":0},"zoom":1},"board":{"next_id":4,"images":[{"id":1,"asset":1,"position":{"x":0,"y":0},"size":{"x":20,"y":20},"pin":{"size":36}},{"id":2,"asset":1,"position":{"x":300,"y":0},"size":{"x":20,"y":20},"pin":{"size":36}}],"cords":[{"id":3,"from":1,"to":2,"width":2}]}}"#;
    db.conn
        .execute("INSERT INTO document VALUES(1,?1)", [legacy.as_slice()])?;
    db.conn
        .execute("INSERT INTO media VALUES(1,0,x'0102')", [])?;
    let (mut state, assets) = db.load()?;
    let b = &mut state.board;
    assert_eq!(b.images[0].rotation, 0.);
    b.images[0].rotation = 37.5;
    let pin = b.images[0].pin.as_mut().unwrap();
    assert_eq!((pin.color, pin.offset, pin.auto), (pin_red(), top(), false));
    pin.auto = true;
    pin.color = 0x112233;
    assert_eq!(b.cords[0].color, line_red());
    assert!(!b.cords[0].rope);
    b.cords[0].bend = Point::new(-19., 20.);
    let loose = b.add_pin(Point::new(15., 23.));
    b.connect(1, loose).unwrap();
    b.cords[1].rope = true;
    b.cords[1].width = 7.;
    db.save(&state, &Assets::new())?;
    db.consolidate(&state, true)?;
    drop(db);
    let db = Database::open(&path)?;
    assert_eq!(
        db.conn
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
        2
    );
    assert_eq!(db.load()?, (state, assets));
    Ok(())
}

#[test]
// O instantâneo inclui o WAL e uma cópia preexistente jamais é substituída.
fn backup_migracao() -> Result<()> {
    let dir = tempfile::tempdir_in("target")?;
    let path = dir.path().join("Exemplo.nexo");
    let mut db = Database::open(&path)?;
    let mut state = State::default();
    state.board.add_pin(crate::camera::Point::default());
    db.save(&state, &Assets::new())?;
    let old = state.clone();
    let reserved = path.with_extension("v2.bak.nexo");
    std::fs::write(&reserved, b"preservar")?;
    state.board.add_text(
        crate::camera::Point::default(),
        crate::rich::RichText::new("teste"),
    );
    db.save(&state, &Assets::new())?;
    assert_eq!(std::fs::read(&reserved)?, b"preservar");
    let backup = Database::open(&path.with_extension("v2.bak.1.nexo"))?;
    assert_eq!(backup.load()?.0, old);
    assert_eq!(
        backup
            .conn
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))?,
        2
    );
    // As duas migrações seguintes preservam a nota legada e seu conteúdo.
    let mut r = crate::rich::RichText::new("Papel");
    r.note = 2;
    let id = state.board.add_text(crate::camera::Point::default(), r);
    db.save(&state, &Assets::new())?;
    let v4 = state.clone();
    Arc::make_mut(state.board.image_mut(id).unwrap().text.as_mut().unwrap()).note = 3;
    db.save(&state, &Assets::new())?;
    assert_eq!(
        Database::open(&path.with_extension("v4.bak.nexo"))?
            .load()?
            .0,
        v4
    );
    assert_eq!(db.load()?.0, state);
    // O bloqueio deve conservar o instantâneo anterior à migração.
    let v5 = state.clone();
    state.board.image_mut(id).unwrap().locked = true;
    db.save(&state, &Assets::new())?;
    assert_eq!(
        Database::open(&path.with_extension("v5.bak.nexo"))?
            .load()?
            .0,
        v5
    );
    assert_eq!(db.load()?.0, state);
    Ok(())
}

#[path = "armazenamento_backup.rs"]
pub mod backup;

// Usa um arquivo sintético v6 e verifica cópia, vínculos removidos e equivalência da nota.
#[test]
fn legado040() -> Result<()> {
    use crate::{
        camera::Point,
        model::{Kind, Shape},
    };
    let dir = tempfile::tempdir_in("target")?;
    let path = dir.path().join("Antigo.nexo");
    let mut state = State::default();
    let mut r = crate::rich::RichText::new("Preservar");
    r.note = 2;
    r.background.rgb = 0x123456;
    let note = state.board.add_text(Point::new(4., 6.), r);
    state.board.toggle_pin(note);
    let id = state
        .board
        .add_image(Point::default(), Point::new(40., 40.));
    let i = state.board.image_mut(id).unwrap();
    i.asset = 0;
    // Simula a conexão existente no arquivo anterior à migração.
    state.board.toggle_pin(id);
    state.board.image_mut(id).unwrap().shape = Some(Shape::new(Kind::Line, false));
    state.board.connect(id, note);
    let db = Database::open(&path)?;
    let json = serde_json::to_string(&state)?.replace("\"Line\"", "\"Star\"");
    db.conn
        .execute("INSERT INTO document VALUES(1,?1)", [json.as_bytes()])?;
    db.conn.pragma_update(None, "user_version", 6)?;
    drop(db);
    let (mut storage, mut got, _) = Storage::open(&path)?;
    assert!(storage.take_backup().unwrap().contains("1 forma"));
    assert!(got.board.cords.is_empty());
    state.board.delete_image(id);
    Arc::make_mut(state.board.image_mut(note).unwrap().text.as_mut().unwrap()).note = 1;
    assert_eq!(got, state);
    storage.flush(true)?;
    drop(storage);
    let backup = Database::open(&path.with_extension("v6.bak.nexo"))?;
    assert_eq!(backup.load()?.0.board.images.len(), 2);
    got = Database::open(&path)?.load()?.0;
    assert_eq!(got, state);
    Ok(())
}

// Confirma a promoção apenas com os dados novos e recupera o estado anterior.
#[test]
fn formato_misto110() -> Result<()> {
    let dir=tempfile::tempdir_in("target")?;
    let p=dir.path().join("Misto.nexo");
    let mut db=Database::open(&p)?;
    let mut state=State::default();
    let id=state.board.add_text(Default::default(),crate::rich::RichText::new("A\nB"));
    db.save(&state,&Assets::new())?;
    let original=state.clone();
    std::sync::Arc::make_mut(state.board.image_mut(id).unwrap().text.as_mut().unwrap()).alinhamentos=vec![1,2];
    db.save(&state,&Assets::new())?;
    drop(db);
    assert_eq!(Database::open(&p)?.load()?.0.board,state.board);
    assert_eq!(Database::open(&p.with_extension("v3.bak.nexo"))?.load()?.0.board,original.board);
    Ok(())
}
#[test]
fn ajustes_duh_formato() -> Result<()> {
    use crate::{camera::Point, model::{Ink,Shape,Kind}, rich::RichText};
    let dir = tempfile::tempdir_in("target")?;
    let p = dir.path().join("Quadro.nexo");
    let mut db = Database::open(&p)?;
    let mut state = State::default();
    let id = state.board.add_text(Point::default(), RichText::new("Nota"));
    db.save(&state,&Assets::new())?;
    let old = state.clone();
    let text = state.board.image_mut(id).unwrap().text.as_mut().unwrap();
    std::sync::Arc::make_mut(text).other_background = Some(Ink{rgb:0x114488,alpha:0.6});
    let line = state.board.add_image(Point::default(),Point::new(200.,100.));
    let i = state.board.image_mut(line).unwrap();
    i.asset = 0;
    let mut shape = Shape::new(Kind::Line,true);
    shape.links[0] = Some((id,0));
    shape.edge_uv[0] = Some(Point::new(0.,0.38));
    shape.bend = Some(Point::new(0.,35.));
    i.shape = Some(shape);
    db.save(&state,&Assets::new())?;
    drop(db);
    let db = Database::open(&p)?;
    assert_eq!(db.load()?.0, state);
    assert_eq!(db.conn.pragma_query_value(None,"user_version",|r|r.get::<_,i64>(0))?,10);
    assert_eq!(Database::open(&p.with_extension("v3.bak.nexo"))?.load()?.0, old);
    Ok(())
}

#[test]
fn migracao_pinos_1100() -> Result<()> {
    use crate::camera::Point;
    use crate::model::Pin;
    let pasta = tempfile::tempdir_in("target")?;
    let path = pasta.path().join("Conexões.nexo");
    let mut db = Database::open(&path)?;
    let mut s = State::default();
    let a = s.board.add_text(Point::default(), crate::rich::RichText::new("texto"));
    s.board.image_mut(a).unwrap().camada = 4;
    s.board.toggle_pin(a);
    let b = s.board.add_pin(Point::new(500., 40.));
    s.board.connect(a, b).unwrap();
    db.save(&s, &Assets::new())?;
    let versao = |db: &Database| db.conn.pragma_query_value(None,"user_version",|r| r.get::<_, i64>(0));
    assert_eq!(versao(&db)?, 14);
    assert!(db.backup.is_none());
    let original = s.clone();
    let extra = s.board.adicionar_pino(a, Pin { offset: Point::new(1.,0.6), color:0x3366ff, ..Pin::default() }).unwrap();
    s.board.connect(extra, b).unwrap();
    db.save(&s, &Assets::new())?;
    assert_eq!(versao(&db)?, 15);
    let bak = Database::open(&path.with_extension("v14.bak.nexo"))?;
    assert_eq!(versao(&bak)?, 14);
    assert_eq!(bak.load()?.0, original);
    db.consolidate(&s, true)?;
    drop(db);
    let mut db = Database::open(&path)?;
    assert_eq!(db.load()?.0, s);
    db.save(&s, &Assets::new())?;
    assert!(!path.with_extension("v14.bak.1.nexo").exists());
    Ok(())
}
