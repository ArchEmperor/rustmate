fn main() {
    slint_build::compile("src/bin/aero-tray/window.slint").unwrap();

    let manifest = "src/bin/aero-tray/aero-tray.manifest";
    let path = std::env::current_dir().unwrap().join(manifest);
    println!("cargo:rerun-if-changed={manifest}");
    println!("cargo:rustc-link-arg-bin=aero-tray=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bin=aero-tray=/MANIFESTUAC:NO");
    println!(
        "cargo:rustc-link-arg-bin=aero-tray=/MANIFESTINPUT:{}",
        path.display()
    );
}
