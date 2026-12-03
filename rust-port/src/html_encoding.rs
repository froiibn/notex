use std::path::Path;

use super::{Encoding, xml_encoding};

const SAMPLE_BYTES: usize = 1024;
// The original built-in HTML language extensions in langs.model.xml.
const HTML_EXTENSIONS: &[&str] = &["html", "htm", "shtml", "shtm", "xhtml", "xht", "hta"];

pub(super) fn declared(path: &Path, bytes: &[u8]) -> Option<Encoding> {
    let extension = path.extension()?;
    if !HTML_EXTENSIONS
        .iter()
        .any(|html| extension.eq_ignore_ascii_case(html))
    {
        return None;
    }
    let mut sample = &bytes[..bytes.len().min(SAMPLE_BYTES)];
    loop {
        let token = sample.trim_ascii_start().strip_prefix(b"<")?;
        if let Some(comment) = token.strip_prefix(b"!--") {
            let end = comment.windows(3).position(|window| window == b"-->")?;
            sample = &comment[end + 3..];
            continue;
        }
        let (tag, rest) = take_tag(token)?;
        let (name, attributes) = split_name(tag);
        sample = rest;
        if name.eq_ignore_ascii_case(b"meta") {
            if let Some(encoding) = legacy_charset(attributes).and_then(xml_encoding::from_label) {
                return Some(encoding);
            }
        } else if [b"title".as_slice(), b"style", b"script"]
            .iter()
            .any(|raw| name.eq_ignore_ascii_case(raw))
        {
            sample = after_raw_text(sample, name)?;
        } else if !name.starts_with(b"?")
            && ![b"!doctype".as_slice(), b"html", b"head", b"base", b"link"]
                .iter()
                .any(|head| name.eq_ignore_ascii_case(head))
        {
            // Body content or an unsupported head construct ends this conservative prescan.
            return None;
        }
    }
}

fn take_tag(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut quote = None;
    for (index, &byte) in bytes.iter().enumerate() {
        match (quote, byte) {
            (Some(delimiter), byte) if byte == delimiter => quote = None,
            (None, b'\'' | b'"') => quote = Some(byte),
            (None, b'>') => return Some((&bytes[..index], &bytes[index + 1..])),
            (None, b'<') => return None,
            _ => {}
        }
    }
    None
}

fn split_name(tag: &[u8]) -> (&[u8], &[u8]) {
    tag.split_at(
        tag.iter()
            .position(|byte| byte.is_ascii_whitespace() || *byte == b'/')
            .unwrap_or(tag.len()),
    )
}

fn after_raw_text<'a>(mut sample: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    loop {
        let start = sample.iter().position(|byte| *byte == b'<')?;
        sample = &sample[start + 1..];
        if name.eq_ignore_ascii_case(b"script") && sample.starts_with(b"!--") {
            // Escaped script data requires the full HTML tokenizer.
            return None;
        }
        if let Some(end) = sample.strip_prefix(b"/")
            && end
                .get(..name.len())
                .is_some_and(|tag| tag.eq_ignore_ascii_case(name))
            && end
                .get(name.len())
                .is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b'>')
        {
            let (tag, remaining) = take_tag(end)?;
            return tag[name.len()..]
                .trim_ascii()
                .is_empty()
                .then_some(remaining);
        }
    }
}

fn legacy_charset(mut attributes: &[u8]) -> Option<&[u8]> {
    let mut pragma = None;
    let mut content = None;
    loop {
        let rest = attributes.trim_ascii_start();
        if rest.is_empty() || rest == b"/" {
            break;
        }
        if rest.len() == attributes.len() {
            return None;
        }
        let name_end = rest
            .iter()
            .position(|byte| byte.is_ascii_whitespace() || matches!(byte, b'=' | b'/'))
            .unwrap_or(rest.len());
        let (name, remaining) = rest.split_at(name_end);
        if name.is_empty()
            || !name
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b':'))
        {
            return None;
        }
        let value = if let Some(value) = remaining.trim_ascii_start().strip_prefix(b"=") {
            let (value, tail) = attribute_value(value.trim_ascii_start())?;
            attributes = tail;
            Some(value)
        } else {
            attributes = remaining;
            None
        };
        if name.eq_ignore_ascii_case(b"http-equiv") {
            if pragma.replace(value?).is_some() {
                return None;
            }
        } else if name.eq_ignore_ascii_case(b"content") {
            if content.replace(value?).is_some() {
                return None;
            }
        } else if [b"charset".as_slice(), b"name", b"itemprop", b"media"]
            .iter()
            .any(|conflicting| name.eq_ignore_ascii_case(conflicting))
        {
            return None;
        }
    }
    if !pragma?.trim_ascii().eq_ignore_ascii_case(b"content-type") {
        return None;
    }
    let mut parts = content?.splitn(2, |byte| *byte == b';');
    if !parts
        .next()?
        .trim_ascii()
        .eq_ignore_ascii_case(b"text/html")
    {
        return None;
    }
    let mut parameter = parts.next()?.splitn(2, |byte| *byte == b'=');
    if !parameter
        .next()?
        .trim_ascii()
        .eq_ignore_ascii_case(b"charset")
    {
        return None;
    }
    let value = parameter.next()?.trim_ascii();
    if matches!(value.first(), Some(b'\'' | b'"')) {
        let (label, remaining) = attribute_value(value)?;
        remaining
            .trim_ascii()
            .is_empty()
            .then_some(label.trim_ascii())
    } else {
        Some(value)
    }
}

fn attribute_value(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&first, rest) = bytes.split_first()?;
    if matches!(first, b'\'' | b'"') {
        let end = rest.iter().position(|byte| *byte == first)?;
        let value = &rest[..end];
        return (!value.contains(&0)).then_some((value, &rest[end + 1..]));
    }
    let end = bytes
        .iter()
        .position(u8::is_ascii_whitespace)
        .unwrap_or(bytes.len());
    let (value, tail) = bytes.split_at(end);
    (!value
        .iter()
        .any(|byte| matches!(byte, 0 | b'\'' | b'"' | b'<' | b'>' | b'=' | b'`')))
    .then_some((value, tail))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEGACY_META: &[u8] =
        b"<meta http-equiv='Content-Type' content='text/html; charset=windows-1251'>";

    #[test]
    fn recognizes_legacy_meta_in_a_plausible_html_head() {
        let path = Path::new("page.HTML");
        assert_eq!(declared(path, LEGACY_META), Some(Encoding::CodePage(1251)));
        let prefix = br#"<!DOCTYPE html><html><head>
            <!-- <meta http-equiv='content-type' content='text/html; charset=windows-1251'> -->
            <title><meta http-equiv='content-type' content='text/html; charset=windows-1251'></title>
            <script>const sample = "<meta http-equiv='content-type' content='text/html; charset=windows-1251'>";</script>
            <style>p::before { content: "<meta http-equiv='content-type' content='text/html; charset=windows-1251'>"; }</style>
            <link title="<meta http-equiv='content-type' content='text/html; charset=windows-1251'>">
            <meta charset="windows-1251">
            <META CONTENT=" Text/HTML ; Charset = 'SHIFT_JIS' " HTTP-EQUIV=content-type />"#;
        assert_eq!(declared(path, prefix), Some(Encoding::CodePage(932)));
        assert_eq!(
            declared(Path::new("page.hta"), LEGACY_META),
            Some(Encoding::CodePage(1251))
        );
        assert_eq!(declared(Path::new("page.txt"), LEGACY_META), None);
    }

    #[test]
    fn ignores_unrelated_invalid_and_out_of_range_meta_tags() {
        let path = Path::new("page.htm");
        for invalid in [
            &b"<meta charset='windows-1251'>"[..],
            b"<meta name='description' content='text/html; charset=windows-1251'>",
            b"<meta name='description' http-equiv='content-type' content='text/html; charset=windows-1251'>",
            b"<meta http-equiv='refresh' content='text/html; charset=windows-1251'>",
            b"<meta http-equiv='content-type' content='text/plain; charset=windows-1251'>",
            b"<meta http-equiv='content-type' content='text/html; charset=windows-1251' content='text/html; charset=UTF-8'>",
            b"<meta http-equiv='content-type'content='text/html; charset=windows-1251'>",
            b"<meta http-equiv='content-type' content='text/html; charset=GB18030'>",
            b"<meta http-equiv='content-type' content='text/html; charset=windows-1251'",
        ] {
            assert_eq!(declared(path, invalid), None, "{invalid:?}");
        }
        for prefix in [
            b"<body>".as_slice(),
            b"</head>",
            b"<div>",
            b"<!--",
            b"<script>",
            b"<template>",
            b"<noscript>",
            b"plain text",
        ] {
            assert_eq!(
                declared(path, &[prefix, LEGACY_META].concat()),
                None,
                "{prefix:?}"
            );
        }
        let at_limit = [
            vec![b' '; SAMPLE_BYTES - LEGACY_META.len()].as_slice(),
            LEGACY_META,
        ]
        .concat();
        assert_eq!(declared(path, &at_limit), Some(Encoding::CodePage(1251)));
        assert_eq!(declared(path, &[b" ".as_slice(), &at_limit].concat()), None);
    }
}
