// Explicit human-consent fixture. Never run unattended: it requests normal
// application consent and Windows UAC for one isolated protected target.
include!("elevated_save_standalone.rs");
#[path = "elevated_save_test_sha256.rs"]
mod sha256;
use std::{
    fs::OpenOptions,
    io::{self, Write},
    path::PathBuf,
};

fn main() -> io::Result<()> {
    if let Some(code) = elevated_save::dispatch() {
        std::process::exit(code as i32);
    }
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(
        args.next()
            .ok_or_else(|| io::Error::other("Pass an isolated ACL-protected local target"))?,
    );
    if args.next().is_some() {
        return Err(io::Error::other("Expected one target path"));
    }
    let approval = document::SaveTarget::capture(&path)?;
    let before = if path.exists() {
        Some(sha256::digest(std::fs::File::open(&path)?)?)
    } else {
        None
    };
    let probe = path
        .parent()
        .ok_or_else(|| io::Error::other("Target needs a parent directory"))?
        .join(format!(".notex-elevation-probe-{}", std::process::id()));
    let denied = match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(file) => {
            drop(file);
            std::fs::remove_file(probe)?;
            return Err(io::Error::other(
                "Use an isolated fixture directory that denies ordinary writes",
            ));
        }
        Err(error) if error.raw_os_error() == Some(5) => error,
        Err(error) => return Err(error),
    };
    let block =
        document::encoded_bytes(&"한글😀\r\n".repeat(4096), document::Encoding::Utf16LeNoBom)?;
    let repeats = (1024 * 1024 * 1024 / block.len()) + 2;
    let bytes = 2 + (block.len() * repeats) as u64;
    let mut expected = sha256::Hasher::new()?;
    let saved = elevated_save::retry_with_writer(
        std::ptr::null_mut(),
        &path,
        &approval,
        denied,
        |writer| {
            writer.write_all(&[0xff, 0xfe])?;
            expected.write_all(&[0xff, 0xfe])?;
            for _ in 0..repeats {
                writer.write_all(&block)?;
                expected.write_all(&block)?;
            }
            Ok(())
        },
    )?;
    let actual = if path.exists() {
        Some(sha256::digest(std::fs::File::open(&path)?)?)
    } else {
        None
    };
    if saved {
        let expected = expected.finish()?;
        if std::fs::metadata(&path)?.len() != bytes || actual.as_deref() != Some(&expected) {
            return Err(io::Error::other("Elevated output length/hash differs"));
        }
        println!(
            "{}",
            serde_json::json!({"schema":1,"actualUac":true,"saved":true,"bytes":bytes,"sha256":expected})
        );
    } else {
        if actual != before {
            return Err(io::Error::other("Cancelled save changed the target"));
        }
        println!(
            "{}",
            serde_json::json!({"schema":1,"saved":false,"cancelled":true,"targetUnchanged":true,"sha256":actual})
        );
    }
    Ok(())
}
