// Inicializa o Nexo e apresenta falhas de inicialização.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[path = "aplicacao/aplicacao_estado.rs"]
mod app;
#[path = "quadro/quadro_camera.rs"]
mod camera;
#[path = "quadro/quadro_transferencia.rs"]
mod clipboard;
#[path = "quadro/quadro_copia.rs"]
mod transfer;
// O protótipo isolado também usa Graphics::label e seu formato de texto.
#[allow(dead_code)]
#[path = "interface/interface_graficos.rs"]
mod graphics;
#[path = "armazenamento/midia_imagens.rs"]
mod media;
#[path = "quadro/quadro_modelo.rs"]
mod model;
#[path = "texto/texto_documento.rs"]
mod rich;
#[path = "conexoes/corda_fisica.rs"]
mod rope;
#[path = "armazenamento/armazenamento_sqlite.rs"]
mod storage;
#[path = "interface/interface_componentes.rs"]
mod ui;
#[path = "aplicacao/aplicacao_janela.rs"]
mod window;

// Inicia o executável e encaminha falhas ao usuário.
fn main() {
    if let Err(error) = window::run() {
        eprintln!("{error:#}");
        use windows::{
            Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
            core::{PCWSTR, w},
        };
        let message: Vec<_> = format!("Não foi possível iniciar o Nexo.\n{error:#}")
            .encode_utf16()
            .chain([0])
            .collect();
        unsafe {
            MessageBoxW(
                None,
                PCWSTR(message.as_ptr()),
                w!("Nexo"),
                MB_OK | MB_ICONERROR,
            );
        }
        std::process::exit(1);
    }
}
