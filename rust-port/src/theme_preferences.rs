use std::{fs, io, io::Read, os::windows::ffi::OsStrExt, path::Path};

use crate::{document, editor::Theme, session::ThemeSource, shortcuts_xml};

const FILE: &str = "theme-selection.json";
const MAX_BYTES: u64 = 256 * 1024;

pub(crate) fn has_selection() -> bool {
    crate::identity::profile_dir().is_some_and(|profile| profile.join(FILE).is_file())
}

pub(crate) fn load(profile: &Path, dark: bool) -> io::Result<Option<ThemeSource>> {
    match fs::File::open(profile.join(FILE)) {
        Ok(file) => {
            let mut bytes = Vec::new();
            file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
            if bytes.len() as u64 > MAX_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Theme preference is too large",
                ));
            }
            return Ok(Some(serde_json::from_slice(&bytes)?));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    let profile_theme = |path: &Path| {
        crate::session_xml::existing_local_file(path)
            .map(|path| ThemeSource::File(path.as_os_str().encode_wide().collect()))
    };
    if let Some(source) = profile_theme(&profile.join("styles.xml")) {
        return Ok(Some(source));
    }
    let legacy_name: Option<String> = shortcuts_xml::read_profile(profile, "config.xml", |root| {
        for entry in root
            .children("GUIConfigs")
            .flat_map(|group| group.children("GUIConfig"))
        {
            if entry.attribute("name")?.as_deref() == Some("DarkMode") {
                return entry.attribute(if dark {
                    "darkThemeName"
                } else {
                    "lightThemeName"
                });
            }
        }
        Ok(None)
    })?;
    if let Some(name) = legacy_name.as_deref()
        && name.ends_with(".xml")
        && !name.contains(['/', '\\', ':', '\0'])
        && !name.eq_ignore_ascii_case("stylers.xml")
    {
        if let Some(source) = profile_theme(&profile.join("themes").join(name)) {
            return Ok(Some(source));
        }
        let stem = name.trim_end_matches(".xml");
        if let Some((label, _)) =
            Theme::bundled().find(|(label, _)| label.eq_ignore_ascii_case(stem))
        {
            return Ok(Some(ThemeSource::Bundled(label.to_owned())));
        }
    }
    Ok(profile_theme(&profile.join("stylers.xml")))
}

pub(crate) fn save(source: &ThemeSource) -> io::Result<()> {
    let Some(profile) = crate::identity::profile_dir() else {
        return Ok(());
    };
    fs::create_dir_all(&profile)?;
    let path = profile.join(FILE);
    let approval = document::SaveTarget::capture(&path)?;
    let bytes = serde_json::to_vec(source)?;
    document::save_bytes(&path, &bytes, Some(&approval))
}
