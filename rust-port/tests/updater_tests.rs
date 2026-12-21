use super::*;

const DIGEST: &str = "b88e08b2a72ba13dd4a65a5f58b56a6e1c4f69114d9b1030d5007f4bab5fdd56";

fn release(tag: &str, assets: &str) -> String {
    format!(
        r#"{{"tag_name":"{tag}","html_url":"https://github.com/froiibn/notex/releases/tag/{tag}",
        "draft":false,"prerelease":false,"assets":[{assets}]}}"#
    )
}

fn setup(name: &str, url: &str, digest: &str) -> String {
    format!(r#"{{"name":"{name}","size":8276752,"digest":"{digest}","browser_download_url":"{url}"}}"#)
}

#[test]
fn versions_compare_by_number() {
    assert_eq!(Version::parse("notex-v0.1.24"), Some(Version([0, 1, 24])));
    assert_eq!(Version::parse("0.1.9"), Some(Version([0, 1, 9])));
    assert!(Version::parse("0.1.10") > Version::parse("0.1.9"));
    assert!(Version::parse("1.0.0") > Version::parse("0.99.99"));
    for wrong in ["", "0.1", "0.1.2.3", "v0.1.2", "0.1.x", "0.1.-2", "0..1", "0.1.24-beta"] {
        assert_eq!(Version::parse(wrong), None, "{wrong}");
    }
    assert_eq!(Version::current().to_string(), env!("CARGO_PKG_VERSION"));
}

#[test]
fn reads_the_setup_of_this_architecture() {
    let x64 = setup(
        "NoteX-0.1.24-windows-x64-setup.exe",
        "https://github.com/froiibn/notex/releases/download/notex-v0.1.24/NoteX-0.1.24-windows-x64-setup.exe",
        &format!("sha256:{}", DIGEST.to_uppercase()),
    );
    let zip = setup("NoteX-0.1.24-windows-x64-setup.zip", "https://github.com/a", "sha256:00");
    let json = release("notex-v0.1.24", &format!("{zip},{x64}"));
    let found = parse_release(&json, "x64").unwrap();
    assert_eq!(found.version, Version([0, 1, 24]));
    assert_eq!(found.page, "https://github.com/froiibn/notex/releases/tag/notex-v0.1.24");
    let asset = found.setup.unwrap();
    assert_eq!(asset.name, "NoteX-0.1.24-windows-x64-setup.exe");
    assert_eq!(asset.sha256, DIGEST);
    assert_eq!(asset.size, 8276752);
    // A release without a setup for this architecture is found, but cannot be installed.
    assert!(parse_release(&json, "arm64").unwrap().setup.is_none());
}

#[test]
fn refuses_releases_it_cannot_trust() {
    let name = "NoteX-0.1.24-windows-x64-setup.exe";
    let url = "https://github.com/froiibn/notex/releases/download/notex-v0.1.24/x.exe";
    let good = setup(name, url, &format!("sha256:{DIGEST}"));
    assert!(parse_release(&release("notex-v0.1.24", &good), "x64").is_ok());
    // No digest, another algorithm, a short digest, a download elsewhere.
    for asset in [
        setup(name, url, ""),
        setup(name, url, &format!("sha512:{DIGEST}")),
        setup(name, url, "sha256:abcd"),
        setup(name, "https://example.com/x.exe", &format!("sha256:{DIGEST}")),
        setup(name, "http://github.com/x.exe", &format!("sha256:{DIGEST}")),
    ] {
        assert!(parse_release(&release("notex-v0.1.24", &asset), "x64").is_err(), "{asset}");
    }
    let oversized = good.replace("8276752", "999999999999");
    assert!(parse_release(&release("notex-v0.1.24", &oversized), "x64").is_err());
    assert!(parse_release(&release("v2", &good), "x64").is_err());
    let prerelease = release("notex-v0.1.24", &good).replace("\"prerelease\":false", "\"prerelease\":true");
    assert!(parse_release(&prerelease, "x64").is_err());
    assert!(parse_release("not json", "x64").is_err());
}

#[test]
fn checks_once_a_day() {
    let day = 24 * 60 * 60;
    assert!(is_due(None, 1_000_000));
    assert!(!is_due(Some(1_000_000), 1_000_000 + day - 1));
    assert!(is_due(Some(1_000_000), 1_000_000 + day));
    // A clock set back does not stop the checks.
    assert!(is_due(Some(2_000_000), 1_000_000));
}

#[test]
fn refuses_an_unsigned_setup() {
    // The test executable itself is not signed.
    let error = verify_publisher(&std::env::current_exe().unwrap()).unwrap_err();
    assert!(error.to_string().contains("no valid signature"), "{error}");
}

/// Downloads the latest real release's setup and checks it as an update would.
/// Needs the network: `cargo test ... updater -- --ignored`.
#[test]
#[ignore]
fn downloads_and_checks_the_published_setup() {
    let profile = std::env::temp_dir().join(format!("notex-update-test-{}", std::process::id()));
    fs::create_dir_all(&profile).unwrap();
    unsafe { std::env::set_var("NOTEX_PROFILE_DIR", &profile) };
    let progress = Progress::default();
    let release = latest(&progress).unwrap();
    let asset = release.setup.expect("an x64 setup");
    let setup = download(&asset, &progress).unwrap();
    assert_eq!(fs::metadata(&setup).unwrap().len(), asset.size);
    assert_eq!(progress.done.load(Ordering::Relaxed), asset.size);
    verify_publisher(&setup).unwrap();
    // One changed byte breaks the signature.
    let mut bytes = fs::read(&setup).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    let changed = profile.join("changed.exe");
    fs::write(&changed, bytes).unwrap();
    assert!(verify_publisher(&changed).is_err());
    unsafe { std::env::remove_var("NOTEX_PROFILE_DIR") };
    let _ = fs::remove_dir_all(&profile);
}
