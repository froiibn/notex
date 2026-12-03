#[path = "engine/mod.rs"]
mod engine;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        assert_eq!(
            std::env::var("CARGO_CFG_TARGET_POINTER_WIDTH").as_deref(),
            Ok("64"),
            "notex requires a 64-bit Windows target"
        );
    }
    println!("cargo:rerun-if-changed=notex.rc");
    println!("cargo:rerun-if-changed=notex.manifest");
    println!("cargo:rerun-if-changed=assets/icons.svg");
    println!("cargo:rerun-if-changed=assets/notex-icon-graffiti.ico");
    let source = format!(
        "#define NOTEX_VERSION_NUM {},{},{},0\n#define NOTEX_VERSION_TEXT \"{}\"\n{}",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH"),
        env!("CARGO_PKG_VERSION"),
        include_str!("notex.rc"),
    );
    let output_dir =
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo output directory"));
    let resource = output_dir.join("notex.rc");
    std::fs::write(
        output_dir.join("notex.manifest"),
        include_bytes!("notex.manifest"),
    )
    .expect("write notex manifest");
    std::fs::write(output_dir.join("notex.ico"), include_bytes!("assets/notex-icon-graffiti.ico"))
        .expect("write notex icon");
    std::fs::write(&resource, source).expect("write notex version resource");
    embed_resource::compile(
        resource,
        embed_resource::ParamsIncludeDirs([output_dir.as_os_str()]),
    )
    .manifest_required()
    .expect("compile notex version resource");
    engine::build();
}
