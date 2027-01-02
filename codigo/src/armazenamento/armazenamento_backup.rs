//! Pacote ZIP local, com manifesto, SHA-256 e cópias SQLite consistentes.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[derive(Default)]
pub struct Progress {
    pub done: AtomicUsize,
    pub total: AtomicUsize,
    pub cancel: AtomicBool,
}
impl Progress {
    // Interrompe entre blocos de leitura, antes de publicar o pacote.
    fn check(&self) -> Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            bail!("Backup cancelado.");
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u32,
    created_utc_seconds: u64,
    boards: Vec<Entry>,
}
#[derive(Serialize, Deserialize)]
struct Entry {
    name: String,
    sha256: String,
    length: u64,
}
pub struct Import {
    dir: tempfile::TempDir,
    manifest: Manifest,
    pub index: usize,
    pub applied: usize,
    pub fundos: Vec<(PathBuf,crate::model::Ink)>,
}
#[derive(Clone, Copy)]
pub enum Choice {
    Keep,
    Replace,
    Both,
    Skip,
}
// Transfere em blocos, calculando hash sem carregar a mídia inteira em memória.
fn transfer(mut from: impl Read, mut to: impl Write, p: &Progress) -> Result<(String, u64)> {
    let mut buf = vec![0u8; 1024 * 1024];
    let mut hash = Sha256::new();
    let mut length = 0;
    loop {
        p.check()?;
        let n = from.read(&mut buf)?;
        if n == 0 {
            break;
        }
        to.write_all(&buf[..n])?;
        hash.update(&buf[..n]);
        length += n as u64;
    }
    Ok((format!("{:x}", hash.finalize()), length))
}
// Um nome de quadro é um nome simples do Windows, nunca um caminho do pacote.
fn safe(name: &str) -> bool {
    let stem = name
        .get(..name.len().saturating_sub(5))
        .filter(|_| name.to_ascii_lowercase().ends_with(".nexo"));
    let Some(stem) = stem else { return false };
    let base = stem
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !stem.is_empty()
        && !stem.ends_with([' ', '.'])
        && !name.contains(['/', '\\', ':', '<', '>', '"', '|', '?', '*'])
        && !name.chars().any(char::is_control)
        && !matches!(
            base.as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        )
}
// Reúne o WAL em um instantâneo independente enquanto o quadro está reservado.
fn snapshot(source: &Path, dest: &Path) -> Result<()> {
    let _lock = BoardLock::acquire(source)?;
    let db = valid_existing(source)?;
    db.checkpoint()?;
    db.conn.execute(
        "VACUUM INTO ?1",
        [dest.to_str().context("Caminho inválido")?],
    )?;
    OpenOptions::new().write(true).open(dest)?.sync_all()?;
    Ok(())
}
// Publica um ZIP novo somente depois de validar cada hash lendo o pacote completo.
#[cfg(test)]
fn export(folder: &Path, dest: &Path, p: &Progress) -> Result<()> {
    exportar_cores(folder,dest,p, |_| None)
}
pub fn exportar_cores(folder: &Path, dest: &Path, p: &Progress, cor: impl Fn(&Path)->Option<crate::model::Ink>) -> Result<()> {
    if dest.try_exists()? {
        bail!(super::EXISTING_FILE);
    }
    let mut boards = vec![];
    for item in std::fs::read_dir(folder)? {
        let item = item?;
        if item.file_type()?.is_file()
            && original(&item.path()).is_none()
            && item
                .path()
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("nexo"))
        {
            boards.push(item.path());
        }
    }
    boards.sort();
    p.total.store(boards.len() * 2, Ordering::Relaxed);
    let work = tempfile::tempdir_in(dest.parent().context("Destino sem pasta")?)?;
    let output = work.path().join("pacote.zip");
    let mut zip = ZipWriter::new(File::create_new(&output)?);
    let mut manifest = Manifest {
        version: 1,
        created_utc_seconds: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs(),
        boards: vec![],
    };
    for (n, path) in boards.iter().enumerate() {
        p.check()?;
        let name = path
            .file_name()
            .context("Nome inválido")?
            .to_str()
            .context("Nome inválido")?
            .to_owned();
        if !safe(&name) {
            bail!("Nome incompatível no backup: {name}");
        }
        let snap = work.path().join(format!("{n}.nexo"));
        snapshot(path, &snap)?;
        if let Some(c)=cor(path) { super::gravar_fundo(&snap,c)?; }
        zip.start_file(
            format!("quadros/{n}.nexo"),
            SimpleFileOptions::default().large_file(true),
        )?;
        let (sha256, length) = transfer(File::open(&snap)?, &mut zip, p)?;
        manifest.boards.push(Entry {
            name,
            sha256,
            length,
        });
        std::fs::remove_file(snap)?;
        p.done.fetch_add(1, Ordering::Relaxed);
    }
    zip.start_file("manifesto.json", SimpleFileOptions::default())?;
    serde_json::to_writer(&mut zip, &manifest)?;
    zip.finish()?.sync_all()?;
    // Valida hashes e CRC do arquivo recém-gravado sem extrair quadros pessoais.
    let mut archive = ZipArchive::new(File::open(&output)?)?;
    for (n, e) in manifest.boards.iter().enumerate() {
        let (hash, size) = transfer(
            archive.by_name(&format!("quadros/{n}.nexo"))?,
            std::io::sink(),
            p,
        )?;
        if hash != e.sha256 || size != e.length {
            bail!("Falha na verificação do pacote.");
        }
        p.done.fetch_add(1, Ordering::Relaxed);
    }
    drop(archive);
    p.check()?;
    move_new(&output, dest)?;
    Ok(())
}
// Valida todo o pacote em pasta descartável antes de oferecer qualquer importação.
pub fn inspect(package: &Path, folder: &Path, p: &Progress) -> Result<Import> {
    let dir = tempfile::tempdir_in(folder)?;
    if package.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("nexo")) {
        let name = package.file_name().and_then(|name| name.to_str()).filter(|name| safe(name))
            .context("Nome do quadro inválido.")?;
        p.total.store(1, Ordering::Relaxed);
        p.check()?;
        let path = dir.path().join("0.nexo");
        // Copia uma visão consistente, inclusive se o quadro tiver diário.
        let source = Connection::open_with_flags(package, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let version: i64 = source.pragma_query_value(None, "user_version", |r| r.get(0))?;
        anyhow::ensure!((1..=VERSION).contains(&version), "Formato de quadro inválido.");
        source.execute("VACUUM INTO ?1", [path.to_str().context("Caminho inválido")?])?;
        drop(source);
        check_board(&path)?;
        p.done.store(1, Ordering::Relaxed);
        return Ok(Import {
            dir,
            manifest: Manifest {
                version: 1,
                created_utc_seconds: 0,
                boards: vec![Entry { name: name.into(), sha256: String::new(), length: 0 }],
            },
            index: 0, applied: 0, fundos: Vec::new(),
        });
    }
    let mut archive = ZipArchive::new(File::open(package)?)?;
    let manifest: Manifest = {
        let entry = archive.by_name("manifesto.json")?;
        if entry.size() > 16 * 1024 * 1024 {
            bail!("Manifesto excessivo.");
        }
        serde_json::from_reader(entry)?
    };
    if manifest.version != 1 || archive.len() != manifest.boards.len() + 1 {
        bail!("Formato de backup incompatível.");
    }
    p.total.store(manifest.boards.len(), Ordering::Relaxed);
    let mut seen = std::collections::HashSet::new();
    for (n, e) in manifest.boards.iter().enumerate() {
        p.check()?;
        if !safe(&e.name) || !seen.insert(e.name.to_lowercase()) {
            bail!("Nome de quadro inválido ou repetido no manifesto.");
        }
        let path = dir.path().join(format!("{n}.nexo"));
        let entry = archive.by_name(&format!("quadros/{n}.nexo"))?;
        if entry.size() != e.length {
            bail!("Tamanho do quadro divergente.");
        }
        let mut out = File::create_new(&path)?;
        let (hash, size) = transfer(entry, &mut out, p)?;
        out.sync_all()?;
        drop(out);
        if hash != e.sha256 || size != e.length {
            bail!("Quadro corrompido no backup: {}", e.name);
        }
        check_board(&path)?;
        p.done.fetch_add(1, Ordering::Relaxed);
    }
    Ok(Import {
        dir,
        manifest,
        index: 0, applied: 0, fundos: Vec::new(),
    })
}
// Valida a cópia temporária antes de oferecer a importação.
fn check_board(path: &Path) -> Result<()> {
    let reader =
        Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let version: i64 = reader.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if !(1..=VERSION).contains(&version) {
        bail!("Formato de quadro inválido no pacote.");
    }
    drop(reader);
    let db = Database::open(path)?;
    let integrity: String = db
        .conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if integrity != "ok" {
        bail!("SQLite inválido no backup.");
    }
    db.load()?;
    db.checkpoint()?;
    drop(db);
    Ok(())
}
impl Import {
    // Informa o quadro que aguarda escolha e se há colisão pelo nome local.
    pub fn current(&self, folder: &Path) -> Option<(String, bool)> {
        let e = self.manifest.boards.get(self.index)?;
        Some((e.name.clone(), folder.join(&e.name).exists()))
    }
    // Aplica apenas a decisão atual. O pacote temporário mantém os demais quadros intactos.
    pub fn apply(&mut self, folder: &Path, choice: Choice) -> Result<()> {
        let e = self
            .manifest
            .boards
            .get(self.index)
            .context("Não há quadro pendente para importar.")?;
        let source = self.dir.path().join(format!("{}.nexo", self.index));
        let mut dest = folder.join(&e.name);
        if dest.exists() && matches!(choice, Choice::Keep | Choice::Skip) {
            self.index += 1;
            return Ok(());
        }
        if matches!(choice, Choice::Skip) {
            self.index += 1;
            return Ok(());
        }
        if dest.exists() && matches!(choice, Choice::Both) {
            let stem = dest.file_stem().unwrap().to_string_lossy().into_owned();
            for n in 1.. {
                let candidate = folder.join(format!("{stem} - importado {n}.nexo"));
                if !candidate.exists() {
                    dest = candidate;
                    break;
                }
            }
        }
        let fundo=super::ler_fundo(&source);
        publish(
            source,
            dest.clone(),
            matches!(choice, Choice::Replace),
            self.dir.path().join(format!("local-{}.nexo", self.index)),
            "importacao",
        )?;
        // Aplica a cor apenas depois da publicação, usando o nome final.
        if let Some(c)=fundo { self.fundos.push((dest,c)); }
        self.applied += 1;
        self.index += 1;
        Ok(())
    }
}
#[test]
// Exporta, verifica, mantém ambos, substitui com cópia local e rejeita conteúdo corrompido.
fn pacote_integridade_e_colisao() -> Result<()> {
    let root = tempfile::tempdir()?;
    let a = root.path().join("origem");
    let b = root.path().join("destino");
    std::fs::create_dir(&a)?;
    std::fs::create_dir(&b)?;
    let original = a.join("Caso.nexo");
    let mut db = Database::open(&original)?;
    let mut s = State::default();
    s.board.add_pin(crate::camera::Point::default());
    db.save(&s, &Assets::new())?;
    drop(db);
    let out = root.path().join("backup.zip");
    let c=crate::model::Ink{rgb:0x123456,alpha:1.};
    exportar_cores(&a, &out, &Progress::default(), |_|Some(c))?;
    let avulso=root.path().join("Cor.nexo");
    super::export_one(&original,&avulso,c)?;
    let mut teste=inspect(&avulso,&b,&Progress::default())?;
    teste.apply(&b,Choice::Keep)?;
    assert_eq!(teste.fundos[0].1,c);
    assert!(super::ler_fundo(&original).is_none());
    std::fs::remove_file(b.join("Cor.nexo"))?;
    assert!(export(&a, &out, &Progress::default()).is_err());
    let local = b.join("Caso.nexo");
    let mut db = Database::open(&local)?;
    db.save(&State::default(), &Assets::new())?;
    drop(db);
    let mut i = inspect(&out, &b, &Progress::default())?;
    assert!(i.current(&b).unwrap().1);
    i.apply(&b, Choice::Both)?;
    assert!(b.join("Caso - importado 1.nexo").exists());
    assert_eq!(i.fundos,vec![(b.join("Caso - importado 1.nexo"),c)]);
    let mut i = inspect(&out, &b, &Progress::default())?;
    i.apply(&b, Choice::Replace)?;
    assert_eq!(Database::open(&local)?.load()?.0, s);
    let original_bytes = std::fs::read(&original)?;
    let mut single = inspect(&original, &b, &Progress::default())?;
    assert_eq!(single.current(&b), Some(("Caso.nexo".into(), true)));
    single.apply(&b, Choice::Both)?;
    assert_eq!(Database::open(&b.join("Caso - importado 2.nexo"))?.load()?.0, s);
    assert_eq!(std::fs::read(&original)?, original_bytes);
    assert_eq!(
        Database::open(&b.join("Caso.importacao.bak.nexo"))?
            .load()?
            .0,
        State::default()
    );
    let mut i = inspect(&out, &b, &Progress::default())?;
    i.apply(&b, Choice::Keep)?;
    let mut i = inspect(&out, &b, &Progress::default())?;
    i.apply(&b, Choice::Skip)?;
    let cancel = Progress::default();
    cancel.cancel.store(true, Ordering::Relaxed);
    let cancelled = root.path().join("cancelado.zip");
    assert!(export(&a, &cancelled, &cancel).is_err());
    assert!(!cancelled.exists());
    let bad_hash = root.path().join("hash.zip");
    let mut z = ZipArchive::new(File::open(&out)?)?;
    let mut manifest: Manifest = serde_json::from_reader(z.by_name("manifesto.json")?)?;
    manifest.boards[0].sha256 = "0".repeat(64);
    let mut w = ZipWriter::new(File::create_new(&bad_hash)?);
    w.start_file("manifesto.json", SimpleFileOptions::default())?;
    serde_json::to_writer(&mut w, &manifest)?;
    w.start_file("quadros/0.nexo", SimpleFileOptions::default())?;
    std::io::copy(&mut z.by_name("quadros/0.nexo")?, &mut w)?;
    w.finish()?;
    assert!(inspect(&bad_hash, &b, &Progress::default()).is_err());
    let invalid = root.path().join("ruim.zip");
    std::fs::write(&invalid, b"arquivo corrompido")?;
    assert!(inspect(&invalid, &b, &Progress::default()).is_err());
    Ok(())
}

// Publica importações e restaurações com a mesma trava e cópia antes de substituir.
fn publish(source: PathBuf, dest: PathBuf, replace: bool, saved: PathBuf, tag: &str) -> Result<()> {
    let _lock = BoardLock::acquire(&dest)?;
    if dest.exists() {
        if !replace {
            bail!("Quadro existente. Escolha novamente.");
        }
        if std::fs::symlink_metadata(&dest)?.file_type().is_symlink() {
            bail!("Destino inválido.");
        }
        let db = valid_existing(&dest)?;
        db.checkpoint()?;
        let mut backup = dest.with_extension(format!("{tag}.bak.nexo"));
        for n in 1.. {
            if !backup.exists() {
                break;
            }
            backup = dest.with_extension(format!("{tag}.bak.{n}.nexo"));
        }

        db.conn.execute(
            "VACUUM INTO ?1",
            [saved.to_str().context("Caminho inválido")?],
        )?;
        OpenOptions::new().write(true).open(&saved)?.sync_all()?;
        move_new(&saved, &backup)?;
        drop(db);
        // A cópia local já foi publicada. A troca é atômica no mesmo volume.
        #[cfg(unix)]
        {
            std::fs::rename(&source, &dest)?;
            if let Some(parent) = dest.parent() { File::open(parent)?.sync_all()?; }
        }
        #[cfg(windows)]
        {
        use std::os::windows::ffi::OsStrExt;
        use windows::{
            Win32::Storage::FileSystem::{
                MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
            },
            core::PCWSTR,
        };
        let a: Vec<_> = source.as_os_str().encode_wide().chain([0]).collect();
        let b: Vec<_> = dest.as_os_str().encode_wide().chain([0]).collect();
        unsafe {
            MoveFileExW(
                PCWSTR(a.as_ptr()),
                PCWSTR(b.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )?;
        }
        }
    } else {
        if tag == "restauracao" && replace {
            bail!("Original ausente. Use Importar como novo.");
        }
        move_new(&source, &dest)?;
    }
    Ok(())
}

// Reconhece somente os sufixos reservados pelo Nexo, sem confundir "Caso.bak.nexo" com migração.
pub fn original(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?;
    let lower = name.to_ascii_lowercase();
    let tail = lower.strip_suffix(".nexo").unwrap_or(&lower);
    let tail = match tail.rsplit_once('.') {
        Some((stem, n)) if !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) => stem,
        _ => tail,
    };
    let (stem, tag) = tail.strip_suffix(".bak")?.rsplit_once('.')?;
    if tag != "importacao"
        && tag != "restauracao"
        && !tag
            .strip_prefix('v')
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let result = format!("{}.nexo", &name[..stem.len()]);
    safe(&result).then_some(result)
}
#[derive(Clone)]
pub struct CopyInfo {
    pub path: PathBuf,
    pub board: String,
    pub details: String,
    modified: std::time::SystemTime,
    len: u64,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    New,
    Replace,
    Delete,
}
// Lê a data sem abrir o banco para escrita ou gerar miniaturas e diários.
pub fn copies(folder: &Path) -> Result<Vec<CopyInfo>> {
    let mut list = vec![];
    let calendar = Connection::open_in_memory()?;
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        let Some(board) = original(&path) else {
            continue;
        };
        if !entry.file_type()?.is_file() {
            continue;
        }
        let meta = entry.metadata()?;
        let modified = meta.modified()?;
        let sec = modified
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let date: String = calendar.query_row(
            "SELECT strftime('%d/%m/%Y %H:%M',?1,'unixepoch','localtime')",
            [sec as i64],
            |r| r.get(0),
        )?;
        list.push(CopyInfo {
            path,
            board,
            details: date,
            modified,
            len: meta.len(),
        });
    }
    list.sort_by_key(|c| std::cmp::Reverse(c.modified));
    Ok(list)
}
// Só atua após escolha na interface. Uma alteração externa invalida a escolha anterior.
pub fn restore(folder: &Path, c: &CopyInfo, action: Action) -> Result<()> {
    if c.path.parent() != Some(folder) || original(&c.path).as_ref() != Some(&c.board) {
        bail!("Cópia fora da biblioteca.");
    }
    let _source = BoardLock::acquire(&c.path)?;
    let meta = std::fs::symlink_metadata(&c.path)?;
    if !meta.is_file() || meta.modified()? != c.modified || meta.len() != c.len {
        bail!("A cópia mudou. Abra o menu novamente.");
    }
    if action == Action::Delete {
        std::fs::remove_file(&c.path)?;
        return Ok(());
    }
    let mut dest = folder.join(&c.board);
    if action == Action::New {
        let stem = c.board.strip_suffix(".nexo").unwrap();
        for n in 1.. {
            dest = folder.join(format!("{stem} - restaurado {n}.nexo"));
            if !dest.try_exists()? {
                break;
            }
        }
    } else if !dest.is_file() {
        bail!("Original ausente. Use Importar como novo.");
    }
    // Valida em área descartável do mesmo volume. O arquivo escolhido nunca é movido.
    let dir = tempfile::tempdir_in(folder)?;
    let source = dir.path().join("restaurado.nexo");
    let reader = Connection::open_with_flags(&c.path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    reader.execute(
        "VACUUM INTO ?1",
        [source.to_str().context("Caminho inválido")?],
    )?;
    drop(reader);
    let db = Database::open(&source)?;
    if db
        .conn
        .query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))?
        != "ok"
        || !db
            .conn
            .query_row("SELECT EXISTS(SELECT 1 FROM document)", [], |r| {
                r.get::<_, bool>(0)
            })?
    {
        bail!("Cópia inválida.");
    }
    db.load()?;
    db.checkpoint()?;
    drop(db);
    OpenOptions::new().write(true).open(&source)?.sync_all()?;
    publish(
        source,
        dest,
        action == Action::Replace,
        dir.path().join("antes.nexo"),
        "restauracao",
    )
}

// Exercita os nomes antigos, cópia sem colisão, substituição protegida e exclusão isolada.
#[test]
fn automaticas_etapa5() -> Result<()> {
    let dir = tempfile::tempdir_in("target")?;
    let folder = dir.path();
    for file in [
        "Caso.v2.bak",
        "Caso.v2.bak.1.nexo",
        "Caso.importacao.bak.nexo",
        "Caso.restauracao.bak.2.nexo",
    ] {
        assert_eq!(original(Path::new(file)).as_deref(), Some("Caso.nexo"));
    }
    assert!(original(Path::new("Caso.bak.nexo")).is_none());
    let current = folder.join("Caso.nexo");
    let mut db = Database::open(&current)?;
    let mut old = State::default();
    old.board.add_pin(crate::camera::Point::default());
    db.save(&old, &Assets::new())?;
    let mut new = old.clone();
    new.board.add_text(
        crate::camera::Point::default(),
        crate::rich::RichText::new("Atual"),
    );
    db.save(&new, &Assets::new())?;
    drop(db);
    let list = copies(folder)?;
    assert_eq!(list.len(), 1);
    let c = &list[0];
    assert_eq!(c.details.len(), 16);
    let raw = std::fs::read(&c.path)?;
    restore(folder, c, Action::New)?;
    restore(folder, c, Action::New)?;
    assert_eq!(
        Database::open(&folder.join("Caso - restaurado 2.nexo"))?
            .load()?
            .0,
        old
    );
    assert_eq!(Database::open(&current)?.load()?.0, new);
    restore(folder, c, Action::Replace)?;
    assert_eq!(Database::open(&current)?.load()?.0, old);
    assert_eq!(
        Database::open(&folder.join("Caso.restauracao.bak.nexo"))?
            .load()?
            .0,
        new
    );
    assert_eq!(std::fs::read(&c.path)?, raw);
    let zip = folder.join("backup.zip");
    export(folder, &zip, &Progress::default())?;
    assert_eq!(
        inspect(&zip, folder, &Progress::default())?
            .manifest
            .boards
            .len(),
        3
    );
    restore(folder, c, Action::Delete)?;
    assert!(!c.path.exists());
    assert!(current.exists());
    Ok(())
}
