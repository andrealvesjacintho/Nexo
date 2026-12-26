//! Usa o compilador de recursos do Windows SDK para vincular o ICO de autoria do usuário.
use std::{env, fs, path::PathBuf, process::Command};
#[path = "src/interface/compactar_dicas.rs"]
mod dicas;
fn main() {
    dicas::empacotar();
    println!("cargo:rerun-if-changed=../recursos/logo/nexo.ico");
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = fs::read_dir(sdk)
        .unwrap()
        .flatten()
        .map(|e| e.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .expect("Instale o Windows SDK");
    // Trabalha no diretório de saída para que o arquivo RC não contenha caminhos com acentos.
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::copy("../recursos/logo/nexo.ico", out.join("nexo.ico")).unwrap();
    fs::write(out.join("nexo.rc"), "101 ICON \"nexo.ico\"\r\n").unwrap();
    assert!(
        Command::new(rc)
            .current_dir(&out)
            .args(["/nologo", "nexo.rc"])
            .status()
            .unwrap()
            .success()
    );
    println!(
        "cargo:rustc-link-arg-bin=nexo={}",
        out.join("nexo.res").display()
    );
}
