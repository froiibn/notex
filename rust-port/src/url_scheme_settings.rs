use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use windows_sys::Win32::Foundation::HWND;

use crate::document::{self, SaveTarget};
use crate::prompt::{Input, InputValue, prompt_with_limit};
use crate::url_links::{DEFAULT_SCHEMES, validate_schemes};

pub(crate) const COMMAND: u16 = 9117;
const FILENAME: &str = "url-schemes.txt";
const MAX_BYTES: usize = 2048;

pub(crate) fn load(profile: Option<&Path>) -> io::Result<String> {
    let Some(profile) = profile else {
        return Ok(DEFAULT_SCHEMES.to_owned());
    };
    let schemes = match File::open(profile.join(FILENAME)) {
        Ok(file) => {
            let mut schemes = String::new();
            file.take((MAX_BYTES + 1) as u64)
                .read_to_string(&mut schemes)?;
            schemes
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            crate::shortcuts_xml::read_profile(profile, "config.xml", |root| {
                for entry in root
                    .children("GUIConfigs")
                    .flat_map(|group| group.children("GUIConfig"))
                {
                    if entry.attribute("name")?.as_deref() == Some("uriCustomizedSchemes") {
                        return Ok(Some(entry.text.clone()));
                    }
                }
                Ok(None)
            })?
            .unwrap_or_else(|| DEFAULT_SCHEMES.to_owned())
        }
        Err(error) => return Err(error),
    };
    validate_schemes(&schemes)?;
    Ok(schemes)
}

pub(crate) fn edit(owner: HWND, previous: &str) -> io::Result<Option<String>> {
    let profile = crate::identity::profile_dir()
        .ok_or_else(|| io::Error::other("No profile is available"))?;
    fs::create_dir_all(&profile)?;
    let path = profile.join(FILENAME);
    let approval = SaveTarget::capture(&path)?;
    let Some(InputValue::Text(schemes)) = prompt_with_limit(
        owner,
        "Additional Link Schemes",
        "Enter schemes separated by spaces, such as ssh:// and news:",
        Input::Text {
            initial: previous,
            numeric: false,
        },
        MAX_BYTES,
    )?
    else {
        return Ok(None);
    };
    validate_schemes(&schemes)?;
    document::save_bytes(&path, schemes.as_bytes(), Some(&approval))?;
    Ok(Some(schemes))
}
