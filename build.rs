fn main() {
    // CoreAudio needs a microphone usage description even for a standalone executable.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo:rustc-link-arg-bin=voicelink=-Wl,-sectcreate,__TEXT,__info_plist,{root}/installer/Info.plist");
    }
    println!("cargo:rerun-if-changed=installer/Info.plist");
}
