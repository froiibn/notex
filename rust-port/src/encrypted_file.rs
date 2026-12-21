//! Password-protected files. The file keeps its name; its bytes are a NoteX header and
//! then the original file's bytes, encrypted with AES-256-GCM in blocks of 1 MiB.
//!
//! The password is not the key: PBKDF2-HMAC-SHA256 turns it and a random salt into a
//! 256-bit master key, which costs a guesser as much as it costs us. Every save picks a
//! new random header, and the key of the blocks is HMAC-SHA256 of that header under the
//! master key, so no block nonce is ever used twice under one key and a changed header
//! fails like a wrong password. A block's nonce is its number and whether it is the last
//! one, so blocks cannot be reordered, dropped or cut off without the tag failing.
//!
//! Layout of the 64-byte header (integers little-endian):
//! `NOTEXENC` | version 1 | KDF 1 = PBKDF2-HMAC-SHA256 | 0 0 | iterations u32 |
//! block size u32 | salt 16 | file nonce 28. Each block is its ciphertext and a 16-byte tag.

use std::io::{self, Read, Seek, SeekFrom, Write};
use std::ptr::null_mut;

use windows_sys::Win32::Security::Cryptography::{
    BCRYPT_AES_GCM_ALG_HANDLE, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO,
    BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION, BCRYPT_HMAC_SHA256_ALG_HANDLE,
    BCRYPT_KEY_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptDecrypt, BCryptDeriveKeyPBKDF2,
    BCryptDestroyKey, BCryptEncrypt, BCryptGenRandom, BCryptGenerateSymmetricKey, BCryptHash,
};

pub(crate) const MAGIC: &[u8; 8] = b"NOTEXENC";
pub(crate) const HEADER: usize = 64;
const VERSION: u8 = 1;
const KDF_PBKDF2_SHA256: u8 = 1;
/// OWASP's 2023 figure for PBKDF2-HMAC-SHA256.
const ITERATIONS: u32 = 600_000;
const MIN_ITERATIONS: u32 = 10_000;
const MAX_ITERATIONS: u32 = 100_000_000;
const BLOCK: usize = 1 << 20;
const TAG: usize = 16;
const STATUS_AUTH_TAG_MISMATCH: i32 = 0xC000_A002_u32 as i32;

/// The password did not open the file: it is wrong, or the header was changed.
#[derive(Debug)]
struct WrongPassword;

impl std::fmt::Display for WrongPassword {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("The password is not correct.")
    }
}

impl std::error::Error for WrongPassword {}

pub(crate) fn is_wrong_password(error: &io::Error) -> bool {
    error.get_ref().is_some_and(|inner| inner.is::<WrongPassword>())
}

fn damaged() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "The protected file is damaged or incomplete.",
    )
}

fn checked(status: i32) -> io::Result<()> {
    if status < 0 {
        Err(io::Error::other(format!(
            "Windows cryptography failed (0x{:08x})",
            status as u32
        )))
    } else {
        Ok(())
    }
}

fn random<const N: usize>() -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    checked(unsafe {
        BCryptGenRandom(null_mut(), bytes.as_mut_ptr(), N as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG)
    })?;
    Ok(bytes)
}

/// Key material that is wiped when it is dropped.
struct Secret([u8; 32]);

impl Drop for Secret {
    fn drop(&mut self) {
        for byte in &mut self.0 {
            unsafe { std::ptr::write_volatile(byte, 0) };
        }
    }
}

/// The header of a protected file.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Header([u8; HEADER]);

impl Header {
    fn new(salt: [u8; 16], iterations: u32) -> io::Result<Self> {
        let mut bytes = [0; HEADER];
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8] = VERSION;
        bytes[9] = KDF_PBKDF2_SHA256;
        bytes[12..16].copy_from_slice(&iterations.to_le_bytes());
        bytes[16..20].copy_from_slice(&(BLOCK as u32).to_le_bytes());
        bytes[20..36].copy_from_slice(&salt);
        bytes[36..].copy_from_slice(&random::<28>()?);
        Ok(Self(bytes))
    }

    /// Reads a header from the start of `input`: None when it is not a protected file.
    pub(crate) fn read(mut input: impl Read) -> io::Result<Option<Self>> {
        let mut bytes = [0; HEADER];
        let mut filled = 0;
        while filled < HEADER {
            match input.read(&mut bytes[filled..]) {
                Ok(0) => break,
                Ok(read) => filled += read,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        if filled < MAGIC.len() || bytes[..8] != MAGIC[..] {
            return Ok(None);
        }
        if filled < HEADER || bytes[8] != VERSION || bytes[9] != KDF_PBKDF2_SHA256 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "This protected file was made by a newer NoteX or is damaged.",
            ));
        }
        let header = Self(bytes);
        if bytes[10..12] != [0, 0]
            || !(MIN_ITERATIONS..=MAX_ITERATIONS).contains(&header.iterations())
            || u32::from_le_bytes(bytes[16..20].try_into().unwrap()) != BLOCK as u32
        {
            return Err(damaged());
        }
        Ok(Some(header))
    }

    fn iterations(&self) -> u32 {
        u32::from_le_bytes(self.0[12..16].try_into().unwrap())
    }

    fn salt(&self) -> [u8; 16] {
        self.0[20..36].try_into().unwrap()
    }
}

/// Whether `path` starts like a protected file.
pub(crate) fn is_protected(path: &std::path::Path) -> bool {
    let mut magic = [0; MAGIC.len()];
    std::fs::File::open(path).and_then(|mut file| file.read_exact(&mut magic)).is_ok()
        && &magic == MAGIC
}

/// The master key of a password: what an open protected document keeps instead of the
/// password, so that saving it again needs no prompt.
pub(crate) struct Key {
    master: Secret,
    salt: [u8; 16],
    iterations: u32,
}

impl Clone for Key {
    fn clone(&self) -> Self {
        Self { master: Secret(self.master.0), salt: self.salt, iterations: self.iterations }
    }
}

impl Key {
    /// A key for a new password, with a new salt.
    pub(crate) fn new(password: &str) -> io::Result<Self> {
        Self::derive(password, random()?, ITERATIONS)
    }

    /// The key that `password` gives for the file with `header`.
    pub(crate) fn for_header(password: &str, header: &Header) -> io::Result<Self> {
        Self::derive(password, header.salt(), header.iterations())
    }

    /// Whether this key was derived for the file with `header`, so that it opens it
    /// without the password if the password was right.
    pub(crate) fn fits(&self, header: &Header) -> bool {
        self.salt == header.salt() && self.iterations == header.iterations()
    }

    fn derive(password: &str, salt: [u8; 16], iterations: u32) -> io::Result<Self> {
        let mut master = Secret([0; 32]);
        checked(unsafe {
            BCryptDeriveKeyPBKDF2(
                BCRYPT_HMAC_SHA256_ALG_HANDLE,
                password.as_ptr(),
                password.len() as u32,
                salt.as_ptr(),
                salt.len() as u32,
                u64::from(iterations),
                master.0.as_mut_ptr(),
                32,
                0,
            )
        })?;
        Ok(Self { master, salt, iterations })
    }

    fn block_key(&self, header: &Header) -> io::Result<BlockKey> {
        let mut secret = Secret([0; 32]);
        checked(unsafe {
            BCryptHash(
                BCRYPT_HMAC_SHA256_ALG_HANDLE,
                self.master.0.as_ptr(),
                32,
                header.0.as_ptr(),
                HEADER as u32,
                secret.0.as_mut_ptr(),
                32,
            )
        })?;
        let mut handle = null_mut();
        checked(unsafe {
            BCryptGenerateSymmetricKey(
                BCRYPT_AES_GCM_ALG_HANDLE,
                &mut handle,
                null_mut(),
                0,
                secret.0.as_ptr(),
                32,
                0,
            )
        })?;
        Ok(BlockKey(handle))
    }
}

struct BlockKey(BCRYPT_KEY_HANDLE);

impl Drop for BlockKey {
    fn drop(&mut self) {
        unsafe { BCryptDestroyKey(self.0) };
    }
}

impl BlockKey {
    fn mode(nonce: &mut [u8; 12], tag: &mut [u8; TAG], index: u64, last: bool) -> BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
        nonce[..8].copy_from_slice(&index.to_be_bytes());
        nonce[8..11].fill(0);
        nonce[11] = u8::from(last);
        BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
            pbNonce: nonce.as_mut_ptr(),
            cbNonce: 12,
            pbTag: tag.as_mut_ptr(),
            cbTag: TAG as u32,
            ..Default::default()
        }
    }

    /// Encrypts `plain` into `output` and appends the tag.
    fn seal(&self, index: u64, last: bool, plain: &[u8], output: &mut Vec<u8>) -> io::Result<()> {
        let (mut nonce, mut tag) = ([0; 12], [0; TAG]);
        let mode = Self::mode(&mut nonce, &mut tag, index, last);
        let start = output.len();
        output.resize(start + plain.len(), 0);
        let mut written = 0;
        checked(unsafe {
            BCryptEncrypt(
                self.0,
                plain.as_ptr(),
                plain.len() as u32,
                (&raw const mode).cast(),
                null_mut(),
                0,
                output[start..].as_mut_ptr(),
                plain.len() as u32,
                &mut written,
                0,
            )
        })?;
        output.extend_from_slice(&tag);
        Ok(())
    }

    /// Decrypts a block with its tag into `output`.
    fn open(&self, index: u64, last: bool, sealed: &[u8], output: &mut Vec<u8>) -> io::Result<()> {
        let (cipher, stored) = sealed.split_at(sealed.len() - TAG);
        let (mut nonce, mut tag) = ([0; 12], [0; TAG]);
        tag.copy_from_slice(stored);
        let mode = Self::mode(&mut nonce, &mut tag, index, last);
        output.clear();
        output.resize(cipher.len(), 0);
        let mut written = 0;
        let status = unsafe {
            BCryptDecrypt(
                self.0,
                cipher.as_ptr(),
                cipher.len() as u32,
                (&raw const mode).cast(),
                null_mut(),
                0,
                output.as_mut_ptr(),
                cipher.len() as u32,
                &mut written,
                0,
            )
        };
        if status == STATUS_AUTH_TAG_MISMATCH {
            output.clear();
            // The first block fails for a wrong password; a later one only for damage.
            return Err(if index == 0 {
                io::Error::new(io::ErrorKind::InvalidData, WrongPassword)
            } else {
                damaged()
            });
        }
        checked(status)
    }
}

/// Encrypts what is written to it. Call `finish`: without it the file has no last
/// block and does not open.
pub(crate) struct Writer<W: Write> {
    inner: W,
    key: BlockKey,
    pending: Plain,
    sealed: Vec<u8>,
    index: u64,
}

impl<W: Write> Writer<W> {
    pub(crate) fn new(mut inner: W, key: &Key) -> io::Result<Self> {
        let header = Header::new(key.salt, key.iterations)?;
        inner.write_all(&header.0)?;
        Ok(Self {
            inner,
            key: key.block_key(&header)?,
            pending: Plain(Vec::with_capacity(BLOCK * 2)),
            sealed: Vec::with_capacity(BLOCK + TAG),
            index: 0,
        })
    }

    fn seal(&mut self, length: usize, last: bool) -> io::Result<()> {
        self.sealed.clear();
        self.key.seal(self.index, last, &self.pending[..length], &mut self.sealed)?;
        self.inner.write_all(&self.sealed)?;
        self.pending.drain(..length);
        self.index += 1;
        Ok(())
    }

    pub(crate) fn finish(mut self) -> io::Result<W> {
        self.seal(self.pending.len(), true)?;
        self.inner.flush()?;
        Ok(self.inner)
    }
}

impl<W: Write> Write for Writer<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(bytes);
        // Keep the last block back until `finish` knows that it is the last.
        while self.pending.len() > BLOCK {
            self.seal(BLOCK, false)?;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// Plain bytes that are wiped when they are dropped.
struct Plain(Vec<u8>);

impl Drop for Plain {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}

impl std::ops::Deref for Plain {
    type Target = Vec<u8>;
    fn deref(&self) -> &Vec<u8> {
        &self.0
    }
}

impl std::ops::DerefMut for Plain {
    fn deref_mut(&mut self) -> &mut Vec<u8> {
        &mut self.0
    }
}

fn wipe(bytes: &mut Vec<u8>) {
    let capacity = bytes.capacity();
    bytes.clear();
    let spare = bytes.spare_capacity_mut();
    for byte in &mut spare[..capacity] {
        unsafe { std::ptr::write_volatile(byte.as_mut_ptr(), 0) };
    }
}

/// Decrypts a protected file after its header. Each block is checked before any of it
/// is returned.
pub(crate) struct Reader<R: Read> {
    inner: R,
    key: BlockKey,
    blocks: u64,
    last_sealed: usize,
    length: u64,
    index: u64,
    sealed: Vec<u8>,
    plain: Plain,
    position: usize,
}

impl<R: Read> Reader<R> {
    /// `inner` is just past `header`, and the file is `file_length` bytes long.
    pub(crate) fn new(inner: R, key: &Key, header: &Header, file_length: u64) -> io::Result<Self> {
        let body = file_length.checked_sub(HEADER as u64).ok_or_else(damaged)?;
        let whole = (BLOCK + TAG) as u64;
        let (blocks, last_sealed) = match body % whole {
            0 if body == 0 => return Err(damaged()),
            0 => (body / whole, BLOCK + TAG),
            rest if rest < TAG as u64 => return Err(damaged()),
            rest => (body / whole + 1, rest as usize),
        };
        Ok(Self {
            inner,
            key: key.block_key(header)?,
            blocks,
            last_sealed,
            length: (blocks - 1) * BLOCK as u64 + (last_sealed - TAG) as u64,
            index: 0,
            sealed: Vec::with_capacity(BLOCK + TAG),
            plain: Plain(Vec::with_capacity(BLOCK)),
            position: 0,
        })
    }

    /// The length of the original file.
    pub(crate) fn len(&self) -> u64 {
        self.length
    }

    pub(crate) fn get_ref(&self) -> &R {
        &self.inner
    }

    /// Opens the first block now, so that a wrong password is known before anything else.
    pub(crate) fn check(&mut self) -> io::Result<()> {
        if self.index == 0 {
            self.next_block()?;
        }
        Ok(())
    }

    fn next_block(&mut self) -> io::Result<bool> {
        if self.index == self.blocks {
            return Ok(false);
        }
        let last = self.index + 1 == self.blocks;
        let size = if last { self.last_sealed } else { BLOCK + TAG };
        self.sealed.resize(size, 0);
        self.inner.read_exact(&mut self.sealed).map_err(|error| {
            if error.kind() == io::ErrorKind::UnexpectedEof { damaged() } else { error }
        })?;
        self.key.open(self.index, last, &self.sealed, &mut self.plain)?;
        self.index += 1;
        self.position = 0;
        Ok(true)
    }
}

impl<R: Read> Read for Reader<R> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        while self.position == self.plain.len() {
            if !self.next_block()? {
                return Ok(0);
            }
        }
        let count = output.len().min(self.plain.len() - self.position);
        output[..count].copy_from_slice(&self.plain[self.position..self.position + count]);
        self.position += count;
        Ok(count)
    }
}

/// Only back to the start, which is what the readers that look ahead need.
impl<R: Read + Seek> Seek for Reader<R> {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        if position != SeekFrom::Start(0) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "A protected file is read from its start",
            ));
        }
        self.inner.seek(SeekFrom::Start(HEADER as u64))?;
        self.index = 0;
        wipe(&mut self.plain);
        self.position = 0;
        Ok(0)
    }
}

/// Opens a protected file with `key` and checks the first block.
pub(crate) fn open_file(
    path: &std::path::Path,
    key: &Key,
) -> io::Result<Reader<std::fs::File>> {
    let mut file = std::fs::File::open(path)?;
    let length = file.metadata()?.len();
    let header = Header::read(&mut file)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "The file is not protected."))?;
    if !key.fits(&header) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, WrongPassword));
    }
    let mut reader = Reader::new(file, key, &header, length)?;
    reader.check()?;
    Ok(reader)
}

/// The header of the protected file at `path`, None when the file is not protected.
pub(crate) fn header_of(path: &std::path::Path) -> io::Result<Option<Header>> {
    Header::read(std::fs::File::open(path)?)
}

/// Encrypts `bytes` whole, for tests and small data.
#[cfg(test)]
pub(crate) fn seal(bytes: &[u8], key: &Key) -> io::Result<Vec<u8>> {
    let mut writer = Writer::new(Vec::new(), key)?;
    writer.write_all(bytes)?;
    writer.finish()
}

#[cfg(test)]
pub(crate) fn unseal(bytes: &[u8], key: &Key) -> io::Result<Vec<u8>> {
    let header = Header::read(bytes)?.ok_or_else(damaged)?;
    let mut reader = Reader::new(&bytes[HEADER..], key, &header, bytes.len() as u64)?;
    let mut plain = Vec::new();
    reader.read_to_end(&mut plain)?;
    Ok(plain)
}

#[cfg(test)]
#[path = "../tests/encrypted_file_tests.rs"]
mod tests;
