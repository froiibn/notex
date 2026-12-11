//! Locate read-only build inputs outside the NoteX checkout.
use std::path::{Path, PathBuf};

pub fn resolve(project: &Path, revision: &str, override_root: Option<&Path>) -> Result<PathBuf, &'static str> {
    let root = match override_root {
        Some(path) => path.to_path_buf(),
        None => project.parent().ok_or("NoteX checkout needs a parent directory")?
            .join("notex-upstream").join(revision),
    };
    if !root.is_absolute() || root.components().any(|part| matches!(part, std::path::Component::ParentDir)) {
        return Err("NOTEX_UPSTREAM_DIR must be an absolute path without parent traversal");
    }
    // Windows path comparisons are case insensitive, including override paths.
    let project = project.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let source = root.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    if source == project || source.starts_with(&(project + "\\")) {
        return Err("External upstream sources must be outside the NoteX checkout");
    }
    Ok(root)
}

pub fn root(manifest: &Path) -> PathBuf {
    let project = manifest.parent().expect("NoteX checkout directory");
    let pin: serde_json::Value = serde_json::from_str(include_str!("../scripts/upstream-source.json"))
        .expect("pinned upstream source metadata");
    let revision = pin["Revision"].as_str().expect("upstream revision");
    let override_root = std::env::var_os("NOTEX_UPSTREAM_DIR").map(PathBuf::from);
    resolve(project, revision, override_root.as_deref()).expect("external upstream source directory")
}
