//! Presença opcional no Discord Desktop. Nenhum token, conteúdo ou caminho de arquivo.
use super::*;
use serde_json::{Value, json};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    time::Duration,
};
use windows::Win32::{Foundation::HANDLE, System::Pipes::PeekNamedPipe};

const APP_ID: &str = "1584564278059466935";

#[derive(Clone, PartialEq)]
struct Activity {
    details: &'static str,
    icon: &'static str,
    board: Option<String>,
}

// Só o nome legível é incluído, mediante consentimento separado.
fn activity(tool: Option<Tool>, board: Option<String>) -> Activity {
    // Os ícones brancos e os antigos compartilham nomes no portal. Use o ID de cada arte branca.
    let (details, icon) = match tool {
        None => ("Na biblioteca", "nexologo"),
        Some(Tool::Select) => ("Organizando o quadro", "1584570075439038504"),
        Some(Tool::Hand) => ("Navegando pelo quadro", "1584570023853428830"),
        Some(Tool::Pin) => ("Posicionando pinos", "1584570027556872264"),
        Some(Tool::Cord) => ("Conectando pistas", "1584569708164685986"),
        Some(Tool::Text) => ("Editando texto", "1584570087036293201"),
        Some(Tool::Note) => ("Escrevendo uma nota", "1584570032523051038"),
        Some(Tool::Line) => ("Traçando linhas", "1584570006522437697"),
        Some(Tool::Arrow) => ("Desenhando setas", "1584570083337052273"),
        Some(Tool::Pen) => ("Desenhando", "1584570038164398263"),
        Some(Tool::Marker) => ("Destacando trechos", "1584570015649374330"),
        Some(Tool::Eraser) => ("Apagando traços", "1584569972229808208"),
    };
    Activity {
        details,
        icon,
        board: tool.and(board),
    }
}

fn payload(a: &Activity) -> Value {
    let mut v = json!({"type":0,"details":a.details,"assets":{"large_image":"nexologo","large_text":"Nexo"}});
    // Uma única referência de tempo para todas as ferramentas da sessão.
    static INICIO: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    let inicio = INICIO.get_or_init(|| std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs());
    v["timestamps"] = json!({"start": inicio});
    if a.icon != "nexologo" {
        v["assets"]["small_image"] = json!(format!(
            "https://cdn.discordapp.com/app-assets/{APP_ID}/{}.png",
            a.icon
        ));
        v["assets"]["small_text"] = json!(a.details);
    }
    if let Some(title) = &a.board {
        let mut state = format!("Quadro · {title}");
        while state.len() > 128 {
            state.pop();
        }
        v["state"] = json!(state);
    }
    v
}

#[derive(Default)]
pub(super) struct Presence {
    sender: Option<Sender<Activity>>,
    last: Option<Activity>,
}

impl App {
    // O desenho fora da tela e os testes nunca publicam atividades.
    // Reutiliza a conexão e respeita o intervalo de publicação do Discord.
    pub(super) fn reenviar_atividade(&mut self) {
        self.presence.last = None;
        self.update_discord();
    }
    pub(super) fn update_discord(&mut self) {
        if cfg!(test) || self.offscreen || !self.settings.discord {
            self.presence = Presence::default();
            return;
        }
        let tool = if self.home() {
            None
        } else if let Some(w) = &self.writing {
            Some(
                if self
                    .board()
                    .image(w.id)
                    .and_then(|i| i.text.as_ref())
                    .is_some_and(|t| t.note != 0)
                {
                    Tool::Note
                } else {
                    Tool::Text
                },
            )
        } else {
            Some(self.tool)
        };
        let next = activity(
            tool,
            (tool.is_some() && self.settings.discord_title).then(|| library::name(&self.path)),
        );
        if self.presence.last.as_ref() == Some(&next) {
            return;
        }
        if self.presence.sender.is_none() {
            let (tx, rx) = mpsc::channel();
            if std::thread::Builder::new()
                .name("Nexo Discord".into())
                .spawn(move || worker(rx))
                .is_err()
            {
                return;
            }
            self.presence.sender = Some(tx);
        }
        if self
            .presence
            .sender
            .as_ref()
            .unwrap()
            .send(next.clone())
            .is_ok()
        {
            self.presence.last = Some(next);
        } else {
            self.presence = Presence::default();
        }
    }
}

// Um pacote IPC usa dois inteiros em ordem little-endian e o corpo UTF-8.
fn send(out: &mut impl Write, op: u32, body: &[u8]) -> io::Result<()> {
    let mut packet = Vec::with_capacity(body.len() + 8);
    packet.extend(op.to_le_bytes());
    packet.extend((body.len() as u32).to_le_bytes());
    packet.extend(body);
    out.write_all(&packet)
}

fn receive(pipe: &mut File) -> io::Result<Option<Value>> {
    let mut available = 0;
    // O arquivo mantém o handle válido durante a consulta, sem bloquear a interface.
    unsafe {
        PeekNamedPipe(
            HANDLE(pipe.as_raw_handle()),
            None,
            0,
            None,
            Some(&mut available),
            None,
        )
    }?;
    if available < 8 {
        return Ok(None);
    }
    let mut header = [0; 8];
    pipe.read_exact(&mut header)?;
    let op = u32::from_le_bytes(header[..4].try_into().unwrap());
    let len = u32::from_le_bytes(header[4..].try_into().unwrap());
    if len > 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut body = vec![0; len as usize];
    pipe.read_exact(&mut body)?;
    match op {
        1 => Ok(Some(serde_json::from_slice(&body)?)),
        3 => {
            send(pipe, 4, &body)?;
            Ok(None)
        }
        _ => Err(io::ErrorKind::BrokenPipe.into()),
    }
}

fn connect() -> io::Result<File> {
    for n in 0..10 {
        // A conexão local não concede ao servidor o direito de representar o usuário.
        if let Ok(mut f) = OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(0x100000)
            .open(format!(r"\\.\pipe\discord-ipc-{n}"))
        {
            send(
                &mut f,
                0,
                json!({"v":1,"client_id":APP_ID}).to_string().as_bytes(),
            )?;
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(3) {
                if let Some(msg) = receive(&mut f)? {
                    if msg["evt"] == "READY" {
                        return Ok(f);
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    Err(io::ErrorKind::NotConnected.into())
}

fn publish(f: &mut File, a: Option<&Activity>, nonce: u64) -> io::Result<()> {
    let command = json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":a.map(payload)},"nonce":nonce.to_string()});
    send(f, 1, command.to_string().as_bytes())
}

// Agrupa trocas rápidas e reconecta sem solicitar novos quadros à janela.
fn worker(rx: Receiver<Activity>) {
    let Ok(mut current) = rx.recv() else { return };
    let mut pipe = None;
    let mut next = Instant::now();
    let mut dirty = true;
    let mut nonce = 0;
    loop {
        if pipe.is_none() && Instant::now() >= next {
            pipe = connect().ok();
            dirty = true;
            next = Instant::now() + Duration::from_secs(10);
            if pipe.is_some() {
                next = Instant::now();
            }
        }
        match rx.recv_timeout(Duration::from_millis(250)) {
            Ok(a) => {
                if current.board.is_some() && a.board.is_none() && pipe.is_some() {
                    next = Instant::now();
                }
                current = a;
                dirty = true;
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => {
                if let Some(mut f) = pipe {
                    let _ = publish(&mut f, None, nonce + 1);
                }
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        if let Some(f) = &mut pipe {
            let failed = match receive(f) {
                Err(_) => true,
                Ok(Some(msg)) => msg["evt"] == "ERROR",
                _ => false,
            };
            if failed
                || (dirty && Instant::now() >= next && {
                    nonce += 1;
                    dirty = false;
                    next = Instant::now() + Duration::from_secs(4);
                    publish(f, Some(&current), nonce).is_err()
                })
            {
                pipe = None;
                next = Instant::now() + Duration::from_secs(10);
            }
        }
    }
}

#[test]
fn privacidade_e_ferramentas() {
    assert!(!Settings::default().discord_title);
    for tool in [
        None,
        Some(Tool::Pin),
        Some(Tool::Note),
        Some(Tool::Text),
        Some(Tool::Cord),
    ] {
        let v = payload(&activity(tool, None));
        assert_eq!(v["timestamps"]["start"], payload(&activity(None,None))["timestamps"]["start"]);
        assert!(v["timestamps"]["start"].as_u64().unwrap()>0);
        for k in ["state", "buttons"] {
            assert!(v.get(k).is_none());
        }
        assert_eq!(v["assets"]["large_image"], "nexologo");
    }
    assert!(
        payload(&activity(None, Some("Privado".into())))
            .get("state")
            .is_none()
    );
    let v = payload(&activity(Some(Tool::Pen), Some("á".repeat(130))));
    assert!(v["state"].as_str().unwrap().len() <= 128);
    assert_eq!(
        v["assets"]["small_image"],
        "https://cdn.discordapp.com/app-assets/1584564278059466935/1584570038164398263.png"
    );
}

// Validação manual com o cliente local, sem caminho, quadro ou dados de conta.
#[test]
#[ignore = "publica uma atividade temporária no Discord Desktop"]
fn discord_desktop() -> io::Result<()> {
    let mut f = connect()?;
    for (n, tool) in [Some(Tool::Pin), Some(Tool::Pen), None]
        .into_iter()
        .enumerate()
    {
        let a = tool.map(|tool| activity(Some(tool), None));
        publish(&mut f, a.as_ref(), n as u64)?;
        let start = Instant::now();
        loop {
            if start.elapsed() > Duration::from_secs(6) {
                return Err(io::ErrorKind::TimedOut.into());
            }
            if let Some(reply) = receive(&mut f)? {
                assert_ne!(reply["evt"], "ERROR", "Falha RPC {}", reply["data"]["code"]);
                if reply["nonce"] == n.to_string() {
                    assert_eq!(reply["cmd"], "SET_ACTIVITY");
                    if let Some(expected) = &a {
                        let data = &reply["data"];
                        eprintln!(
                            "Recursos: {} {}",
                            data["assets"]["large_image"], data["assets"]["small_image"]
                        );
                        assert!(
                            data["assets"]["small_image"].as_str().is_some_and(
                                |url| url.ends_with(&format!("/{}.png", expected.icon))
                            )
                        );
                        assert_eq!(data["details"], expected.details);
                        assert!(data.get("state").is_none_or(Value::is_null));
                    }
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if a.is_some() {
            std::thread::sleep(Duration::from_secs(4));
        }
    }
    Ok(())
}
