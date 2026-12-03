use super::*;
use std::process::Command;
#[path = "elevated_save_test_sha256.rs"]
mod sha256;

#[test]
fn actual_encoder_over_one_gibibyte_verified_child_transfer() -> io::Result<()> {
    let root =
        std::env::temp_dir().join(format!("notex-actual-large-encoder-{}", std::process::id()));
    std::fs::create_dir(&root)?;
    let outcome = (|| -> io::Result<()> {
        let path = root.join("actual-UTF16LE.txt");
        let source_length = 512 * 1024 * 1024 + 4096;
        let mut text = "A".repeat(source_length);
        text.push('!');
        let frozen = prepare(&path, &SaveTarget::capture(&path)?, |writer| {
            document::write_document(writer, &text, document::Encoding::Utf16Le)
        })?;
        let view = View::read(frozen.mapping.0, frozen.length)?;
        let packet =
            unsafe { std::slice::from_raw_parts(view.0.Value.cast::<u8>(), frozen.length) };
        let (_, _, request) = request(packet)?;
        assert_eq!(request.length, 1_073_750_020);
        assert_eq!(request.chunks.len(), 129);
        assert!(
            request
                .chunks
                .iter()
                .all(|chunk| chunk.length <= CHUNK_SIZE)
        );
        assert!(
            Command::new(std::env::current_exe()?)
                .args([
                    "--exact",
                    "elevated_save::tests::child_receive",
                    "--nocapture"
                ])
                .env(
                    "NOTEX_ELEVATED_TEST_RECEIVE",
                    format!(
                        "{} {} {}",
                        std::process::id(),
                        frozen.mapping.0 as usize,
                        frozen.length
                    )
                )
                .status()?
                .success()
        );
        assert_eq!(std::fs::metadata(&path)?.len(), request.length);
        let mut expected = sha256::Hasher::new()?;
        expected.write_all(&[0xff, 0xfe])?;
        let block = [b'A', 0].repeat(64 * 1024);
        let mut remaining = source_length * 2;
        while remaining != 0 {
            let count = remaining.min(block.len());
            expected.write_all(&block[..count])?;
            remaining -= count;
        }
        expected.write_all(&[b'!', 0])?;
        let expected = expected.finish()?;
        let actual = sha256::digest(File::open(&path)?)?;
        assert_eq!(actual, expected);
        println!(
            "PASS actual write_document UTF16LE input={} output={} sections={} maxView={} SHA256={actual}",
            text.len(),
            request.length,
            request.chunks.len(),
            CHUNK_SIZE
        );
        Ok(())
    })();
    let cleanup = std::fs::remove_dir_all(&root);
    outcome?;
    cleanup
}
