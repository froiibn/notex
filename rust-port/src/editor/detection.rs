use std::path::Path;

// FileManager::loadFileData inspects only the first raw input block, before
// decoding it. In particular, UTF-16 directives must not turn into UTF-8 hints.
const INITIAL_BLOCK_BYTES: usize = 128 * 1024 + 4;
const MAX_DIRECTIVE_BYTES: usize = 40;

const SPECIAL_NAMES: &[(&str, &str)] = &[
    ("Makefile", "makefile"),
    ("GNUmakefile", "makefile"),
    ("CMakeLists.txt", "cmake"),
    ("SConstruct", "python"),
    ("SConscript", "python"),
    ("wscript", "python"),
    ("Rakefile", "ruby"),
    ("Vagrantfile", "ruby"),
    ("crontab", "bash"),
    ("PKGBUILD", "bash"),
    ("APKBUILD", "bash"),
];

pub(super) fn extension(path: &Path) -> Option<&str> {
    // PathFindExtensionW uses the last dot after the final space and includes
    // leading-dot names. Path::file_name already strips the directory.
    let name = path.file_name()?.to_str()?;
    let (_, extension) = name.rsplit_once('.')?;
    (!extension.is_empty() && !extension.contains(' ')).then_some(extension)
}

pub(super) fn special_name(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_str()?;
    SPECIAL_NAMES
        .iter()
        .find_map(|&(filename, language)| name.eq_ignore_ascii_case(filename).then_some(language))
}

pub(super) fn matches_extension(list: &str, extension: &str) -> bool {
    list.split_whitespace().any(|candidate| {
        candidate.eq_ignore_ascii_case(extension)
            || ((!candidate.is_ascii() || !extension.is_ascii())
                && candidate.to_lowercase() == extension.to_lowercase())
    })
}

pub(super) fn content_hint(text: &str, encoding: crate::document::Encoding) -> Option<&'static str> {
    let mut end = text.len().min(INITIAL_BLOCK_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let text = &text[..end];
    if encoding == crate::document::Encoding::Utf8 {
        return raw_content_hint(text.as_bytes());
    }
    let bytes = crate::document::encoded_bytes(text, encoding).ok()?;
    raw_content_hint(&bytes)
}

fn raw_content_hint(bytes: &[u8]) -> Option<&'static str> {
    let bytes = &bytes[..bytes.len().min(INITIAL_BLOCK_BYTES)];
    if bytes.len() <= 3 {
        return None;
    }
    let text = if bytes.starts_with(&[0xef, 0xbb, 0xbf])
        || bytes.starts_with(&[0xfe, 0xff, 0x00])
        || bytes.starts_with(&[0xff, 0xfe, 0x00])
    {
        &bytes[3..]
    } else {
        bytes
    };
    let start = text
        .iter()
        .position(|byte| !matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))?;
    let remaining = &text[start..];
    let window = &remaining[..remaining.len().min(MAX_DIRECTIVE_BYTES)];
    let line = window.split(|byte| matches!(byte, b'\r' | b'\n')).next()?;
    if line.starts_with(b"#!") {
        return [
            (b"sh".as_slice(), "bash"),
            (b"python", "python"),
            (b"perl", "perl"),
            (b"php", "php"),
            (b"ruby", "ruby"),
            (b"node", "javascript.js"),
        ]
        .into_iter()
        .find_map(|(name, language)| {
            line.windows(name.len())
                .any(|window| window == name)
                .then_some(language)
        });
    }
    [
        (b"<?xml".as_slice(), "xml"),
        (b"<?php", "php"),
        (b"<html", "html"),
        (b"<!DOCTYPE html", "html"),
        (b"<?", "php"),
    ]
    .into_iter()
    .find_map(|(prefix, language)| line.starts_with(prefix).then_some(language))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Encoding;

    #[test]
    fn original_raw_directives_and_encoding_boundaries() {
        for (text, expected) in [
            ("#!/usr/bin/env python\n", Some("python")),
            ("\t <?xml version='1.0'?>", Some("xml")),
            ("<?php echo 1;", Some("php")),
            ("<!DOCTYPE html>\n", Some("html")),
            ("#!/bin/sh python\n", Some("bash")),
            ("#!/bin/unknown\n<?php", None),
            ("#!/bin/\npython", None),
            ("<HTML>text</HTML>", None),
        ] {
            for encoding in [Encoding::Utf8, Encoding::Utf8Bom, Encoding::Windows1252, Encoding::Windows949] {
                assert_eq!(content_hint(text, encoding), expected, "{text:?}, {encoding:?}");
            }
            for encoding in [Encoding::Utf16Le, Encoding::Utf16Be, Encoding::Utf16LeNoBom, Encoding::Utf16BeNoBom] {
                assert_eq!(content_hint(text, encoding), None, "{text:?}, {encoding:?}");
            }
        }
        // Reproduce the original three-byte UTF-16 BOM test, even when raw
        // code units happen to resemble a directive after those three bytes.
        assert_eq!(raw_content_hint(b"\xfe\xff\0<?xml"), Some("xml"));
        assert_eq!(raw_content_hint(b"\xff\xfe\0<?php"), Some("php"));
    }

    #[test]
    fn original_first_block_and_forty_byte_window() {
        let mut text = " ".repeat(INITIAL_BLOCK_BYTES - 5);
        text.push_str("<?xml trailing");
        assert_eq!(content_hint(&text, Encoding::Utf8), Some("xml"));
        assert_eq!(content_hint(&text, Encoding::Utf8Bom), Some("php"));
        text.insert(0, ' ');
        assert_eq!(content_hint(&text, Encoding::Utf8), Some("php"));
        let text = format!("{}<?php", " ".repeat(INITIAL_BLOCK_BYTES));
        assert_eq!(content_hint(&text, Encoding::Utf8), None);
        assert_eq!(content_hint(&format!("#!{}python", "x".repeat(38)), Encoding::Utf8), None);
        assert_eq!(content_hint("<?x", Encoding::Utf8), None);
        assert_eq!(content_hint("<?x", Encoding::Utf8Bom), Some("php"));
    }
}
