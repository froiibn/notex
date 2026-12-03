use super::*;
use std::{
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};
#[path = "elevated_save_test_sha256.rs"]
mod sha256;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "notex-elevated-stream-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn frozen_bytes(path: &Path, bytes: &[u8]) -> io::Result<Frozen> {
    prepare(path, &SaveTarget::capture(path)?, |writer| {
        writer.write_all(bytes)
    })
}
fn perform_here(frozen: &Frozen) -> io::Result<()> {
    let view = View::read(frozen.mapping.0, frozen.length)?;
    perform(unsafe { GetCurrentProcess() }, unsafe {
        std::slice::from_raw_parts(view.0.Value.cast(), frozen.length)
    })
}
fn child(frozen: &Frozen) -> io::Result<bool> {
    Ok(Command::new(std::env::current_exe()?)
        .args([
            "--exact",
            "elevated_save::tests::child_receive",
            "--nocapture",
        ])
        .env(
            "NOTEX_ELEVATED_TEST_RECEIVE",
            format!(
                "{} {} {}",
                std::process::id(),
                frozen.mapping.0 as usize,
                frozen.length
            ),
        )
        .status()?
        .success())
}
#[test]
fn child_receive() {
    let Ok(input) = std::env::var("NOTEX_ELEVATED_TEST_RECEIVE") else {
        return;
    };
    let args = input.split(' ').map(OsString::from).collect::<Vec<_>>();
    // Only the unit-test executable exposes this normal-integrity entry. The
    // production command still requires elevation before calling receive.
    receive(&args).unwrap();
}
#[test]
fn readonly_cross_process_transfer_and_supported_encodings() -> io::Result<()> {
    let fixture = Fixture::new();
    let text = "한글😀\r\nA\0".repeat(100_000);
    for encoding in [
        document::Encoding::Utf8,
        document::Encoding::Utf8Bom,
        document::Encoding::Utf16Le,
        document::Encoding::Utf16Be,
        document::Encoding::Utf16LeNoBom,
        document::Encoding::Utf16BeNoBom,
    ] {
        let path = fixture.0.join(format!("unicode-{encoding:?}.txt"));
        let expected = document::encoded_bytes(&text, encoding)?;
        let frozen = prepare(&path, &SaveTarget::capture(&path)?, |writer| {
            document::write_document(writer, &text, encoding)
        })?;
        assert!(
            unsafe { MapViewOfFile(frozen.mapping.0, FILE_MAP_WRITE, 0, 0, frozen.length) }
                .Value
                .is_null()
        );
        for section in &frozen._chunks {
            assert!(
                unsafe { MapViewOfFile(section.0, FILE_MAP_WRITE, 0, 0, 1) }
                    .Value
                    .is_null()
            );
        }
        assert!(child(&frozen)?);
        assert_eq!(
            sha256::digest(File::open(&path)?)?,
            sha256::digest(expected.as_slice())?
        );
    }
    for (encoding, text) in [
        (document::Encoding::Windows1252, "Café €\r\n"),
        (document::Encoding::Windows949, "한글\r\n"),
        (document::Encoding::CodePage(932), "日本語\r\n"),
    ] {
        let path = fixture.0.join(format!("legacy-{encoding:?}.txt"));
        let expected = document::encoded_bytes(text, encoding)?;
        let frozen = prepare(&path, &SaveTarget::capture(&path)?, |writer| {
            document::write_document(writer, text, encoding)
        })?;
        assert!(child(&frozen)?);
        assert_eq!(std::fs::read(path)?, expected);
    }
    Ok(())
}
#[test]
fn changed_targets_invalid_protocol_and_partial_failure_leave_destination_intact() -> io::Result<()>
{
    let fixture = Fixture::new();
    let path = fixture.0.join("original.txt");
    std::fs::write(&path, b"original")?;
    let frozen = frozen_bytes(&path, b"unsaved")?;
    std::fs::write(&path, b"changed externally")?;
    assert!(perform_here(&frozen).is_err());
    assert_eq!(std::fs::read(&path)?, b"changed externally");
    assert!(perform(unsafe { GetCurrentProcess() }, b"NTXSAVE1").is_err());
    let view = View::read(frozen.mapping.0, frozen.length)?;
    let bytes = unsafe { std::slice::from_raw_parts(view.0.Value.cast::<u8>(), frozen.length) };
    let mut damaged = bytes.to_vec();
    damaged[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
    assert!(perform(unsafe { GetCurrentProcess() }, &damaged).is_err());
    let large = prepare(&path, &SaveTarget::capture(&path)?, |writer| {
        writer.write_all(&vec![b'x'; CHUNK_SIZE])?;
        writer.write_all(b"tail")
    })?;
    let view = View::read(large.mapping.0, large.length)?;
    let bytes = unsafe { std::slice::from_raw_parts(view.0.Value.cast::<u8>(), large.length) };
    let mut broken: Request = serde_json::from_slice(&bytes[16..])?;
    broken.chunks[1].handle = usize::MAX - 64;
    let header = serde_json::to_vec(&broken)?;
    let mut packet = MAGIC.to_vec();
    packet.extend_from_slice(&(header.len() as u64).to_le_bytes());
    packet.extend_from_slice(&header);
    assert!(perform(unsafe { GetCurrentProcess() }, &packet).is_err());
    assert_eq!(std::fs::read(&path)?, b"changed externally");
    assert_eq!(
        std::fs::read_dir(&fixture.0)?.count(),
        1,
        "failed staging file leaked"
    );
    assert!(
        prepare(
            Path::new(r"\\server\share\file"),
            &SaveTarget::capture(&path)?,
            |_| Ok(())
        )
        .is_err()
    );
    assert!(verified_parent(std::process::id()).is_err());
    Ok(())
}
#[test]
fn cancellation_encoding_failure_and_new_file_race_do_not_commit() -> io::Result<()> {
    let fixture = Fixture::new();
    let path = fixture.0.join("new.txt");
    let frozen = frozen_bytes(&path, b"new")?;
    std::fs::write(&path, b"racing creation")?;
    assert!(perform_here(&frozen).is_err());
    let approval = SaveTarget::capture(&path)?;
    assert!(
        prepare(&path, &approval, |writer| {
            writer.write_all(&vec![b'x'; CHUNK_SIZE + 1])?;
            Err(io::ErrorKind::Interrupted.into())
        })
        .is_err()
    );
    assert!(
        prepare(&path, &approval, |writer| document::write_document(
            writer,
            "漢字",
            document::Encoding::Windows1252
        ))
        .is_err()
    );
    let mut called = false;
    assert!(
        retry_with_writer(
            null_mut(),
            &path,
            &approval,
            io::Error::from_raw_os_error(32),
            |_| {
                called = true;
                Ok(())
            }
        )
        .is_err()
    );
    assert!(!called);
    assert_eq!(std::fs::read(&path)?, b"racing creation");
    let empty = fixture.0.join("empty.txt");
    perform_here(&frozen_bytes(&empty, b"")?)?;
    assert_eq!(std::fs::metadata(empty)?.len(), 0);
    Ok(())
}

#[test]
fn malformed_chunk_descriptors_and_mismatched_approval_are_rejected() -> io::Result<()> {
    let fixture = Fixture::new();
    let path = fixture.0.join("approved.txt");
    let other = fixture.0.join("different.txt");
    std::fs::write(&path, b"keep approved")?;
    std::fs::write(&other, b"keep other")?;
    let frozen = frozen_bytes(&path, b"replacement")?;
    let view = View::read(frozen.mapping.0, frozen.length)?;
    let bytes = unsafe { std::slice::from_raw_parts(view.0.Value.cast::<u8>(), frozen.length) };
    let original: serde_json::Value = serde_json::from_slice(&bytes[16..])?;
    let mut variants = Vec::new();
    for (field, value) in [
        ("handle", 0usize),
        ("length", 0),
        ("length", CHUNK_SIZE + 1),
    ] {
        let mut changed = original.clone();
        changed["chunks"][0][field] = value.into();
        variants.push(changed);
    }
    let mut changed = original.clone();
    changed["length"] = 999u64.into();
    variants.push(changed);
    let mut changed = original.clone();
    changed["chunks"]
        .as_array_mut()
        .unwrap()
        .push(original["chunks"][0].clone());
    changed["length"] = 22u64.into();
    variants.push(changed);
    let mut changed = original.clone();
    changed["unexpected"] = true.into();
    variants.push(changed);
    let mut changed = original.clone();
    changed["path"] = serde_json::to_value(other.as_os_str().encode_wide().collect::<Vec<_>>())?;
    variants.push(changed);
    let mut changed = original.clone();
    changed["chunks"] =
        serde_json::Value::Array(vec![original["chunks"][0].clone(); MAX_CHUNKS + 1]);
    variants.push(changed);
    for changed in variants {
        let header = serde_json::to_vec(&changed)?;
        let mut packet = MAGIC.to_vec();
        packet.extend_from_slice(&(header.len() as u64).to_le_bytes());
        packet.extend_from_slice(&header);
        assert!(perform(unsafe { GetCurrentProcess() }, &packet).is_err());
    }
    assert_eq!(std::fs::read(path)?, b"keep approved");
    assert_eq!(std::fs::read(other)?, b"keep other");
    Ok(())
}
#[test]
#[ignore = "allocates >1GiB anonymous immutable payload and writes its exact helper output"]
fn over_one_gibibyte_cross_process_utf16_hash_matches() -> io::Result<()> {
    let fixture = Fixture::new();
    let path = fixture.0.join("over-one-GiB-한글.txt");
    let block =
        document::encoded_bytes(&"한글😀\r\n".repeat(4096), document::Encoding::Utf16LeNoBom)?;
    let repeats = (1024 * 1024 * 1024 / block.len()) + 2;
    let mut expected = sha256::Hasher::new()?;
    let frozen = prepare(&path, &SaveTarget::capture(&path)?, |writer| {
        writer.write_all(&[0xff, 0xfe])?;
        expected.write_all(&[0xff, 0xfe])?;
        for _ in 0..repeats {
            writer.write_all(&block)?;
            expected.write_all(&block)?;
        }
        Ok(())
    })?;
    let length = 2 + (block.len() * repeats) as u64;
    assert!(length > 1024 * 1024 * 1024);
    assert!(frozen.length < MAX_HEADER);
    assert!(child(&frozen)?);
    assert_eq!(std::fs::metadata(&path)?.len(), length);
    let expected = expected.finish()?;
    let actual = sha256::digest(File::open(&path)?)?;
    assert_eq!(actual, expected);
    println!(
        "PASS Windows64 verified-parent helper bytes={length} sections={} SHA256={actual}",
        frozen._chunks.len()
    );
    Ok(())
}
