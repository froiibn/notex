use std::path::PathBuf;
use std::sync::OnceLock;

use windows_sys::core::w;

pub const APP_NAME: &str = "NoteX";
pub const APP_NAME_W: *const u16 = w!("NoteX");
pub const WINDOW_CLASS: *const u16 = w!("notex");
/// The per-user data folder keeps its original spelling so existing profiles,
/// installer checks and path comparisons are unaffected by the display name.
const PROFILE_FOLDER: &str = "notex";
static PROFILE_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();
static RESOLVED_PROFILE: OnceLock<Option<PathBuf>> = OnceLock::new();

pub fn set_profile_override(path: PathBuf) -> std::io::Result<()> {
    let path = std::path::absolute(path)?;
    PROFILE_OVERRIDE
        .set(path)
        .map_err(|_| std::io::Error::other("Profile already selected"))
}

pub fn profile_dir() -> Option<PathBuf> {
    if let Some(path) = PROFILE_OVERRIDE.get() {
        return Some(path.clone());
    }
    // Explicit profiles remain authoritative. Cloud relocation applies to the
    // normal profile and is pinned for this process until the next launch.
    if let Some(path)=std::env::var_os("NOTEX_PROFILE_DIR").filter(|p|!p.is_empty()) {return Some(PathBuf::from(path));}
    RESOLVED_PROFILE.get_or_init(||profile_anchor().map(|base|crate::preferences::extra::cloud::resolve(&base))).clone()

}

pub(crate) fn session_profile_dir()->Option<PathBuf>{profile_anchor()}

pub(crate) fn profile_anchor() -> Option<PathBuf> {
    if let Some(path)=PROFILE_OVERRIDE.get(){return Some(path.clone());}
    if let Some(path)=std::env::var_os("NOTEX_PROFILE_DIR").filter(|p|!p.is_empty()){return Some(path.into());}
    std::env::current_exe().ok().and_then(|exe|exe.parent().map(PathBuf::from))
        .filter(|directory|directory.join("notex.portable").is_file()).map(|directory|directory.join("notex-profile"))
        .or_else(||std::env::var_os("LOCALAPPDATA").map(|root|PathBuf::from(root).join(PROFILE_FOLDER)))
}

pub fn portable_profile() -> std::io::Result<PathBuf> {
    let executable = std::env::current_exe()?;
    let directory = executable
        .parent()
        .ok_or_else(|| std::io::Error::other("The executable has no parent directory"))?;
    Ok(directory.join("notex-profile"))
}
