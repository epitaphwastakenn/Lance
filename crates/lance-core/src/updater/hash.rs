use anyhow::{Result, anyhow, bail};
use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Security::Cryptography::{BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptCreateHash, BCryptDestroyHash, BCryptFinishHash, BCryptGenRandom, BCryptHashData};

pub struct Sha256 {
    handle: BCRYPT_HASH_HANDLE,
}

unsafe impl Send for Sha256 {}

impl Sha256 {
    pub fn new() -> Result<Self> {
        let mut handle = BCRYPT_HASH_HANDLE::default();
        let status = unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut handle, None, None, 0) };
        if status.is_err() || handle.is_invalid() {
            bail!("BCryptCreateHash failed: {:#x}", status.0);
        }
        Ok(Self { handle })
    }

    pub fn update(&mut self, data: &[u8]) -> Result<()> {
        for block in data.chunks(1 << 30) {
            let status = unsafe { BCryptHashData(self.handle, block, 0) };
            if status.is_err() {
                bail!("BCryptHashData failed: {:#x}", status.0);
            }
        }
        Ok(())
    }

    pub fn finish(self) -> Result<[u8; 32]> {
        let mut out = [0u8; 32];
        let status = unsafe { BCryptFinishHash(self.handle, &mut out, 0) };
        if status.is_err() {
            bail!("BCryptFinishHash failed: {:#x}", status.0);
        }
        Ok(out)
    }
}

impl Drop for Sha256 {
    fn drop(&mut self) {
        unsafe {
            let _ = BCryptDestroyHash(self.handle);
        }
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256(data: &[u8]) -> Result<[u8; 32]> {
    let mut h = Sha256::new()?;
    h.update(data)?;
    h.finish()
}

pub fn sha256Hex(data: &[u8]) -> Result<String> {
    Ok(hex(&sha256(data)?))
}

pub fn sha256File(path: &Path, cancel: Option<&AtomicBool>) -> Result<String> {
    let mut file = std::fs::File::open(path).map_err(|e| anyhow!("opening {}: {e}", path.display()))?;
    let mut h = Sha256::new()?;
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if cancel.is_some_and(|c| c.load(Ordering::Acquire)) {
            bail!("cancelled");
        }
        let n = file.read(&mut buf).map_err(|e| anyhow!("reading {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n])?;
    }
    Ok(hex(&h.finish()?))
}

pub fn sameHash(a: &str, b: &str) -> bool {
    a.len() == 64 && a.eq_ignore_ascii_case(b)
}

pub fn randomBytes(out: &mut [u8]) {
    let status = unsafe { BCryptGenRandom(None, out, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    if status.is_err() {
        let seed = crate::util::tsc() ^ ((std::process::id() as u64) << 32);
        for (i, b) in out.iter_mut().enumerate() {
            *b = (seed.rotate_left((i % 64) as u32) >> 3) as u8 ^ i as u8;
        }
    }
}

pub fn randomId() -> String {
    let mut b = [0u8; 8];
    randomBytes(&mut b);
    hex(&b)
}

pub fn randomUnit() -> f64 {
    let mut b = [0u8; 8];
    randomBytes(&mut b);
    (u64::from_le_bytes(b) >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knownDigests() {
        assert_eq!(sha256Hex(b"").unwrap(), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256Hex(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn chunkedHashMatchesWhole() {
        let data: Vec<u8> = (0..3 * 1024 * 1024u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        let whole = sha256Hex(&data).unwrap();
        let mut h = Sha256::new().unwrap();
        for chunk in data.chunks(77_777) {
            h.update(chunk).unwrap();
        }
        assert_eq!(hex(&h.finish().unwrap()), whole);
        let dir = crate::util::testDir("updater-hash");
        let path = dir.join("blob.bin");
        std::fs::write(&path, &data).unwrap();
        assert_eq!(sha256File(&path, None).unwrap(), whole);
        assert!(sameHash(&whole.to_uppercase(), &whole));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn randomIdsDiffer() {
        let a = randomId();
        let b = randomId();
        assert_eq!(a.len(), 16);
        assert_ne!(a, b);
        let u = randomUnit();
        assert!((0.0..1.0).contains(&u));
    }
}
