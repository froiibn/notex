use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;

use crate::document::{self, Encoding, SaveTarget};
use crate::editor::Editor;
use crate::prompt::{Input, InputValue, prompt, prompt_with_limit};

pub const SEARCH: u16 = 42075;
pub const CONFIGURE: u16 = 42076;
const PLACEHOLDER: &str = "$(CURRENT_WORD)";
const GOOGLE: &str = "https://www.google.com/search?q=$(CURRENT_WORD)";
const MAX_TEMPLATE: usize = 2048;
const MAX_PROFILE_BYTES: u64 = 16 * 1024;

pub(crate) fn preference_values(profile: &Path) -> io::Result<serde_json::Value> {
    serde_json::to_value(load(Some(profile))?).map_err(io::Error::other)
}

#[derive(Deserialize, Serialize)]
struct Settings {
    choice: u8,
    custom: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            choice: 2,
            custom: String::new(),
        }
    }
}

impl Settings {
    fn template(&self) -> &str {
        match self.choice {
            0 if web_template(&self.custom) => &self.custom,
            1 | 3 => "https://duckduckgo.com/?q=$(CURRENT_WORD)",
            4 => "https://search.yahoo.com/search?q=$(CURRENT_WORD)",
            5 => "https://stackoverflow.com/search?q=$(CURRENT_WORD)",
            _ => GOOGLE,
        }
    }
}

pub(crate) fn web_template(value: &str) -> bool {
    let host = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"));
    value.len() <= MAX_TEMPLATE * 4
        && host.is_some_and(|host| !host.is_empty() && !host.starts_with(['/', '\\', '?', '#']))
        && !value
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control() || ch == '"')
}

fn load(profile: Option<&Path>) -> io::Result<Settings> {
    let Some(profile) = profile else {
        return Ok(Settings::default());
    };
    match File::open(profile.join("internet-search.json")) {
        Ok(file) => {
            let mut bytes = Vec::new();
            file.take(MAX_PROFILE_BYTES + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 > MAX_PROFILE_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Search engine settings are too large",
                ));
            }
            Ok(serde_json::from_slice(&bytes)?)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            crate::shortcuts_xml::read_profile(profile, "config.xml", |root| {
                let mut settings = Settings::default();
                for entry in root
                    .children("GUIConfigs")
                    .flat_map(|group| group.children("GUIConfig"))
                {
                    if entry.attribute("name")?.as_deref() == Some("searchEngine") {
                        settings.choice = entry.number("searchEngineChoice")?.unwrap_or(2);
                        settings.custom =
                            entry.attribute("searchEngineCustom")?.unwrap_or_default();
                        settings.custom.retain(|ch| !ch.is_whitespace());
                    }
                }
                Ok(settings)
            })
        }
        Err(error) => Err(error),
    }
}

pub fn configure(owner: HWND) -> io::Result<()> {
    let profile = crate::identity::profile_dir()
        .ok_or_else(|| io::Error::other("No profile is available"))?;
    fs::create_dir_all(&profile)?;
    let path = profile.join("internet-search.json");
    let approval = SaveTarget::capture(&path)?;
    let mut settings = load(Some(&profile))?;
    let choices = [2, 1, 4, 5, 0];
    let current = if settings.choice == 3 {
        1
    } else {
        settings.choice
    };
    let names = [
        "Google",
        "DuckDuckGo",
        "Yahoo!",
        "Stack Overflow",
        "Custom URL",
    ]
    .map(str::to_owned);
    let Some(InputValue::Selection(selected)) = prompt(
        owner,
        "Internet Search Engine",
        "Search provider",
        Input::Select {
            names: &names,
            selected: choices
                .iter()
                .position(|&choice| choice == current)
                .unwrap_or(0),
        },
    )?
    else {
        return Ok(());
    };
    settings.choice = choices[selected];
    if settings.choice == 0 {
        let Some(InputValue::Text(custom)) = prompt_with_limit(
            owner,
            "Internet Search Engine",
            "HTTP or HTTPS URL. Use $(CURRENT_WORD) for the search text.",
            Input::Text {
                initial: &settings.custom,
                numeric: false,
            },
            MAX_TEMPLATE,
        )?
        else {
            return Ok(());
        };
        if !web_template(&custom) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter a valid HTTP or HTTPS URL",
            ));
        }
        settings.custom = custom;
    }
    document::save_approved(
        &path,
        &serde_json::to_string(&settings)?,
        Encoding::Utf8,
        Some(&approval),
    )
}

fn search_url(template: &str, term: &str) -> String {
    let mut escaped = String::with_capacity(term.len());
    for byte in term.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            escaped.push(char::from(byte));
        } else {
            write!(escaped, "%{byte:02X}").expect("String writes are infallible");
        }
    }
    template.replace(PLACEHOLDER, &escaped)
}

pub fn open(owner: HWND, editor: &Editor) -> io::Result<()> {
    const SCI_GETSELECTIONS: u32 = 2570;
    if unsafe { SendMessageW(editor.hwnd(), SCI_GETSELECTIONS, 0, 0) } != 1 {
        return Ok(());
    }
    let settings = load(crate::identity::profile_dir().as_deref())?;
    let url = search_url(settings.template(), &editor.current_word(2048));
    crate::url_links::open_url(owner, &url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_text_is_escaped_as_a_single_url_component() {
        assert_eq!(
            search_url(GOOGLE, "한 글&x#"),
            "https://www.google.com/search?q=%ED%95%9C%20%EA%B8%80%26x%23"
        );
        assert!(!web_template("file:///test"));
        assert!(!web_template("https:// /invalid"));
        assert!(web_template("https://example.invalid/?q=$(CURRENT_WORD)"));
    }
}
