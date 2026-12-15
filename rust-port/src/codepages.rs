use std::io::{self, Read, Write};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::ERROR_NO_UNICODE_TRANSLATION;
use windows_sys::Win32::Globalization::{
    CPINFO, GetCPInfo, IsValidCodePage, MB_ERR_INVALID_CHARS, MultiByteToWideChar,
    WC_NO_BEST_FIT_CHARS, WideCharToMultiByte,
};

const BLOCK_BYTES: usize = 128 * 1024;

pub struct CodePage {
    pub id: u16,
    pub label: &'static str,
    pub group: &'static str,
    pub original_offset: u16,
}

const fn page(id: u16, label: &'static str, group: &'static str, original_offset: u16) -> CodePage {
    CodePage {
        id,
        label,
        group,
        original_offset,
    }
}

// Groups and command offsets follow the original Character sets menu and EncodingMapper.
pub const CODE_PAGES: &[CodePage] = &[
    page(28596, "ISO 8859-6", "Arabic", 14),
    page(720, "OEM 720", "Arabic", 25),
    page(1256, "Windows-1256", "Arabic", 6),
    page(28594, "ISO 8859-4", "Baltic", 12),
    page(28603, "ISO 8859-13", "Baltic", 20),
    page(775, "OEM 775", "Baltic", 27),
    page(1257, "Windows-1257", "Baltic", 7),
    page(28604, "ISO 8859-14", "Celtic", 21),
    page(28595, "ISO 8859-5", "Cyrillic", 13),
    page(20866, "KOI8-R", "Cyrillic", 48),
    page(21866, "KOI8-U", "Cyrillic", 47),
    page(10007, "Macintosh", "Cyrillic", 46),
    page(855, "OEM 855", "Cyrillic", 30),
    page(866, "OEM 866", "Cyrillic", 38),
    page(1251, "Windows-1251", "Cyrillic", 1),
    page(852, "OEM 852", "Central European", 29),
    page(1250, "Windows-1250", "Central European", 0),
    page(950, "Big5 (Traditional)", "Chinese", 40),
    page(936, "GB2312 (Simplified)", "Chinese", 41),
    page(28592, "ISO 8859-2", "Eastern European", 10),
    page(28597, "ISO 8859-7", "Greek", 15),
    page(737, "OEM 737", "Greek", 26),
    page(869, "OEM 869", "Greek", 39),
    page(1253, "Windows-1253", "Greek", 3),
    page(28598, "ISO 8859-8", "Hebrew", 16),
    page(862, "OEM 862", "Hebrew", 35),
    page(1255, "Windows-1255", "Hebrew", 5),
    page(932, "Shift-JIS", "Japanese", 42),
    page(949, "Windows 949", "Korean", 43),
    page(51949, "EUC-KR", "Korean", 44),
    page(861, "OEM 861 (Icelandic)", "North European", 34),
    page(865, "OEM 865 (Nordic)", "North European", 37),
    page(874, "TIS-620 (CP874)", "Thai", 45),
    page(28593, "ISO 8859-3", "Turkish", 11),
    page(28599, "ISO 8859-9", "Turkish", 17),
    page(857, "OEM 857", "Turkish", 31),
    page(1254, "Windows-1254", "Turkish", 4),
    page(28591, "ISO 8859-1", "Western European", 9),
    page(28605, "ISO 8859-15", "Western European", 22),
    page(850, "OEM 850", "Western European", 28),
    page(858, "OEM 858", "Western European", 32),
    page(860, "OEM 860 (Portuguese)", "Western European", 33),
    page(863, "OEM 863 (French)", "Western European", 36),
    page(437, "OEM-US (CP437)", "Western European", 24),
    page(1252, "Windows-1252", "Western European", 2),
    page(1258, "Windows-1258", "Vietnamese", 8),
];

// The upper range of ISO/IEC 8859-14:1998 is distinct from Latin-1. Windows
// does not provide code page 28604. Values follow the Unicode mapping at
// https://www.unicode.org/Public/MAPPINGS/ISO8859/8859-14.TXT.
const ISO_8859_14_UPPER: [u16; 96] = [
    0x00a0, 0x1e02, 0x1e03, 0x00a3, 0x010a, 0x010b, 0x1e0a, 0x00a7, 0x1e80, 0x00a9, 0x1e82, 0x1e0b,
    0x1ef2, 0x00ad, 0x00ae, 0x0178, 0x1e1e, 0x1e1f, 0x0120, 0x0121, 0x1e40, 0x1e41, 0x00b6, 0x1e56,
    0x1e81, 0x1e57, 0x1e83, 0x1e60, 0x1ef3, 0x1e84, 0x1e85, 0x1e61, 0x00c0, 0x00c1, 0x00c2, 0x00c3,
    0x00c4, 0x00c5, 0x00c6, 0x00c7, 0x00c8, 0x00c9, 0x00ca, 0x00cb, 0x00cc, 0x00cd, 0x00ce, 0x00cf,
    0x0174, 0x00d1, 0x00d2, 0x00d3, 0x00d4, 0x00d5, 0x00d6, 0x1e6a, 0x00d8, 0x00d9, 0x00da, 0x00db,
    0x00dc, 0x00dd, 0x0176, 0x00df, 0x00e0, 0x00e1, 0x00e2, 0x00e3, 0x00e4, 0x00e5, 0x00e6, 0x00e7,
    0x00e8, 0x00e9, 0x00ea, 0x00eb, 0x00ec, 0x00ed, 0x00ee, 0x00ef, 0x0175, 0x00f1, 0x00f2, 0x00f3,
    0x00f4, 0x00f5, 0x00f6, 0x1e6b, 0x00f8, 0x00f9, 0x00fa, 0x00fb, 0x00fc, 0x00fd, 0x0177, 0x00ff,
];

pub(super) fn decode(bytes: &[u8], code_page: u16) -> io::Result<String> {
    match code_page {
        65001 => return super::decode_utf8(bytes),
        28604 => {
            return Ok(bytes.iter().copied().map(decode_iso_8859_14_byte).collect());
        }
        _ => require_native_page(code_page)?,
    }
    let (text, units) = decode_native_units(bytes, code_page)?;
    // Some DBCS tables have several byte sequences for the same Unicode
    // character. A String cannot retain that distinction, so fail before save
    // could silently rewrite a valid but noncanonical sequence. The UTF-16 of
    // the text is `units`, so they are encoded without converting it again.
    if !encode_units(&units, code_page).is_ok_and(|encoded| encoded == bytes) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("The file cannot be decoded as code page {code_page} without losing bytes"),
        ));
    }
    Ok(text)
}

pub(super) fn read(mut input: impl Read, code_page: u16) -> io::Result<String> {
    if code_page == 65001 {
        return super::read_utf8(input);
    }
    let Some(lead_bytes) = streaming_leads(code_page) else {
        let mut bytes = Vec::new();
        input.read_to_end(&mut bytes)?;
        return decode(&bytes, code_page);
    };
    let mut text = String::new();
    decode_blocks(input, code_page, &lead_bytes, |block| {
        text.push_str(block);
        Ok(())
    })??;
    Ok(text)
}

/// Whether `decode_blocks` can decode the code page: one or two bytes a character, with
/// the same result as decoding the whole input at once.
pub(super) fn decodes_in_blocks(code_page: u16) -> Option<Vec<(u8, u8)>> {
    (code_page != 65001).then(|| streaming_leads(code_page)).flatten()
}

/// Decodes `input` a block at a time and gives the text of each block to `sink`, which
/// together is what `decode` gives for the whole input. The outer error is one of reading
/// or of `sink`, the inner one that the input is not in the code page. After an invalid
/// block the input is still read to its end, so a read error takes precedence, as it does
/// for the whole-input decoder; `sink` then gets nothing more.
pub(super) fn decode_blocks(
    mut input: impl Read,
    code_page: u16,
    lead_bytes: &[(u8, u8)],
    mut sink: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<io::Result<()>> {
    let decode_block = |bytes: &[u8]| {
        if code_page == 1252 {
            Ok(super::decode_windows1252(bytes))
        } else {
            decode(bytes, code_page)
        }
    };
    let mut buffer = vec![0; BLOCK_BYTES];
    let mut carry = 0;
    let mut malformed = None;
    loop {
        let count = match input.read(&mut buffer[carry..]) {
            Ok(0) => break,
            Ok(count) => carry + count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if malformed.is_some() {
            continue;
        }
        let end = complete_prefix(&buffer[..count], lead_bytes);
        match decode_block(&buffer[..end]) {
            Ok(block) => sink(&block)?,
            Err(error) => malformed = Some(error),
        }
        carry = count - end;
        if carry != 0 {
            buffer[0] = buffer[end];
        }
    }
    if let Some(error) = malformed {
        return Ok(Err(error));
    }
    if carry != 0 {
        match decode_block(&buffer[..carry]) {
            Ok(block) => sink(&block)?,
            Err(error) => return Ok(Err(error)),
        }
    }
    Ok(Ok(()))
}

fn streaming_leads(code_page: u16) -> Option<Vec<(u8, u8)>> {
    if matches!(code_page, 1252 | 28604) {
        return Some(Vec::new());
    }
    if code_page != 1361 && !CODE_PAGES.iter().any(|page| page.id == code_page) {
        return None;
    }
    let mut info = CPINFO::default();
    // SAFETY: info is a writable CPINFO for the duration of this call.
    if unsafe { GetCPInfo(u32::from(code_page), &mut info) } == 0
        || !(1..=2).contains(&info.MaxCharSize)
    {
        return None;
    }
    let (ranges, _) = info.LeadByte.as_chunks::<2>();
    Some(
        ranges
            .iter()
            .take_while(|&&[first, _]| first != 0)
            .map(|&[first, last]| (first, last))
            .collect(),
    )
}

fn complete_prefix(bytes: &[u8], lead_bytes: &[(u8, u8)]) -> usize {
    let lead = |byte: &&u8| {
        lead_bytes
            .iter()
            .any(|&(first, last)| (first..=last).contains(*byte))
    };
    // A byte that cannot lead a character ends one, whether it stands alone or trails a
    // lead. Every character after the last such byte therefore takes two bytes, and the
    // final byte is a lead without its trail when an odd number of bytes follow there.
    let leads = bytes.iter().rev().take_while(lead).count();
    bytes.len() - leads % 2
}

pub(super) fn write(output: &mut impl Write, mut text: &str, code_page: u16) -> io::Result<()> {
    match code_page {
        65001 => return output.write_all(text.as_bytes()),
        28604 => {}
        _ => require_native_page(code_page)?,
    }
    // Other code page IDs may come from saved settings and keep their original
    // whole-text conversion, including any Windows-specific state behavior.
    if !CODE_PAGES.iter().any(|page| page.id == code_page) {
        return output.write_all(&encode_checked(text, code_page)?);
    }
    while !text.is_empty() {
        let (block, remainder) = text.split_at(text.floor_char_boundary(BLOCK_BYTES));
        output.write_all(&encode_checked(block, code_page)?)?;
        text = remainder;
    }
    Ok(())
}

fn encode_checked(text: &str, code_page: u16) -> io::Result<Vec<u8>> {
    if code_page == 28604 {
        return encode_iso_8859_14(text);
    }
    let bytes = encode_native(text, code_page)?;
    if !decode_native(&bytes, code_page).is_ok_and(|decoded| decoded == text) {
        return Err(unsupported_text(code_page));
    }
    Ok(bytes)
}

fn decode_iso_8859_14_byte(byte: u8) -> char {
    if byte < 0xa0 {
        char::from(byte)
    } else {
        char::from_u32(u32::from(ISO_8859_14_UPPER[usize::from(byte - 0xa0)]))
            .expect("ISO 8859-14 table contains only Unicode scalar values")
    }
}

fn encode_iso_8859_14(text: &str) -> io::Result<Vec<u8>> {
    text.chars()
        .map(|character| match character as u32 {
            value @ 0..=0x9f => Ok(value as u8),
            value => ISO_8859_14_UPPER
                .iter()
                .position(|&unit| u32::from(unit) == value)
                .map(|index| 0xa0 + index as u8)
                .ok_or_else(|| unsupported_text(28604)),
        })
        .collect()
}

fn require_native_page(code_page: u16) -> io::Result<()> {
    if code_page > 0 && unsafe { IsValidCodePage(u32::from(code_page)) } != 0 {
        return Ok(());
    }
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("Windows code page {code_page} is unavailable"),
    ))
}

fn decode_native(bytes: &[u8], code_page: u16) -> io::Result<String> {
    decode_native_units(bytes, code_page).map(|(text, _)| text)
}

/// The text and its UTF-16.
fn decode_native_units(bytes: &[u8], code_page: u16) -> io::Result<(String, Vec<u16>)> {
    if bytes.is_empty() {
        return Ok((String::new(), Vec::new()));
    }
    let input_length = native_length(bytes.len())?;
    let convert = |output, size| {
        // SAFETY: The input slice has input_length bytes. The output is null
        // for sizing or points to size writable UTF-16 units.
        unsafe {
            MultiByteToWideChar(
                u32::from(code_page),
                MB_ERR_INVALID_CHARS,
                bytes.as_ptr(),
                input_length,
                output,
                size,
            )
        }
    };
    let size = convert(null_mut(), 0);
    if size == 0 {
        let error = io::Error::last_os_error();
        return if error.raw_os_error() == Some(ERROR_NO_UNICODE_TRANSLATION as i32) {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("The file contains an invalid sequence for code page {code_page}"),
            ))
        } else {
            Err(error)
        };
    }
    let mut units = vec![0; size as usize];
    let written = convert(units.as_mut_ptr(), size);
    if written == 0 {
        return Err(io::Error::last_os_error());
    }
    units.truncate(written as usize);
    let text = String::from_utf16(&units)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok((text, units))
}

fn encode_native(text: &str, code_page: u16) -> io::Result<Vec<u8>> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    encode_units(&text.encode_utf16().collect::<Vec<_>>(), code_page)
}

fn encode_units(units: &[u16], code_page: u16) -> io::Result<Vec<u8>> {
    if units.is_empty() {
        return Ok(Vec::new());
    }
    let input_length = native_length(units.len())?;
    let mut used_default = 0;
    let mut convert = |output, size| {
        // SAFETY: The input slice has input_length UTF-16 units. The output
        // is null for sizing or points to size writable bytes.
        unsafe {
            WideCharToMultiByte(
                u32::from(code_page),
                WC_NO_BEST_FIT_CHARS,
                units.as_ptr(),
                input_length,
                output,
                size,
                null(),
                &mut used_default,
            )
        }
    };
    let size = convert(null_mut(), 0);
    if size == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut bytes = vec![0; size as usize];
    let written = convert(bytes.as_mut_ptr(), size);
    if written == 0 {
        return Err(io::Error::last_os_error());
    }
    if used_default != 0 {
        return Err(unsupported_text(code_page));
    }
    bytes.truncate(written as usize);
    Ok(bytes)
}

fn native_length(length: usize) -> io::Result<i32> {
    i32::try_from(length).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "The document is too large for Windows code page conversion",
        )
    })
}

fn unsupported_text(code_page: u16) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("Code page {code_page} cannot represent one or more characters in this document"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_encoding_matches_native_whole_text() -> io::Result<()> {
        for page in CODE_PAGES {
            if page.id != 28604 && require_native_page(page.id).is_err() {
                continue;
            }
            let mut sample = String::from("\0\r\n?A\n");
            for byte in 0x80..=u8::MAX {
                if let Ok(character) = decode(&[byte], page.id) {
                    sample.push_str(&character);
                }
            }
            let boundary = match page.id {
                932 => "あ",
                936 | 950 => "中",
                949 | 51949 => "한",
                1258 => "e\u{301}",
                28604 => "ŵ",
                _ => "a",
            };
            let text = format!("{}{boundary}{sample}", "x".repeat(BLOCK_BYTES - 1));
            let whole = encode_checked(&text, page.id);
            let mut blocks = Vec::new();
            let chunked = write(&mut blocks, &text, page.id);
            match whole {
                Ok(expected) => {
                    chunked?;
                    assert_eq!(blocks, expected, "code page {}", page.id);
                    assert_eq!(decode(&blocks, page.id)?, text, "code page {}", page.id);
                }
                Err(expected) => {
                    let actual = chunked.unwrap_err();
                    assert_eq!(actual.kind(), expected.kind(), "code page {}", page.id);
                    assert_eq!(
                        actual.to_string(),
                        expected.to_string(),
                        "code page {}",
                        page.id
                    );
                }
            }
        }
        Ok(())
    }

    #[test]
    fn block_decoding_keeps_dbcs_leads_and_embedded_nul() -> io::Result<()> {
        for code_page in [932, 936, 949, 950, 51949, 1361] {
            if require_native_page(code_page).is_err() {
                continue;
            }
            let text = format!(
                "{}日日\0\r\n{}",
                "x".repeat(BLOCK_BYTES - 1),
                "x".repeat(BLOCK_BYTES)
            );
            let bytes = encode_checked(&text, code_page)?;
            let bounded = BoundedReads {
                bytes: &bytes,
                interrupted: true,
                fail_at_end: false,
            };
            assert_eq!(read(bounded, code_page)?, text, "code page {code_page}");
        }
        assert_eq!(read(&[0x81, 0x00, 0x80][..], 1252)?, "\u{81}\0€");
        assert_eq!(read(&[0xa8, 0x00][..], 28604)?, "Ẁ\0");
        Ok(())
    }

    #[test]
    fn complete_prefix_matches_a_walk_from_the_start() {
        fn walk(bytes: &[u8], leads: &[(u8, u8)]) -> usize {
            let mut offset = 0;
            while let Some(&byte) = bytes.get(offset) {
                let lead = leads.iter().any(|&(first, last)| (first..=last).contains(&byte));
                if lead && offset + 1 == bytes.len() {
                    return offset;
                }
                offset += 1 + usize::from(lead);
            }
            bytes.len()
        }
        // Korean and Japanese lead ranges, which their trail bytes overlap.
        let pages: [&[(u8, u8)]; 3] = [&[(0x81, 0xfe)], &[(0x81, 0x9f), (0xe0, 0xfc)], &[]];
        let mut seed = 0x2545_f491_u32;
        for leads in pages {
            for length in 0..64 {
                for _ in 0..200 {
                    let bytes: Vec<u8> = (0..length)
                        .map(|_| {
                            seed ^= seed << 13;
                            seed ^= seed >> 17;
                            seed ^= seed << 5;
                            // Mostly bytes of the lead ranges, so that long runs of them occur.
                            if seed.is_multiple_of(4) { (seed >> 8) as u8 & 0x7f } else { 0x81 + (seed >> 8) as u8 % 0x7e }
                        })
                        .collect();
                    assert_eq!(complete_prefix(&bytes, leads), walk(&bytes, leads), "{bytes:02x?}");
                }
            }
        }
    }

    #[test]
    fn streamed_blocks_join_to_the_whole_text_and_stop_at_invalid_input() -> io::Result<()> {
        assert!(decodes_in_blocks(65001).is_none());
        for code_page in [949, 932] {
            if require_native_page(code_page).is_err() {
                continue;
            }
            let text = format!(
                "{}日本\r\n{}",
                "x".repeat(BLOCK_BYTES - 1),
                "日本 log\n".repeat(BLOCK_BYTES / 4)
            );
            let bytes = encode_checked(&text, code_page)?;
            let leads = decodes_in_blocks(code_page).expect("a code page of the menu");
            let mut joined = String::new();
            let mut blocks = 0;
            decode_blocks(&bytes[..], code_page, &leads, |block| {
                blocks += 1;
                joined.push_str(block);
                Ok(())
            })??;
            assert!(blocks > 2, "code page {code_page}");
            assert_eq!(joined, decode(&bytes, code_page)?, "code page {code_page}");

            // The sink's own error ends the stream as the outer error.
            let error = decode_blocks(&bytes[..], code_page, &leads, |_| {
                Err(io::ErrorKind::OutOfMemory.into())
            })
            .unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::OutOfMemory);
        }
        if require_native_page(932).is_ok() {
            let mut bytes = vec![b'x'; BLOCK_BYTES * 2];
            bytes.extend([0x82, b'\n']);
            bytes.extend(vec![b'y'; BLOCK_BYTES]);
            let leads = decodes_in_blocks(932).expect("Japanese is decoded in blocks");
            let mut joined = String::new();
            let invalid = decode_blocks(&bytes[..], 932, &leads, |block| {
                joined.push_str(block);
                Ok(())
            })?
            .unwrap_err();
            assert_eq!(invalid.kind(), io::ErrorKind::InvalidData);
            assert_eq!(joined, "x".repeat(BLOCK_BYTES * 2));
        }
        Ok(())
    }

    #[test]
    fn malformed_dbcs_keeps_strict_validation_and_read_error_precedence() {
        for bytes in [&[0x82][..], &[0x82, b'\n'][..]] {
            assert_eq!(
                read(bytes, 932).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
        let failed_read = BoundedReads {
            bytes: &[0x82, b'\n'],
            interrupted: true,
            fail_at_end: true,
        };
        assert_eq!(
            read(failed_read, 932).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    struct BoundedReads<'a> {
        bytes: &'a [u8],
        interrupted: bool,
        fail_at_end: bool,
    }

    impl Read for BoundedReads<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            assert!(buffer.len() <= BLOCK_BYTES);
            if std::mem::take(&mut self.interrupted) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if self.bytes.is_empty() && self.fail_at_end {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            self.bytes.read(buffer)
        }
    }
}
