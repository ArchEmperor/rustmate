use slint_build::{CompilerConfiguration, EmbedResourcesKind};

fn main() {
    let config = CompilerConfiguration::new().embed_resources(EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("src/bin/rustmate-tray/ui/window.slint", config).unwrap();

    let manifest = "src/bin/rustmate-tray/rustmate-tray.manifest";
    let icon = "assets/icon.ico";
    println!("cargo:rerun-if-changed={manifest}");
    println!("cargo:rerun-if-changed={icon}");
    winresource::WindowsResource::new()
        .set("ProductName", "RustMate")
        .set("FileDescription", "RustMate")
        .set_icon(icon)
        .set_manifest_file(manifest)
        .compile_for("rustmate-tray")
        .unwrap();
}
