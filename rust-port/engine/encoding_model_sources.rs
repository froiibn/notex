use std::{fs, path::Path};

// The Rust tables are generated once from the original data. Routine builds
// verify the complete algorithm/data source set and need no generator runtime.
pub fn verify(repository: &Path, manifest: &Path) {
    let fingerprints = manifest.join("engine/encoding_model_sources.txt");
    println!("cargo:rerun-if-changed={}", fingerprints.display());
    println!(
        "cargo:rerun-if-changed={}",
        manifest.join("src/encoding_model_data.rs").display()
    );
    for entry in fs::read_to_string(fingerprints)
        .expect("read encoding source manifest")
        .lines()
    {
        let (relative, expected) = entry.rsplit_once(' ').expect("encoding fingerprint entry");
        let path = match relative.strip_prefix("rust-port/") {
            Some(local) => manifest.join(local),
            None => repository.join(relative),
        };
        println!("cargo:rerun-if-changed={}", path.display());
        let bytes = fs::read(path).expect("read original encoding source");
        let normalized = bytes
            .split(|&byte| byte == b'\n')
            .map(|line| line.strip_suffix(b"\r").unwrap_or(line))
            .collect::<Vec<_>>()
            .join(&b'\n');
        let fingerprint = normalized
            .iter()
            .fold(0xcbf29ce484222325_u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
            });
        assert_eq!(
            fingerprint,
            u64::from_str_radix(expected, 16).expect("encoding fingerprint"),
            "review changed encoding model/algorithm source {relative}"
        );
    }
}
