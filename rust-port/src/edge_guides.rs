use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;

const SETTINGS_FILE: &str = "edge-settings.json";
const MAX_SETTINGS_BYTES: u64 = 16 * 1024;
const MAX_VISIBLE_COLUMN: u16 = 8192;
pub const INPUT_UNITS: usize = 259;
pub const SET_COLUMNS: u16 = 9164;
pub const TOGGLE_BACKGROUND: u16 = 9165;

#[derive(Clone, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    columns: Vec<u16>,
    pub background: bool,
}

impl Settings {
    pub fn load() -> io::Result<Self> {
        crate::identity::profile_dir().map_or_else(|| Ok(Self::default()), |path| Self::read(&path))
    }

    pub(crate) fn preference_values(profile:&Path)->io::Result<serde_json::Value>{Ok(serde_json::to_value(Self::read(profile)?)?)}

    fn read(profile: &Path) -> io::Result<Self> {
        match File::open(profile.join(SETTINGS_FILE)) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(MAX_SETTINGS_BYTES + 1).read_to_end(&mut bytes)?;
                if bytes.len() as u64 > MAX_SETTINGS_BYTES {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Edge settings are too large",
                    ));
                }
                Ok(serde_json::from_slice(&bytes)?)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                crate::shortcuts_xml::read_profile(profile, "config.xml", |root| {
                    if let Some(configs) = root.children("GUIConfigs").next() {
                        for entry in configs.children("GUIConfig") {
                            if entry.attribute("name")?.as_deref() == Some("ScintillaPrimaryView") {
                                let columns = entry.attribute("edgeMultiColumnPos")?;
                                let background =
                                    entry.attribute("isEdgeBgMode")?.as_deref() == Some("yes");
                                return Ok(Self {
                                    columns: columns
                                        .as_deref()
                                        .and_then(parse_columns)
                                        .unwrap_or_default(),
                                    background,
                                });
                            }
                        }
                    }
                    Ok(Self::default())
                })
            }
            Err(error) => Err(error),
        }
    }

    pub fn save(&self, previous: &Self) -> io::Result<()> {
        if let Some(profile) = crate::identity::profile_dir() {
            fs::create_dir_all(&profile)?;
            let _lock = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .share_mode(0)
                .open(profile.join("edge-settings.lock"))?;
            if Self::read(&profile)? != *previous {
                return Err(io::Error::other(
                    "Edge settings changed in another window. Restart this window to edit them.",
                ));
            }
            let data = serde_json::to_string(self)?;
            if data.len() as u64 > MAX_SETTINGS_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Edge settings are too large",
                ));
            }
            crate::document::save(
                &profile.join(SETTINGS_FILE),
                &data,
                crate::document::Encoding::Utf8,
            )?;
        }
        Ok(())
    }

    pub fn edit_columns(&mut self, value: &str) -> io::Result<()> {
        self.columns = parse_columns(value).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter columns as numbers separated by spaces",
            )
        })?;
        if !self.can_fill() {
            self.background = false;
        }
        Ok(())
    }

    pub fn initial(&self) -> String {
        self.columns
            .iter()
            .map(u16::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn can_fill(&self) -> bool {
        self.columns.len() == 1 && self.columns[0] <= MAX_VISIBLE_COLUMN
    }

    pub fn last_column(&self) -> Option<usize> {
        self.columns.last().copied().map(usize::from)
    }

    pub fn apply(&self, editor: HWND, color: u32) {
        const SCI_SETEDGECOLUMN: u32 = 2361;
        const SCI_SETEDGEMODE: u32 = 2363;
        const SCI_SETEDGECOLOUR: u32 = 2365;
        const SCI_MULTIEDGEADDLINE: u32 = 2694;
        const SCI_MULTIEDGECLEARALL: u32 = 2695;
        const EDGE_NONE: usize = 0;
        const EDGE_BACKGROUND: usize = 2;
        const EDGE_MULTILINE: usize = 3;
        let send =
            |message, wparam, lparam| unsafe { SendMessageW(editor, message, wparam, lparam) };

        send(SCI_SETEDGECOLOUR, color as usize, 0);
        send(SCI_MULTIEDGECLEARALL, 0, 0);
        let mut count = 0;
        for &column in self
            .columns
            .iter()
            .filter(|&&column| column <= MAX_VISIBLE_COLUMN)
        {
            send(SCI_MULTIEDGEADDLINE, usize::from(column), color as isize);
            count += 1;
        }
        let mode = match count {
            0 => EDGE_NONE,
            1 if self.background && self.can_fill() => {
                send(SCI_SETEDGECOLUMN, usize::from(self.columns[0]), 0);
                EDGE_BACKGROUND
            }
            _ => EDGE_MULTILINE,
        };
        send(SCI_SETEDGEMODE, mode, 0);
    }
}

fn parse_columns(value: &str) -> Option<Vec<u16>> {
    value
        .bytes()
        .all(|byte| byte == b' ' || byte.is_ascii_digit())
        .then(|| {
            value
                .split(' ')
                .filter(|token| token.len() < 5)
                .filter_map(|token| token.parse().ok())
                .collect()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_original_column_order_and_limits() {
        assert_eq!(
            parse_columns("  080 0 8192 9999 10000 50 80 "),
            Some(vec![80, 0, 8192, 9999, 50, 80])
        );
        assert_eq!(parse_columns(""), Some(Vec::new()));
        assert_eq!(parse_columns("80\t120"), None);
        let mut settings = Settings {
            columns: vec![80],
            background: true,
        };
        assert!(settings.can_fill());
        settings.edit_columns("120 40").unwrap();
        assert_eq!(settings.last_column(), Some(40));
        assert!(!settings.background);
    }
}
