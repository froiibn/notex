use std::ffi::{OsStr, OsString};
use std::io;
use std::ops::Range;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

use windows_sys::Win32::System::Environment::GetCommandLineW;

const QUOTE: u16 = b'"' as u16;
const BACKSLASH: u16 = b'\\' as u16;

#[derive(Default)]
pub struct Startup {
    pub files: Vec<PathBuf>,
    pub plugins: Vec<PathBuf>,
    pub load_installed_plugins: bool,
    pub apply_plugin_changes: bool,
    pub profile: Option<PathBuf>,
    pub portable: bool,
    pub system_tray: bool,
    pub shell_action: Option<crate::shell_registration::Action>,
    pub plugin_message: Option<OsString>,
    pub export_function_list: bool,
    pub quick_print: bool,
    pub help: bool,
    pub show_loading_time: bool,
    pub no_session: bool,
    pub no_plugins: bool,
    pub multi_instance: bool,
    pub always_on_top: bool,
    pub hide_tab_bars: bool,
    pub session_files: bool,
    pub folders_as_workspace: bool,
    pub recursive: bool,
    pub read_only: bool,
    pub all_read_only: bool,
    pub forbid_saving: bool,
    pub monitor: bool,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub position: Option<usize>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub language: Option<String>,
    pub user_language: Option<String>,
    pub title_suffix: Option<String>,
    pub locale: Option<String>,
}

impl Startup {
    pub fn from_process() -> io::Result<Self> {
        let arguments = std::env::args_os().skip(1).collect();
        let command_line = unsafe { GetCommandLineW() };
        if command_line.is_null() {
            return Self::parse(arguments);
        }
        // Windows owns the NUL-terminated UTF-16 buffer for this process.
        let raw = unsafe {
            let mut length = 0;
            while *command_line.add(length) != 0 {
                length += 1;
            }
            std::slice::from_raw_parts(command_line, length)
        };
        Self::parse_process(raw, arguments)
    }

    fn parse_process(raw: &[u16], arguments: Vec<OsString>) -> io::Result<Self> {
        let ignored_index = option_tokens(&arguments)
            .find_map(|(index, argument)| (argument == "-z").then_some(index));
        let Some(index) = ignored_index else {
            return Self::parse(arguments);
        };
        let notepad_style = option_tokens(&arguments[..index])
            .any(|(_, argument)| argument == "-notepadStyleCmdline");
        let mut spans = raw_arguments(raw);
        let (file, print) = if let Some(ignored) = spans.nth(index + 1) {
            let print = notepad_style
                && arguments
                    .get(index + 2)
                    .is_some_and(|argument| argument == "/p" || argument == "/P");
            let boundary = if print {
                spans.next().map_or(ignored.end, |span| span.end)
            } else {
                ignored.end
            };
            (notepad_path(&raw[boundary..]), print)
        } else {
            (None, false)
        };
        let options = arguments
            .into_iter()
            .take(index)
            .chain(print.then(|| OsString::from("/p")));
        let mut startup = Self::parse(options)?;
        startup.files.extend(file);
        Ok(startup)
    }

    fn parse(arguments: impl IntoIterator<Item = OsString>) -> io::Result<Self> {
        let mut result = Self::default();
        let arguments: Vec<_> = arguments.into_iter().collect();
        let notepad_style =
            option_tokens(&arguments).any(|(_, argument)| argument == "-notepadStyleCmdline");
        let mut arguments = arguments.into_iter();
        let mut options = true;
        while let Some(argument) = arguments.next() {
            if !options {
                result.files.push(argument.into());
                continue;
            }
            match argument.to_str() {
                Some("--") => options = false,
                Some("--help" | "-h") => result.help = true,
                Some("-loadingTime") => result.show_loading_time = true,
                Some("--no-session" | "-nosession") => result.no_session = true,
                Some("-noPlugin") => result.no_plugins = true,
                Some("-pluginMessage=") => {}
                Some("--load-installed-plugins") => result.load_installed_plugins = true,
                Some("--apply-plugin-changes") => result.apply_plugin_changes = true,
                Some("-notabbar") => result.hide_tab_bars = true,
                Some("-alwaysOnTop") => result.always_on_top = true,
                Some("-openSession") => result.session_files = true,
                Some("-openFoldersAsWorkspace") => result.folders_as_workspace = true,
                Some("-r") => result.recursive = true,
                Some("-ro") => result.read_only = true,
                Some("-monitor" | "-monitoringMode") => result.monitor = true,
                Some("-fullReadOnly") => result.all_read_only = true,
                Some("-fullReadOnlySavingForbidden") => {
                    result.all_read_only = true;
                    result.forbid_saving = true;
                }
                Some("-multiInst" | "--multi-instance") => result.multi_instance = true,
                Some("--portable") => result.portable = true,
                Some("-systemtray" | "--system-tray") => result.system_tray = true,
                Some("--register-shell" | "--unregister-shell") => {
                    use crate::shell_registration::Action;
                    let action = if argument == "--register-shell" {
                        Action::Register
                    } else {
                        Action::Unregister
                    };
                    if result.shell_action.is_some_and(|current| current != action) {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidInput,
                            "Choose one shell registration action",
                        ));
                    }
                    result.shell_action = Some(action);
                }
                Some("-export=functionList") => result.export_function_list = true,
                Some("-quickPrint") => result.quick_print = true,
                Some("/p" | "/P") if notepad_style => result.quick_print = true,
                Some("-notepadStyleCmdline") => {
                    result.multi_instance = true;
                    result.no_session = true;
                    result.hide_tab_bars = true;
                }
                Some("--plugin") => result
                    .plugins
                    .push(required_path(&mut arguments, "--plugin")?),
                Some("--profile") => {
                    result.profile = Some(required_path(&mut arguments, "--profile")?)
                }
                _ => {
                    if let Some(path) = suffix(&argument, "-settingsDir=") {
                        result.profile = Some(path.into());
                    } else if let Some(language) = suffix(&argument, "-udl=") {
                        result.user_language = Some(language.to_string_lossy().into_owned());
                    } else if let Some(title) = suffix(&argument, "-titleAdd=") {
                        result.title_suffix = Some(title.to_string_lossy().into_owned());
                    } else if let Some(locale) = suffix(&argument, "-L") {
                        result.locale = Some(locale.to_string_lossy().into_owned());
                    } else if let Some(message) = suffix(&argument, "-pluginMessage=") {
                        result.plugin_message = Some(message);
                    } else if let Some(value) = numeric::<usize>(&argument, "-n") {
                        result.line = Some(value.saturating_sub(1));
                    } else if let Some(value) = numeric::<usize>(&argument, "-c") {
                        result.column = Some(value.saturating_sub(1));
                    } else if let Some(value) = numeric(&argument, "-p") {
                        result.position = Some(value);
                    } else if let Some(value) = numeric(&argument, "-x") {
                        result.x = Some(value);
                    } else if let Some(value) = numeric(&argument, "-y") {
                        result.y = Some(value);
                    } else if let Some(language) = suffix(&argument, "-l") {
                        result.language = Some(language.to_string_lossy().into_owned());
                    } else {
                        result.files.push(argument.into());
                    }
                }
            }
        }
        if result.no_plugins || !crate::plugins::PLUGINS_SUPPORTED {
            result.plugins.clear();
            result.load_installed_plugins = false;
        }
        if !crate::plugins::PLUGINS_SUPPORTED {
            result.apply_plugin_changes = false;
            result.plugin_message = None;
        }
        if result.quick_print {
            result.no_session = true;
            result.system_tray = false;
        }
        Ok(result)
    }
}

fn option_tokens(arguments: &[OsString]) -> impl Iterator<Item = (usize, &OsStr)> {
    let mut arguments = arguments.iter().enumerate();
    std::iter::from_fn(move || {
        let (index, argument) = arguments.next()?;
        if argument == "--" {
            return None;
        }
        if argument == "--profile" || argument == "--plugin" {
            arguments.next();
        }
        Some((index, argument.as_os_str()))
    })
}

fn separator(unit: u16) -> bool {
    unit == u16::from(b' ') || unit == u16::from(b'\t')
}

// Locate argument boundaries without re-decoding normal arguments from
// std::env::args_os. argv[0] has separate Windows rules for quotes.
fn raw_arguments(raw: &[u16]) -> impl Iterator<Item = Range<usize>> {
    let mut quoted = false;
    let mut cursor = raw
        .iter()
        .position(|&unit| {
            if unit == QUOTE {
                quoted = !quoted;
            }
            !quoted && separator(unit)
        })
        .unwrap_or(raw.len());
    std::iter::from_fn(move || {
        while raw.get(cursor).is_some_and(|&unit| separator(unit)) {
            cursor += 1;
        }
        let start = cursor;
        let mut quoted = false;
        let mut odd_backslashes = false;
        while let Some(&unit) = raw.get(cursor) {
            if !quoted && separator(unit) {
                break;
            }
            if unit == QUOTE && !odd_backslashes {
                if quoted && raw.get(cursor + 1) == Some(&QUOTE) {
                    cursor += 1;
                } else {
                    quoted = !quoted;
                }
            }
            odd_backslashes = unit == BACKSLASH && !odd_backslashes;
            cursor += 1;
        }
        (start != cursor).then_some(start..cursor)
    })
}

fn notepad_path(raw: &[u16]) -> Option<PathBuf> {
    let start = raw.iter().position(|&unit| !separator(unit))?;
    let mut path = &raw[start..];
    if let Some(quoted) = path.strip_prefix(&[QUOTE]) {
        match quoted.iter().position(|&unit| unit == QUOTE) {
            Some(end) if quoted[end + 1..].iter().copied().all(separator) => {
                path = &quoted[..end];
            }
            None => path = quoted,
            _ => {}
        }
    }
    (!path.is_empty()).then(|| OsString::from_wide(path).into())
}

fn required_path(
    arguments: &mut impl Iterator<Item = OsString>,
    name: &str,
) -> io::Result<PathBuf> {
    arguments
        .next()
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{name} requires a path"),
            )
        })
}

fn numeric<T: std::str::FromStr>(argument: &OsStr, prefix: &str) -> Option<T> {
    suffix(argument, prefix)?.to_str()?.parse().ok()
}

fn suffix(argument: &OsStr, prefix: &str) -> Option<OsString> {
    let mut argument = argument.encode_wide();
    for unit in prefix.encode_utf16() {
        if argument.next()? != unit {
            return None;
        }
    }
    let rest: Vec<_> = argument.collect();
    (!rest.is_empty()).then(|| OsString::from_wide(&rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(raw: &str, argv: &[&str]) -> Startup {
        Startup::parse_process(
            &raw.encode_utf16().collect::<Vec<_>>(),
            argv.iter().map(OsString::from).collect(),
        )
        .unwrap()
    }

    #[test]
    fn plugin_options_load_nothing_and_open_no_file() {
        let startup = parse(
            "",
            &[
                "--plugin",
                r"C:\a.dll",
                "--load-installed-plugins",
                "--apply-plugin-changes",
                "-pluginMessage=text",
                r"C:\a.txt",
            ],
        );
        assert!(startup.plugins.is_empty());
        assert!(!startup.load_installed_plugins && !startup.apply_plugin_changes);
        assert!(startup.plugin_message.is_none());
        assert_eq!(startup.files, [PathBuf::from(r"C:\a.txt")]);
    }

    #[test]
    fn replacement_keeps_the_utf16_tail_and_skips_only_the_executable() {
        let raw = r#""C:\Program Files\notex.exe" -ro -notepadStyleCmdline -z  "C:\Program Files\Notepad.exe"    C:\작업  파일\one   two.txt"#;
        let startup = parse(
            raw,
            &[
                "-ro",
                "-notepadStyleCmdline",
                "-z",
                r"C:\Program Files\Notepad.exe",
                r"C:\작업",
                r"파일\one",
                "two.txt",
            ],
        );
        assert_eq!(
            startup.files,
            [PathBuf::from(r"C:\작업  파일\one   two.txt")]
        );
        assert!(startup.read_only && startup.no_session && startup.multi_instance);
        assert!(!startup.quick_print);

        let startup = parse(
            r#"notex.exe -z notepad.exe  "C:\path  with spaces.txt"  "#,
            &["-z", "notepad.exe", r"C:\path  with spaces.txt"],
        );
        assert_eq!(startup.files, [PathBuf::from(r"C:\path  with spaces.txt")]);

        let mut raw: Vec<u16> = "notex.exe -z notepad.exe  -ro  ".encode_utf16().collect();
        raw.extend([0xD800, u16::from(b' ')]);
        let startup = Startup::parse_process(
            &raw,
            vec![
                "-z".into(),
                "notepad.exe".into(),
                "-ro".into(),
                OsString::from_wide(&[0xD800]),
            ],
        )
        .unwrap();
        let mut expected: Vec<u16> = "-ro  ".encode_utf16().collect();
        expected.extend([0xD800, u16::from(b' ')]);
        assert_eq!(
            startup.files[0]
                .as_os_str()
                .encode_wide()
                .collect::<Vec<_>>(),
            expected,
        );
        assert!(!startup.read_only);
    }

    #[test]
    fn replacement_preserves_print_options_and_normal_delimiters() {
        let startup = parse(
            r#"notex.exe -notepadStyleCmdline -z notepad.exe /P "C:\to  print.txt""#,
            &[
                "-notepadStyleCmdline",
                "-z",
                "notepad.exe",
                "/P",
                r"C:\to  print.txt",
            ],
        );
        assert!(startup.quick_print);
        assert_eq!(startup.files, [PathBuf::from(r"C:\to  print.txt")]);

        let startup = parse(
            "notex.exe -- -z notepad.exe two files",
            &["--", "-z", "notepad.exe", "two", "files"],
        );
        assert_eq!(
            startup.files,
            ["-z", "notepad.exe", "two", "files"].map(PathBuf::from)
        );
        let startup = parse(
            "notex.exe --profile -z one two",
            &["--profile", "-z", "one", "two"],
        );
        assert_eq!(startup.profile, Some(PathBuf::from("-z")));
        assert_eq!(startup.files, ["one", "two"].map(PathBuf::from));
        assert!(parse("notex.exe -z", &["-z"]).files.is_empty());
        assert!(
            parse("notex.exe -z notepad.exe", &["-z", "notepad.exe"])
                .files
                .is_empty()
        );
    }
}
