//! Presença pelo socket do cliente Discord local, sem autenticação ou acesso à rede.
use super::*;
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    sync::mpsc,
};
const APP_ID: &str = "1584564278059466935";

#[derive(Clone, PartialEq)]
struct Activity {
    details: &'static str,
    icon: &'static str,
    board: Option<String>,
}

// Só o nome legível é incluído, mediante consentimento separado.
fn activity(tool: Option<usize>, board: Option<String>) -> Activity {
    // Os ícones brancos e os antigos compartilham nomes no portal. Use o ID de cada arte branca.
    let (details, icon) = match tool {
        None | Some(11..) => ("Na biblioteca", "nexologo"),
        Some(0) => ("Organizando o quadro", "1584570075439038504"),
        Some(1) => ("Navegando pelo quadro", "1584570023853428830"),
        Some(2) => ("Posicionando pinos", "1584570027556872264"),
        Some(3) => ("Conectando pistas", "1584569708164685986"),
        Some(4) => ("Editando texto", "1584570087036293201"),
        Some(5) => ("Escrevendo uma nota", "1584570032523051038"),
        Some(6) => ("Traçando linhas", "1584570006522437697"),
        Some(7) => ("Desenhando setas", "1584570083337052273"),
        Some(8) => ("Desenhando", "1584570038164398263"),
        Some(9) => ("Destacando trechos", "1584570015649374330"),
        Some(10) => ("Apagando traços", "1584569972229808208"),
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
    let inicio = INICIO.get_or_init(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    });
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
pub struct Atividade {
    canal: Option<mpsc::Sender<Activity>>,
    ultima: Option<Activity>,
}
impl Atividade {
    pub fn parar(&mut self) {
        *self = Self::default()
    }
    pub fn atualizar(&mut self, p: &Preferencias, s: Option<&Sessao>) {
        if !p.discord || cfg!(test) {
            self.parar();
            return;
        }
        let a = activity(
            s.map(|x| x.ferramenta),
            s.filter(|_| p.nome_discord).map(|x| nome(&x.caminho)),
        );
        if self.ultima.as_ref() == Some(&a) {
            return;
        }
        let canal = self.canal.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            #[cfg(unix)]
            std::thread::spawn(move || trabalhar(rx));
            #[cfg(not(unix))]
            drop(rx);
            tx
        });
        if canal.send(a.clone()).is_ok() {
            self.ultima = Some(a)
        } else {
            self.parar()
        }
    }
}
fn escrever(stream: &mut impl Write, op: u32, bytes: &[u8]) -> Result<()> {
    stream.write_all(&op.to_le_bytes())?;
    stream.write_all(&(bytes.len() as u32).to_le_bytes())?;
    stream.write_all(bytes)?;
    Ok(())
}
fn ler(stream: &mut (impl Read + Write)) -> Result<Value> {
    loop {
        let mut op = [0; 4];
        let mut len = [0; 4];
        stream.read_exact(&mut op)?;
        stream.read_exact(&mut len)?;
        let n = u32::from_le_bytes(len) as usize;
        ensure!(n <= 1024 * 1024, "Resposta muito grande.");
        let mut corpo = vec![0; n];
        stream.read_exact(&mut corpo)?;
        match u32::from_le_bytes(op) {
            1 => return Ok(serde_json::from_slice(&corpo)?),
            3 => escrever(stream, 4, &corpo)?,
            _ => bail!("Conexão interrompida."),
        }
    }
}
#[cfg(unix)]
fn conectar() -> Result<std::os::unix::net::UnixStream> {
    use std::os::unix::net::UnixStream;
    let raiz = glib::user_runtime_dir();
    for dir in [raiz.clone(), raiz.join("app/com.discordapp.Discord")] {
        for i in 0..10 {
            if let Ok(mut canal) = UnixStream::connect(dir.join(format!("discord-ipc-{i}"))) {
                canal.set_read_timeout(Some(Duration::from_millis(1200)))?;
                canal.set_write_timeout(Some(Duration::from_millis(1200)))?;
                escrever(
                    &mut canal,
                    0,
                    json!({"v":1,"client_id":APP_ID}).to_string().as_bytes(),
                )?;
                if ler(&mut canal)?["evt"] == "READY" {
                    return Ok(canal);
                }
            }
        }
    }
    bail!("Discord indisponível.")
}
#[cfg(unix)]
fn trabalhar(rx: mpsc::Receiver<Activity>) {
    let mut canal = None;
    let Ok(mut atual) = rx.recv() else { return };
    let mut n = 0u64;
    let mut sujo = true;
    loop {
        if canal.is_none() {
            canal = conectar().ok();
            sujo = true;
        }
        if let Some(s) = canal.as_mut()
            && sujo
        {
            n += 1;
            let pedido = json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":payload(&atual)},"nonce":n.to_string()});
            if escrever(s, 1, pedido.to_string().as_bytes())
                .and_then(|_| ler(s))
                .is_err()
            {
                canal = None
            }
            sujo = false;
        }
        let inicio = std::time::Instant::now();
        let tempo = Duration::from_secs(if canal.is_none() { 10 } else { 3 });
        while inicio.elapsed() < tempo {
            match rx.recv_timeout(tempo.saturating_sub(inicio.elapsed())) {
                Ok(a) => {
                    atual = a;
                    sujo = true;
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
                Err(mpsc::RecvTimeoutError::Timeout) => break,
            }
        }
        // Renova periodicamente após uma reinicialização do cliente.
        if !sujo && canal.is_some() {
            use std::os::unix::io::AsRawFd;
            let mut evento = libc::pollfd {
                fd: canal.as_ref().unwrap().as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // O descritor pertence à própria thread e continua válido durante a consulta.
            if unsafe { libc::poll(&mut evento, 1, 0) } > 0
                && evento.revents & (libc::POLLHUP | libc::POLLERR) != 0
            {
                canal = None
            }
        }
    }
}
