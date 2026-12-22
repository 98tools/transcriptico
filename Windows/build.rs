fn main() {
    println!("cargo:rerun-if-changed=assets/transcriptico.rc");
    println!("cargo:rerun-if-changed=assets/transcriptico.ico");
    embed_resource::compile("assets/transcriptico.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
