// The plugin byte-conversion modes mirror the documented original UniMode values.
// The original detection policy is in PowerEditor/src/Utf8_16.cpp (Scott Kirkwood).
use crate::document::Encoding;
use std::io;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Mode {
    Ansi = 0,
    Utf8Bom = 1,
    Utf16Be = 2,
    Utf16Le = 3,
    Utf8 = 4,
    Ascii = 5,
    Utf16BeUnmarked = 6,
    Utf16LeUnmarked = 7,
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn IsTextUnicode(bytes: *const u8, length: i32, tests: *mut i32) -> i32;
}

impl Mode {
    pub fn from_id(id: isize) -> Option<Self> {
        [
            Self::Ansi,
            Self::Utf8Bom,
            Self::Utf16Be,
            Self::Utf16Le,
            Self::Utf8,
            Self::Ascii,
            Self::Utf16BeUnmarked,
            Self::Utf16LeUnmarked,
        ]
        .get(usize::try_from(id).ok()?)
        .copied()
    }

    pub fn from_encoding(encoding: Encoding) -> Self {
        match encoding {
            Encoding::Utf8 => Self::Utf8,
            Encoding::Utf8Bom => Self::Utf8Bom,
            Encoding::Utf16Le => Self::Utf16Le,
            Encoding::Utf16Be => Self::Utf16Be,
            Encoding::Utf16LeNoBom => Self::Utf16LeUnmarked,
            Encoding::Utf16BeNoBom => Self::Utf16BeUnmarked,
            Encoding::Ansi(_) => Self::Ansi,
            Encoding::Windows1252 | Encoding::Windows949 | Encoding::CodePage(_) => Self::Utf8,
        }
    }

    pub fn encoding(self) -> Encoding {
        match self {
            Self::Ansi => Encoding::system_ansi(),
            Self::Utf8 | Self::Ascii => Encoding::Utf8,
            Self::Utf8Bom => Encoding::Utf8Bom,
            Self::Utf16Le => Encoding::Utf16Le,
            Self::Utf16Be => Encoding::Utf16Be,
            Self::Utf16LeUnmarked => Encoding::Utf16LeNoBom,
            Self::Utf16BeUnmarked => Encoding::Utf16BeNoBom,
        }
    }
    pub fn detect(bytes: &[u8]) -> Self {
        match bytes {
            [0xef, 0xbb, 0xbf, ..] => Self::Utf8Bom,
            [0xfe, 0xff, ..] => Self::Utf16Be,
            [0xff, 0xfe, ..] => Self::Utf16Le,
            [first, 0, ..] if *first != 0 && Self::is_unmarked_utf16(bytes) => {
                Self::Utf16LeUnmarked
            }
            _ if !bytes.contains(&0) && bytes.is_ascii() => Self::Ascii,
            _ if !bytes.contains(&0) && str::from_utf8(bytes).is_ok() => Self::Utf8,
            _ => Self::Ansi,
        }
    }

    fn is_unmarked_utf16(bytes: &[u8]) -> bool {
        const IS_TEXT_UNICODE_STATISTICS: i32 = 2;
        if !bytes.len().is_multiple_of(2) {
            return false;
        }
        i32::try_from(bytes.len()).is_ok_and(|length| {
            let mut tests = IS_TEXT_UNICODE_STATISTICS;
            unsafe { IsTextUnicode(bytes.as_ptr(), length, &mut tests) != 0 }
        })
    }

    pub fn to_native_bytes(self, utf8: &[u8]) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        match self {
            Self::Utf8Bom => bytes.extend_from_slice(b"\xef\xbb\xbf"),
            Self::Utf16Be => bytes.extend_from_slice(b"\xfe\xff"),
            Self::Utf16Le => bytes.extend_from_slice(b"\xff\xfe"),
            _ => {}
        }
        if let Some(big_endian) = self.utf16_endian() {
            let text = str::from_utf8(utf8).map_err(invalid_data)?;
            for unit in text.encode_utf16() {
                let encoded = if big_endian {
                    unit.to_be_bytes()
                } else {
                    unit.to_le_bytes()
                };
                bytes.extend_from_slice(&encoded);
            }
        } else {
            bytes.extend_from_slice(utf8);
        }
        Ok(bytes)
    }

    pub fn into_editor_bytes(self, mut bytes: Vec<u8>) -> io::Result<Vec<u8>> {
        let skip = match self {
            Self::Utf8Bom => 3,
            Self::Utf16Be | Self::Utf16Le => 2,
            _ => 0,
        };
        let payload = bytes
            .get(skip..)
            .ok_or_else(|| invalid_data("Incomplete encoding marker"))?;
        if let Some(big_endian) = self.utf16_endian() {
            let (pairs, remainder) = payload.as_chunks::<2>();
            if !remainder.is_empty() {
                return Err(invalid_data("Incomplete UTF-16 code unit"));
            }
            let units = pairs.iter().map(|&pair| {
                if big_endian {
                    u16::from_be_bytes(pair)
                } else {
                    u16::from_le_bytes(pair)
                }
            });
            char::decode_utf16(units)
                .collect::<Result<String, _>>()
                .map(String::into_bytes)
                .map_err(invalid_data)
        } else {
            if self != Self::Ansi {
                str::from_utf8(payload).map_err(invalid_data)?;
            }
            bytes.drain(..skip);
            Ok(bytes)
        }
    }

    fn utf16_endian(self) -> Option<bool> {
        match self {
            Self::Utf16Be | Self::Utf16BeUnmarked => Some(true),
            Self::Utf16Le | Self::Utf16LeUnmarked => Some(false),
            _ => None,
        }
    }
}

fn invalid_data(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

#[test]
fn marked_and_explicit_unmarked_modes_round_trip_unicode_and_nul() {
    let input = "one\0가🙂\r\ntwo".as_bytes();
    for mode in [
        Mode::Utf8Bom,
        Mode::Utf16Be,
        Mode::Utf16Le,
        Mode::Utf16BeUnmarked,
        Mode::Utf16LeUnmarked,
    ] {
        let raw = mode.to_native_bytes(input).unwrap();
        assert_eq!(mode.into_editor_bytes(raw).unwrap(), input);
    }
}

#[test]
fn marker_and_legacy_classification_keep_raw_bytes() {
    assert_eq!(Mode::detect(b""), Mode::Ascii);
    assert_eq!(Mode::detect(b"plain\n"), Mode::Ascii);
    assert_eq!(Mode::detect("가🙂".as_bytes()), Mode::Utf8);
    assert_eq!(Mode::detect(b"\xef\xbb\xbfabc"), Mode::Utf8Bom);
    assert_eq!(Mode::detect(b"\xff\xfeA\0"), Mode::Utf16Le);
    assert_eq!(Mode::detect(b"\xfe\xff\0A"), Mode::Utf16Be);
    assert_eq!(Mode::detect(b"\x81\0\xff"), Mode::Ansi);
    assert_eq!(
        Mode::Ansi.into_editor_bytes(vec![0x81, 0, 0xff]).unwrap(),
        [0x81, 0, 0xff]
    );
    assert!(
        Mode::Utf16Be
            .into_editor_bytes(vec![0xfe, 0xff, 0xd8, 0])
            .is_err()
    );
    assert!(
        Mode::Utf16Le
            .into_editor_bytes(vec![0xff, 0xfe, 0])
            .is_err()
    );
}
