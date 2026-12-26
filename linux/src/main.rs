// Núcleo compartilhado com a edição Windows. A janela e a renderização usam GTK, Cairo e Pango.
#[path = "../../codigo/src/quadro/quadro_camera.rs"]
mod camera;
#[path = "../../codigo/src/interface/catalogo.rs"]
mod catalogo;
#[path = "../../codigo/src/quadro/dib.rs"]
mod clipboard;
#[path = "../../codigo/src/quadro/quadro_modelo.rs"]
mod model;
#[path = "../../codigo/src/texto/texto_documento.rs"]
mod rich;
#[path = "../../codigo/src/conexoes/corda_fisica.rs"]
mod rope;
#[path = "../../codigo/src/armazenamento/armazenamento_sqlite.rs"]
mod storage;
#[path = "../../codigo/src/quadro/quadro_copia.rs"]
mod transfer;

use anyhow::{Context, Result, bail, ensure};
use camera::{Camera, Point};
use gtk::{self, gdk, gio, glib, prelude::*};
use model::{
    Board, Cord, Crop, Drawing, Editor, Frame, Id, Image, Ink, Kind, Pin, Shape, StrokePoint,
};
use rich::{Document, RichText};
use sessao::*;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap},
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};
use storage::{Assets, State, Storage};
use transfer::Fragment;
fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}
mod arte;
mod gestos;
mod sessao;

use gestos::Pedido;
use janela::*;
use std::time::Duration;

const ID_APP: &str = "io.github.andrealvesjacintho.Nexo";
// Os sinais de GTK recebem uma referência fraca, sem ciclos entre janela, botões e aplicação.
macro_rules! agir {
    ($ui:expr, |$u:ident| $corpo:expr) => {{
        let fraco = Rc::downgrade($ui);
        move || {
            if let Some($u) = fraco.upgrade() {
                $corpo;
            }
        }
    }};
}
mod arquivos;
mod atividade;
mod comandos;
mod dicas;
mod escrita;
mod janela;
mod painel;
mod png;
mod preferencias;
mod quadros;

fn main() -> glib::ExitCode {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--version")
    {
        println!("Nexo {}", env!("CARGO_PKG_VERSION"));
        return glib::ExitCode::SUCCESS;
    }
    let app = gtk::Application::builder()
        .application_id(ID_APP)
        .flags(gio::ApplicationFlags::HANDLES_OPEN | gio::ApplicationFlags::NON_UNIQUE)
        .build();
    let principal: Rc<RefCell<Option<Rc<Ui>>>> = Default::default();
    let janela = principal.clone();
    app.connect_activate(move |a| {
        if let Some(u) = janela.borrow().as_ref() {
            u.win.present();
            return;
        }
        *janela.borrow_mut() = Some(Ui::nova(a));
    });
    app.connect_open(move |a, arquivos, _| {
        a.activate();
        if let Some(u) = principal.borrow().as_ref() {
            u.arquivos(arquivos.iter().filter_map(gio::File::path).collect());
        }
    });
    app.run()
}
