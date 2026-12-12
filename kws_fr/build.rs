// Liaison avec libvosk.so : VOSK_LIB_DIR indique le dossier qui la contient.
fn main() {
    println!("cargo:rerun-if-env-changed=VOSK_LIB_DIR");
    if let Ok(dir) = std::env::var("VOSK_LIB_DIR") {
        println!("cargo:rustc-link-search=native={dir}");
    }
}
