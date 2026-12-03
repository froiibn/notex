use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn prepare(repository: &Path, output: &Path) -> PathBuf {
    let original = repository.join("scintilla/src/PositionCache.cxx");
    println!("cargo:rerun-if-changed={}", original.display());
    let source = fs::read_to_string(original)
        .expect("read Scintilla PositionCache")
        .replace("\r\n", "\n");
    let (before_wrap, wrap, after_wrap) = super::scintilla_line_wrap_sources::parts(&source);
    fs::write(output.join("notex_reference_line_wrap.inc"), wrap)
        .expect("write original line wrap fixture");
    let mut source = format!("{before_wrap}{after_wrap}");
    super::scintilla_brace_overlay_sources::replace(&mut source, output);
    super::scintilla_x_positions_sources::strip(&mut source, output);
    super::scintilla_representation_sources::strip(&mut source, output);
    super::scintilla_subline_lookup_sources::replace(&mut source, output);
    super::scintilla_line_layout_cache_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_line_layout_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_representation_storage_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_break_finder_sources::replace(&mut source, &repository.join("rust-port"), output);
    super::scintilla_break_construct_sources::replace(&mut source, &repository.join("rust-port"), output);
    let cache_start = source
        .find("\nclass PositionCacheEntry {")
        .expect("Scintilla width cache begins with PositionCacheEntry");
    let (layout, cache) = source.split_at(cache_start);
    let helper_start = layout
        .find("constexpr bool GraphicASCII(")
        .expect("Scintilla width cache ASCII predicate");
    let helper_end = helper_start
        + layout[helper_start..]
            .find("\n}\n\n}")
            .expect("end of Scintilla width cache ASCII predicate")
        + "\n}".len();
    let reference = format!("{}\n{cache}", &layout[helper_start..helper_end]);
    fs::write(output.join("notex_reference_position_cache.inc"), reference)
        .expect("write original width cache fixture");

    let layout_path = output.join("notex_scintilla_position_layout.cxx");
    fs::write(
        &layout_path,
        format!("{}{}", &layout[..helper_start], &layout[helper_end..]),
    )
    .expect("write Scintilla position layout source");
    layout_path
}
