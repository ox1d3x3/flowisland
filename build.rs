fn main() {
    println!("cargo:rerun-if-changed=assets");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        // What Windows shows about the program, in Task Manager and the file's properties.
        let v = std::env::var("CARGO_PKG_VERSION").unwrap();
        let here = std::env::var("CARGO_MANIFEST_DIR").unwrap().replace('\\', "/");
        let rc = std::fs::read_to_string("assets/app.rc").unwrap().replace("{words}", &v.replace('.', ",")).replace("{version}", &v).replace("{here}", &here);
        let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("app.rc");
        std::fs::write(&out, rc).unwrap();
        embed_resource::compile(out, embed_resource::NONE).manifest_optional().unwrap();
    }
}
