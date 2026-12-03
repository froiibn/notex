use std::io::{self, Read};

const BUFFER_SIZE: usize = 16 * 1024;

pub(super) fn decode(reader: impl Read, little_endian: bool) -> io::Result<String> {
    let mut text = String::new();
    decode_into(reader, little_endian, |block| {
        text.push_str(block);
        Ok(())
    })?;
    Ok(text)
}

pub(crate) fn decode_into(
    mut reader: impl Read,
    little_endian: bool,
    mut append: impl FnMut(&str) -> io::Result<()>,
) -> io::Result<()> {
    let unit = if little_endian {
        u16::from_le_bytes
    } else {
        u16::from_be_bytes
    };
    let mut buffer = [0; BUFFER_SIZE];
    let mut text = String::new();
    let mut carry = 0;
    let mut high_surrogate = None;
    let mut invalid_surrogate = false;
    loop {
        let count = match reader.read(&mut buffer[carry..]) {
            Ok(0) => break,
            Ok(count) => count + carry,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let (pairs, remainder) = buffer[..count].as_chunks::<2>();
        if !invalid_surrogate && let Some((last, prefix)) = pairs.split_last() {
            let last = unit(*last);
            let (pairs, pending) = if (0xd800..=0xdbff).contains(&last) {
                (prefix, Some(last))
            } else {
                (pairs, None)
            };
            let units = high_surrogate
                .into_iter()
                .chain(pairs.iter().copied().map(unit));
            for character in char::decode_utf16(units) {
                match character {
                    Ok(character) => text.push(character),
                    Err(_) => {
                        invalid_surrogate = true;
                        break;
                    }
                }
            }
            high_surrogate = pending;
            if !invalid_surrogate && !text.is_empty() {
                append(&text)?;
            }
            text.clear();
        }
        carry = remainder.len();
        if let Some(byte) = remainder.first().copied() {
            buffer[0] = byte;
        }
    }
    if carry != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "UTF-16 ends with a partial code unit",
        ));
    }
    if invalid_surrogate || high_surrogate.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "UTF-16 contains an invalid surrogate",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ShortReads<'a> {
        bytes: &'a [u8],
        limit: usize,
        interrupt: bool,
    }

    impl Read for ShortReads<'_> {
        fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
            if std::mem::take(&mut self.interrupt) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let count = output.len().min(self.limit);
            self.bytes.read(&mut output[..count])
        }
    }

    fn encode(text: &str, little_endian: bool) -> Vec<u8> {
        text.encode_utf16()
            .flat_map(|unit| {
                if little_endian {
                    unit.to_le_bytes()
                } else {
                    unit.to_be_bytes()
                }
            })
            .collect()
    }

    #[test]
    fn preserves_utf16_at_partial_reads_and_fixed_buffer_boundaries() -> io::Result<()> {
        let text = format!("{}🦀\r\n한글\n🎉\r\0", "x".repeat(BUFFER_SIZE / 2 - 1));
        for little_endian in [false, true] {
            let bytes = encode(&text, little_endian);
            for limit in [1, 3, BUFFER_SIZE] {
                let reader = ShortReads {
                    bytes: &bytes,
                    limit,
                    interrupt: true,
                };
                assert_eq!(decode(reader, little_endian)?, text);
            }
        }
        Ok(())
    }

    #[test]
    fn distinguishes_odd_byte_and_invalid_surrogates() {
        for (bytes, expected) in [
            (&[0x00, 0xd8][..], "invalid surrogate"),
            (&[0x00, 0xdc][..], "invalid surrogate"),
            (&[0x00, 0xd8, 0x00, 0xd8][..], "invalid surrogate"),
            (&[0x00, 0xd8, 0x00][..], "partial code unit"),
            (&[0x00, 0xdc, 0x00][..], "partial code unit"),
        ] {
            let reader = ShortReads {
                bytes,
                limit: 1,
                interrupt: false,
            };
            let error = decode(reader, true).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
            assert!(error.to_string().contains(expected), "{error}");
        }
    }
}
