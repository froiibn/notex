use super::*;

fn key(password: &str) -> Key {
    Key::derive(password, [7; 16], MIN_ITERATIONS).unwrap()
}

fn sample(length: usize) -> Vec<u8> {
    (0..length).map(|index| (index * 31 % 251) as u8).collect()
}

#[test]
fn round_trips_at_every_block_boundary() -> io::Result<()> {
    let key = key("correct horse");
    for length in [0, 1, BLOCK - 1, BLOCK, BLOCK + 1, 2 * BLOCK, 2 * BLOCK + 5] {
        let plain = sample(length);
        let sealed = seal(&plain, &key)?;
        let blocks = length.div_ceil(BLOCK).max(1);
        assert_eq!(sealed.len(), HEADER + length + blocks * TAG, "length {length}");
        assert_eq!(unseal(&sealed, &key)?, plain, "length {length}");
        let header = Header::read(sealed.as_slice())?.unwrap();
        let reader = Reader::new(&sealed[HEADER..], &key, &header, sealed.len() as u64)?;
        assert_eq!(reader.len(), length as u64);
    }
    Ok(())
}

#[test]
fn writes_in_pieces_like_a_whole() -> io::Result<()> {
    let key = key("pieces");
    let plain = sample(BLOCK * 2 + 77);
    let mut writer = Writer::new(Vec::new(), &key)?;
    for piece in plain.chunks(4093) {
        writer.write_all(piece)?;
    }
    assert_eq!(unseal(&writer.finish()?, &key)?, plain);
    Ok(())
}

#[test]
fn a_wrong_password_is_reported_as_such() -> io::Result<()> {
    let sealed = seal(b"secret", &key("right"))?;
    let error = unseal(&sealed, &key("wrong")).unwrap_err();
    assert!(is_wrong_password(&error), "{error}");
    Ok(())
}

#[test]
fn every_save_has_its_own_header_and_ciphertext() -> io::Result<()> {
    let key = key("same");
    let (first, second) = (seal(b"same text", &key)?, seal(b"same text", &key)?);
    assert_ne!(first[..HEADER], second[..HEADER]);
    assert_ne!(first[HEADER..], second[HEADER..]);
    assert_eq!(first[..36], second[..36], "only the file nonce differs");
    assert!(key.fits(&Header::read(first.as_slice())?.unwrap()));
    assert!(!super::Key::derive("same", [8; 16], MIN_ITERATIONS)?
        .fits(&Header::read(first.as_slice())?.unwrap()));
    Ok(())
}

#[test]
fn changes_to_the_file_do_not_open() -> io::Result<()> {
    let key = key("tamper");
    let sealed = seal(&sample(BLOCK * 2 + 10), &key)?;
    let whole = BLOCK + TAG;

    let mut header = sealed.clone();
    header[50] ^= 1;
    assert!(is_wrong_password(&unseal(&header, &key).unwrap_err()));

    let mut second = sealed.clone();
    second[HEADER + whole + 5] ^= 1;
    let error = unseal(&second, &key).unwrap_err();
    assert!(!is_wrong_password(&error) && error.kind() == io::ErrorKind::InvalidData);

    // Cut after a whole block: the block read as last was sealed as not last.
    let cut = &sealed[..HEADER + whole * 2];
    assert!(unseal(cut, &key).is_err());
    assert!(unseal(&sealed[..sealed.len() - 1], &key).is_err());
    assert!(unseal(&sealed[..HEADER], &key).is_err());

    let mut swapped = sealed.clone();
    let (first, rest) = swapped[HEADER..].split_at_mut(whole);
    first.swap_with_slice(&mut rest[..whole]);
    assert!(unseal(&swapped, &key).is_err());
    Ok(())
}

#[test]
fn ordinary_files_are_not_taken_for_protected_ones() -> io::Result<()> {
    assert!(Header::read(&b"plain text"[..])?.is_none());
    assert!(Header::read(&b""[..])?.is_none());
    assert!(Header::read(&b"NOTEXENC"[..]).is_err());
    let mut future = seal(b"x", &key("v"))?;
    future[8] = 2;
    assert!(Header::read(future.as_slice()).is_err());
    Ok(())
}

#[test]
fn the_header_holds_zero_bytes_so_text_search_skips_the_file() -> io::Result<()> {
    let sealed = seal(b"", &key("nul"))?;
    assert_eq!(sealed[10..12], [0, 0]);
    Ok(())
}

#[test]
fn reading_again_from_the_start_gives_the_same_bytes() -> io::Result<()> {
    let key = key("again");
    let plain = sample(BLOCK + 300);
    let sealed = seal(&plain, &key)?;
    let header = Header::read(sealed.as_slice())?.unwrap();
    let mut cursor = io::Cursor::new(sealed.clone());
    cursor.set_position(HEADER as u64);
    let mut reader = Reader::new(cursor, &key, &header, sealed.len() as u64)?;
    let mut start = vec![0; 1000];
    reader.read_exact(&mut start)?;
    reader.rewind()?;
    let mut all = Vec::new();
    reader.read_to_end(&mut all)?;
    assert_eq!(all, plain);
    assert!(reader.seek(SeekFrom::Start(5)).is_err());
    Ok(())
}

#[test]
fn a_new_password_gets_a_salt_and_the_full_work_factor() -> io::Result<()> {
    let key = Key::new("password")?;
    assert_eq!(key.iterations, ITERATIONS);
    let sealed = seal(b"text", &key)?;
    let header = Header::read(sealed.as_slice())?.unwrap();
    assert_eq!(header.iterations(), ITERATIONS);
    let again = Key::for_header("password", &header)?;
    assert_eq!(unseal(&sealed, &again)?, b"text");
    assert_ne!(Key::new("password")?.salt, key.salt);
    Ok(())
}
