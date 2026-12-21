//! Inspeção somente para leitura no teste do Windows.
use anyhow::Result;
use rusqlite::{Connection, OpenFlags};
// Inicia o executável e encaminha falhas ao usuário.
fn main() -> Result<()> {
    let path = std::env::args_os().nth(1).expect("caminho do quadro");
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let json: Vec<u8> = db.query_row("SELECT json FROM document WHERE id=1", [], |r| r.get(0))?;
    let state: serde_json::Value = serde_json::from_slice(&json)?;
    let count: i64 = db.query_row("SELECT count(DISTINCT asset_id) FROM media", [], |r| {
        r.get(0)
    })?;
    let integrity: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    println!(
        "{}",
        serde_json::json!({"state":state,"assets":count,"integrity":integrity})
    );
    Ok(())
}
