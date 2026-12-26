// Empacota os GIFs durante o build. O código-fonte mantém as cenas originais fáceis de inspecionar.
pub fn empacotar() {
    use std::{fs, path::PathBuf};
    println!("cargo:rerun-if-changed=../recursos/dicas");
    let pasta = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("dicas");
    fs::create_dir_all(&pasta).unwrap();
    for entrada in fs::read_dir("../recursos/dicas").unwrap() {
        let arquivo = entrada.unwrap();
        if arquivo.path().extension().is_some_and(|e| e == "gif") {
            let gif = fs::read(arquivo.path()).unwrap();
            let bytes = miniz_oxide::deflate::compress_to_vec(&gif, 1);
            fs::write(pasta.join(arquivo.file_name()), bytes).unwrap();
        }
    }
}
