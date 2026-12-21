//! Updates an installed NoteX from its GitHub releases.
//!
//! The latest release is read from the GitHub API. Its setup EXE for this architecture is
//! downloaded into the profile and run only when its SHA-256 matches the digest GitHub
//! publishes for the asset and it carries a valid Authenticode signature of the NoteX
//! publisher. Setup then waits for this process to end, updates the installation without
//! its wizard and starts NoteX again.

use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{ERROR_CANCELLED, GetLastError, HWND};
use windows_sys::Win32::Security::Cryptography::{
    CERT_NAME_STR_REVERSE_FLAG, CERT_X500_NAME_STR, CertNameToStrW, X509_ASN_ENCODING,
};
use windows_sys::Win32::Security::WinTrust::{
    WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO,
    WTD_CHOICE_FILE, WTD_DISABLE_MD2_MD4, WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT,
    WTD_REVOKE_WHOLECHAIN, WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
    WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust,
};
use windows_sys::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::large_utf8_loader::Progress;

/// `IDM_UPDATE_NPP` of the original: Help > Update NoteX.
pub(crate) const COMMAND: u16 = 47006;

const FEED: &str = "https://api.github.com/repos/froiibn/notex/releases/latest";
/// The subject of the certificate every NoteX release is signed with.
const PUBLISHER: &str = "CN=Seizia, O=Seizia, L=Cheongju-si, S=North Chungcheong, C=KR";
/// How often the automatic check asks GitHub, in seconds.
const INTERVAL: u64 = 24 * 60 * 60;
/// A setup larger than this is not a NoteX setup.
const LARGEST_SETUP: u64 = 256 << 20;

/// The Preferences choice of the original auto-updater mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mode {
    Off,
    AtStartup,
    AtExit,
}

pub(crate) fn mode() -> Mode {
    match crate::preferences::extra::with_current(|settings| settings.update_mode) {
        0 => Mode::Off,
        2 => Mode::AtExit,
        _ => Mode::AtStartup,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Version([u32; 3]);

impl Version {
    pub(crate) fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("the package version")
    }

    /// `0.1.24`, also as the release tag `notex-v0.1.24`.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix("notex-v").unwrap_or(text);
        let mut parts = text.split('.');
        let mut version = [0; 3];
        for part in &mut version {
            let digits = parts.next()?;
            if digits.is_empty() || digits.len() > 9 || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            *part = digits.parse().ok()?;
        }
        parts.next().is_none().then_some(Self(version))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [major, minor, patch] = self.0;
        write!(f, "{major}.{minor}.{patch}")
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Release {
    pub version: Version,
    /// The release page, for copies that are not installed.
    pub page: String,
    pub setup: Option<Asset>,
}

#[derive(Clone, Debug)]
pub(crate) struct Asset {
    pub name: String,
    url: String,
    size: u64,
    sha256: String,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

fn architecture() -> &'static str {
    if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" }
}

/// The release that GitHub reports as the latest, from its API answer.
pub(crate) fn parse_release(json: &str, architecture: &str) -> io::Result<Release> {
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|_| invalid("The release information could not be read"))?;
    let text = |value: &serde_json::Value, key: &str| value.get(key).and_then(|v| v.as_str()).map(str::to_owned);
    if value.get("draft").and_then(|v| v.as_bool()) == Some(true)
        || value.get("prerelease").and_then(|v| v.as_bool()) == Some(true)
    {
        return Err(invalid("The latest release is not a regular release"));
    }
    let version = text(&value, "tag_name")
        .as_deref()
        .and_then(Version::parse)
        .ok_or_else(|| invalid("The latest release has no NoteX version"))?;
    let page = text(&value, "html_url")
        .filter(|page| page.starts_with("https://github.com/"))
        .unwrap_or_else(|| "https://github.com/froiibn/notex/releases/latest".to_owned());
    let name = format!("NoteX-{version}-windows-{architecture}-setup.exe");
    let setup = value
        .get("assets")
        .and_then(|assets| assets.as_array())
        .into_iter()
        .flatten()
        .find(|asset| asset.get("name").and_then(|v| v.as_str()) == Some(name.as_str()))
        .map(|asset| -> io::Result<Asset> {
            let url = text(asset, "browser_download_url")
                .filter(|url| url.starts_with("https://github.com/"))
                .ok_or_else(|| invalid("The setup download is not on GitHub"))?;
            let sha256 = text(asset, "digest")
                .and_then(|digest| digest.strip_prefix("sha256:").map(str::to_ascii_lowercase))
                .filter(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
                .ok_or_else(|| invalid("The release publishes no SHA-256 for its setup"))?;
            let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            if size == 0 || size > LARGEST_SETUP {
                return Err(invalid("The setup download has an unexpected size"));
            }
            Ok(Asset { name: name.clone(), url, size, sha256 })
        })
        .transpose()?;
    Ok(Release { version, page, setup })
}

/// Asks GitHub for the latest release. Stops when `progress` is cancelled.
pub(crate) fn latest(progress: &Progress) -> io::Result<Release> {
    let mut json = Vec::new();
    crate::plugin_admin::update_request(FEED, &progress.cancel)?
        .take(4 << 20)
        .read_to_end(&mut json)?;
    parse_release(&String::from_utf8_lossy(&json), architecture())
}

/// Whether this copy was installed by setup, which can update it. A portable or development
/// copy is updated by hand.
pub(crate) fn installed() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|folder| folder.join(".notex-install.json")))
        .is_some_and(|record| record.is_file())
}

fn state_path() -> Option<PathBuf> {
    crate::identity::profile_dir().map(|profile| profile.join("update.json"))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// Whether the automatic check is due: a day after the last one.
pub(crate) fn due() -> bool {
    let checked = state_path()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| value.get("checked").and_then(|v| v.as_u64()));
    is_due(checked, now())
}

pub(crate) fn is_due(checked: Option<u64>, now: u64) -> bool {
    checked.is_none_or(|checked| checked > now || now - checked >= INTERVAL)
}

pub(crate) fn record_check() {
    if let Some(path) = state_path() {
        let _ = fs::write(path, format!("{{\"checked\":{}}}", now()));
    }
}

fn downloads() -> io::Result<PathBuf> {
    crate::identity::profile_dir()
        .map(|profile| profile.join("updates"))
        .ok_or_else(|| io::Error::other("The profile folder is not available"))
}

/// Downloads the setup of `asset` into the profile and checks it: its SHA-256 and its
/// signature. Earlier downloads are removed. The checked setup's path.
pub(crate) fn download(asset: &Asset, progress: &Progress) -> io::Result<PathBuf> {
    let folder = downloads()?;
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder)?;
    let partial = folder.join(format!("{}.part", asset.name));
    progress.total.store(asset.size, Ordering::Relaxed);
    {
        let mut source = crate::plugin_admin::update_request(&asset.url, &progress.cancel)?;
        let mut file = File::create(&partial)?;
        let mut buffer = vec![0; 64 * 1024];
        let mut done = 0u64;
        loop {
            let read = source.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            done += read as u64;
            if done > asset.size {
                return Err(invalid("The setup download is larger than announced"));
            }
            file.write_all(&buffer[..read])?;
            progress.done.store(done, Ordering::Relaxed);
        }
        file.sync_all()?;
        if done != asset.size {
            return Err(invalid("The setup download is incomplete"));
        }
    }
    let digest = crate::hash_tools::sha256_reader(File::open(&partial)?)?;
    if !digest.eq_ignore_ascii_case(&asset.sha256) {
        let _ = fs::remove_file(&partial);
        return Err(invalid("The downloaded setup does not match the release's SHA-256"));
    }
    let setup = folder.join(&asset.name);
    fs::rename(&partial, &setup)?;
    if let Err(error) = verify_publisher(&setup) {
        let _ = fs::remove_file(&setup);
        return Err(error);
    }
    Ok(setup)
}

/// Checks that `path` has a valid Authenticode signature of the NoteX publisher.
pub(crate) fn verify_publisher(path: &Path) -> io::Result<()> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: wide.as_ptr(),
        hFile: null_mut(),
        pgKnownSubject: null_mut(),
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT | WTD_DISABLE_MD2_MD4,
        ..unsafe { std::mem::zeroed() }
    };
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let status = unsafe { WinVerifyTrust(null_mut(), &mut action, (&raw mut data).cast::<c_void>()) };
    let subject = (status == 0).then(|| unsafe { signer_subject(data.hWVTStateData) }).flatten();
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    unsafe { WinVerifyTrust(null_mut(), &mut action, (&raw mut data).cast::<c_void>()) };
    if status != 0 {
        return Err(io::Error::other(format!(
            "The downloaded setup has no valid signature (0x{:08X})",
            status as u32
        )));
    }
    match subject {
        Some(subject) if subject == PUBLISHER => Ok(()),
        _ => Err(io::Error::other("The downloaded setup is not signed by the NoteX publisher")),
    }
}

/// The subject of the leaf certificate of the first signer, as `CN=…, O=…, C=…`.
unsafe fn signer_subject(state: windows_sys::Win32::Foundation::HANDLE) -> Option<String> {
    let provider = unsafe { WTHelperProvDataFromStateData(state) };
    if provider.is_null() {
        return None;
    }
    let signer = unsafe { WTHelperGetProvSignerFromChain(provider, 0, 0, 0) };
    if signer.is_null() || unsafe { (*signer).csCertChain } == 0 {
        return None;
    }
    let certificate = unsafe { (*(*signer).pasCertChain).pCert };
    if certificate.is_null() {
        return None;
    }
    let name = unsafe { &(*(*certificate).pCertInfo).Subject };
    let flags = CERT_X500_NAME_STR | CERT_NAME_STR_REVERSE_FLAG;
    let length = unsafe { CertNameToStrW(X509_ASN_ENCODING, name, flags, null_mut(), 0) };
    if length <= 1 {
        return None;
    }
    let mut buffer = vec![0u16; length as usize];
    let written = unsafe { CertNameToStrW(X509_ASN_ENCODING, name, flags, buffer.as_mut_ptr(), length) };
    Some(String::from_utf16_lossy(&buffer[..(written as usize).saturating_sub(1)]))
}

/// Starts the checked `setup`, which asks for administrator approval, waits for this
/// process to end and updates the installation; with `restart`, it then starts NoteX.
/// False when the approval was declined.
pub(crate) fn start_setup(owner: HWND, setup: &Path, restart: bool) -> io::Result<bool> {
    let file: Vec<u16> = setup.as_os_str().encode_wide().chain([0]).collect();
    let mut arguments = format!("--update {}", std::process::id());
    if restart {
        arguments.push_str(" --launch");
    }
    let arguments: Vec<u16> = arguments.encode_utf16().chain([0]).collect();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        hwnd: owner,
        lpVerb: null(),
        lpFile: file.as_ptr(),
        lpParameters: arguments.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..unsafe { std::mem::zeroed() }
    };
    if unsafe { ShellExecuteExW(&mut info) } != 0 {
        return Ok(true);
    }
    if unsafe { GetLastError() } == ERROR_CANCELLED {
        return Ok(false);
    }
    Err(io::Error::last_os_error())
}

#[cfg(test)]
#[path = "../tests/updater_tests.rs"]
mod tests;
