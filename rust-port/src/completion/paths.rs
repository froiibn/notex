use std::{ffi::CString, fs, io, path::Path};

pub(super) const MAX_PREFIX: usize = 260;
const MAX_ENTRIES: usize = 2_000;

pub(super) fn candidates(context: &str) -> io::Result<Option<(usize, CString)>> {
    let Some(raw) = raw_path(context) else {
        return Ok(None);
    };
    if raw.len() <= 2
        || !raw.as_bytes()[2..].starts_with(b"\\")
        || raw.chars().any(char::is_control)
    {
        return Ok(None);
    }
    if Path::new(raw.trim_end_matches('\\')).is_file() {
        return Ok(None);
    }
    let directory = if Path::new(raw).is_dir() {
        raw
    } else if let Some((parent, _)) = raw.rsplit_once('\\') {
        parent
    } else {
        return Ok(None);
    };
    let directory = format!("{}\\", directory.trim_end_matches('\\'));
    let entries = match fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::PermissionDenied
                    | io::ErrorKind::NotFound
                    | io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    let mut choices = Vec::new();
    for entry in entries.take(MAX_ENTRIES).filter_map(Result::ok) {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.chars().any(char::is_control) {
            continue;
        }
        let mut candidate = directory.clone();
        candidate.push_str(name);
        if entry.file_type().is_ok_and(|entry| entry.is_dir()) {
            candidate.push('\\');
        }
        choices.push(candidate);
    }
    if choices.is_empty() {
        return Ok(None);
    }
    let list = CString::new(choices.join("\n")).expect("validated Windows filenames");
    Ok(Some((raw.len(), list)))
}

fn raw_path(context: &str) -> Option<&str> {
    let colon = context.rfind(':')?;
    let start = colon.checked_sub(1)?;
    if !context.as_bytes()[start].is_ascii_alphabetic() {
        return None;
    }
    if context
        .get(..start)?
        .chars()
        .next_back()
        .is_some_and(|ch| !ch.is_whitespace() && !matches!(ch, '\'' | '"' | '('))
    {
        return None;
    }
    context.get(start..)
}
