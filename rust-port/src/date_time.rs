use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::ptr::null;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{HWND, SYSTEMTIME};
use windows_sys::Win32::Globalization::{
    DATE_LONGDATE, DATE_SHORTDATE, GetDateFormatEx, GetTimeFormatEx, TIME_NOSECONDS,
};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::core::w;

use crate::document::{self, Encoding};
use crate::prompt::{Input, InputValue, MAX_NAME_UNITS, prompt};

pub const SHORT: u16 = 42084;
pub const LONG: u16 = 42085;
pub const CUSTOM: u16 = 42086;
pub const SETTINGS: u16 = 9116;
const PERIOD: u16 = 1;

pub(crate) fn preference_values(directory: &Path) -> io::Result<serde_json::Value> {
    serde_json::to_value(load(Some(&directory.join("date-time.json")))?).map_err(io::Error::other)
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
struct Settings {
    format: String,
    date_first: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            format: "yyyy-MM-dd HH:mm:ss".to_owned(),
            date_first: false,
        }
    }
}

fn profile() -> Option<PathBuf> {
    crate::identity::profile_dir().map(|directory| directory.join("date-time.json"))
}

fn load(path: Option<&Path>) -> io::Result<Settings> {
    let Some(path) = path else {
        return Ok(Settings::default());
    };
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return crate::shortcuts_xml::read_profile(
                path.parent().expect("date/time settings directory"),
                "config.xml",
                |root| {
                    let mut settings = Settings::default();
                    if let Some(config) = root.children("GUIConfigs").next() {
                        for entry in config.children("GUIConfig") {
                            if entry.attribute("name")?.as_deref() == Some("insertDateTime") {
                                let format =
                                    entry.attribute("customizedFormat")?.unwrap_or_default();
                                if valid(&format) {
                                    settings.format = format;
                                }
                                settings.date_first =
                                    entry.attribute("reverseDefaultOrder")?.as_deref()
                                        == Some("yes");
                            }
                        }
                    }
                    Ok(settings)
                },
            );
        }
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(4097).read_to_end(&mut bytes)?;
    if bytes.len() > 4096 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Date and time settings are too large",
        ));
    }
    let settings: Settings = serde_json::from_slice(&bytes)?;
    if !valid(&settings.format) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid date and time format",
        ));
    }
    Ok(settings)
}

pub(crate) fn valid(format: &str) -> bool {
    !format.contains(['\0', '\u{1}', '\r', '\n']) && format.encode_utf16().count() <= MAX_NAME_UNITS
}

pub fn configure(owner: HWND) -> io::Result<()> {
    let Some(path) = profile() else {
        return Err(io::Error::other("No profile is available"));
    };
    let previous = load(Some(&path))?;
    let Some(InputValue::Text(format)) = prompt(
        owner,
        "Date and Time Format",
        "Custom Windows date and time format:",
        Input::Text {
            initial: &previous.format,
            numeric: false,
        },
    )?
    else {
        return Ok(());
    };
    if !valid(&format) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid date and time format",
        ));
    }
    let Some(InputValue::Selection(order)) = prompt(
        owner,
        "Date and Time Format",
        "Order for short and long formats:",
        Input::Select {
            names: &["Time then date".to_owned(), "Date then time".to_owned()],
            selected: usize::from(previous.date_first),
        },
    )?
    else {
        return Ok(());
    };
    let updated = Settings {
        format,
        date_first: order != 0,
    };
    if updated == previous {
        return Ok(());
    }
    let directory = path.parent().expect("date/time settings directory");
    fs::create_dir_all(directory)?;
    let _lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(directory.join("date-time.lock"))?;
    if load(Some(&path))? != previous {
        return Err(io::Error::other(
            "Date and time settings changed in another window",
        ));
    }
    let data = serde_json::to_string(&updated)?;
    document::save(&path, &data, Encoding::Utf8)
}

pub fn insert(id: u16) -> io::Result<String> {
    let settings = load(profile().as_deref())?;
    let mut time = SYSTEMTIME::default();
    unsafe { GetLocalTime(&mut time) };
    format_at(id, &settings, &time, null())
}

fn format_at(
    id: u16,
    settings: &Settings,
    time: &SYSTEMTIME,
    locale: *const u16,
) -> io::Result<String> {
    if id == CUSTOM {
        return custom(&settings.format, time, locale);
    }
    let date_flags = if id == SHORT {
        DATE_SHORTDATE
    } else {
        DATE_LONGDATE
    };
    let date = output(|buffer, length| unsafe {
        GetDateFormatEx(locale, date_flags, time, null(), buffer, length, null())
    })?;
    let time = output(|buffer, length| unsafe {
        GetTimeFormatEx(locale, TIME_NOSECONDS, time, null(), buffer, length)
    })?;
    let (first, last) = if settings.date_first {
        (&date, &time)
    } else {
        (&time, &date)
    };
    Ok(format!(
        "{} {}",
        String::from_utf16_lossy(first),
        String::from_utf16_lossy(last)
    ))
}

fn custom(format: &str, time: &SYSTEMTIME, locale: *const u16) -> io::Result<String> {
    let format: Vec<u16> = format
        .encode_utf16()
        .map(|ch| if ch == u16::from(b't') { PERIOD } else { ch })
        .chain([0])
        .collect();
    let mut formatted_time = output(|buffer, length| unsafe {
        GetTimeFormatEx(locale, 0, time, format.as_ptr(), buffer, length)
    })?;
    formatted_time.push(0);
    let formatted_date = output(|buffer, length| unsafe {
        GetDateFormatEx(
            locale,
            0,
            time,
            formatted_time.as_ptr(),
            buffer,
            length,
            null(),
        )
    })?;
    if !format.contains(&PERIOD) {
        return Ok(String::from_utf16_lossy(&formatted_date));
    }
    let period = output(|buffer, length| unsafe {
        GetTimeFormatEx(locale, 0, time, w!("tt"), buffer, length)
    })?;
    let mut result = Vec::new();
    let mut rest = formatted_date.as_slice();
    while let Some((&ch, tail)) = rest.split_first() {
        rest = tail;
        if ch != PERIOD {
            result.push(ch);
        } else if let Some(tail) = rest.strip_prefix(&[PERIOD]) {
            result.extend_from_slice(&period);
            rest = tail;
        } else if let Some(&first) = period.first() {
            result.push(first);
        }
    }
    Ok(String::from_utf16_lossy(&result))
}

fn output(call: impl FnOnce(*mut u16, i32) -> i32) -> io::Result<Vec<u16>> {
    let mut buffer = [0u16; 260];
    let result = call(buffer.as_mut_ptr(), buffer.len() as i32);
    if result <= 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(buffer[..result as usize - 1].to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_date_time_patterns_keep_localized_period_out_of_date_tokens() -> io::Result<()> {
        let time = SYSTEMTIME {
            wYear: 2026,
            wMonth: 11,
            wDay: 10,
            wHour: 16,
            wMinute: 7,
            wSecond: 9,
            ..Default::default()
        };
        let mut settings = Settings::default();
        assert_eq!(
            format_at(CUSTOM, &settings, &time, w!("en-US"))?,
            "2026-11-10 16:07:09"
        );
        settings.format = "yyyy-MM-dd h:mm t/tt".to_owned();
        assert_eq!(
            format_at(CUSTOM, &settings, &time, w!("en-US"))?,
            "2026-11-10 4:07 P/PM"
        );
        let short = format_at(SHORT, &settings, &time, w!("en-US"))?;
        assert!(short.starts_with("4:07 PM "));
        settings.date_first = true;
        assert!(format_at(LONG, &settings, &time, w!("en-US"))?.ends_with(" 4:07 PM"));
        Ok(())
    }
}
