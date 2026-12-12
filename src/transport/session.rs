//! Session discovery is scoped to the signed-in user. An unlocked descriptor
//! left by a crashed process never authorizes sending a request to a reused port.

use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use directories::BaseDirs;
use fs2::FileExt;
use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;

pub(super) fn validate(name: &str) -> Result<()> {
    ensure!(
        (1..=48).contains(&name.len())
            && name.as_bytes()[0].is_ascii_alphanumeric()
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')),
        "Invalid viewer session name"
    );
    Ok(())
}

fn path(name: &str) -> Result<PathBuf> {
    validate(name)?;
    let dirs = BaseDirs::new().context("No local user data directory")?;
    let root = dirs
        .data_local_dir()
        .join("Kiku-Model-Viewer")
        .join("sessions");
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(&root)?;
    let metadata = fs::symlink_metadata(&root)?;
    ensure!(metadata.is_dir(), "Invalid session directory");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            metadata.permissions().mode() & 0o077 == 0,
            "Session directory must be private"
        );
    }
    Ok(root.join(format!("viewer-{name}.session")))
}

#[cfg(windows)]
fn protect(bytes: &[u8], decrypt: bool) -> Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into()?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // Both calls only read input. DPAPI allocates the result with LocalAlloc.
    // No machine-wide flag, interactive prompt or plaintext fallback.
    unsafe {
        let flags = CRYPTPROTECT_UI_FORBIDDEN;
        let ok = if decrypt {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                flags,
                &mut output,
            )
        } else {
            CryptProtectData(&input, null(), null(), null(), null(), flags, &mut output)
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error())
                .context("Windows session protection failed");
        }
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}

#[cfg(not(windows))]
fn protect(bytes: &[u8], _: bool) -> Result<Vec<u8>> {
    Ok(bytes.to_vec()) // Private user directory (0700) and descriptor (0600).
}

#[derive(Serialize, Deserialize)]
pub(super) struct Endpoint {
    session: String,
    pub pid: u32,
    pub port: u16,
    pub key: String,
}

impl Endpoint {
    pub fn new(name: &str, port: u16) -> Result<Self> {
        let mut secret = [0u8; 32];
        OsRng
            .try_fill_bytes(&mut secret)
            .context("OS random source unavailable")?;
        Ok(Self {
            session: name.to_owned(),
            pid: std::process::id(),
            port,
            key: URL_SAFE_NO_PAD.encode(secret),
        })
    }

    pub fn read(name: &str) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path(name)?)
            .with_context(|| format!("No active viewer '{name}'. Start a model first"))?;
        // The live publisher holds a shared lock on this exact file.
        match FileExt::try_lock_exclusive(&file) {
            Ok(()) => bail!("Viewer '{name}' is offline"),
            Err(e) if e.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {}
            Err(e) => return Err(e.into()),
        }
        let mut bytes = Vec::new();
        file.take(8193).read_to_end(&mut bytes)?;
        ensure!(
            !bytes.is_empty() && bytes.len() <= 8192,
            "Invalid viewer descriptor"
        );
        let entry: Self = serde_json::from_slice(&protect(&bytes, true)?)
            .map_err(|_| anyhow::anyhow!("Invalid viewer descriptor"))?;
        ensure!(
            entry.session == name
                && entry.pid > 0
                && entry.port > 0
                && URL_SAFE_NO_PAD
                    .decode(&entry.key)
                    .is_ok_and(|key| key.len() == 32),
            "Invalid viewer session identity"
        );
        Ok(entry)
    }
}

pub(super) struct Lease {
    path: PathBuf,
    // Ownership serializes publication/cleanup. Liveness belongs to the descriptor.
    _owner: File,
    _descriptor: File,
}

impl Lease {
    pub fn publish(endpoint: &Endpoint) -> Result<Self> {
        let path = path(&endpoint.session)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let owner = options
            .create(true)
            .truncate(false)
            .open(path.with_extension("lock"))?;
        FileExt::try_lock_exclusive(&owner).context("A viewer already owns this session")?;
        let bytes = protect(&serde_json::to_vec(endpoint)?, false)?;
        if path.try_exists()? {
            fs::remove_file(&path)?; // Only the owner can replace a stale descriptor.
        }
        let mut descriptor = options.create_new(true).open(&path)?;
        descriptor.write_all(&bytes)?;
        FileExt::try_lock_shared(&descriptor)?;
        Ok(Self {
            path,
            _owner: owner,
            _descriptor: descriptor,
        })
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        // The empty .lock file is stable so competing launches lock the same inode.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_escape_the_session_directory() {
        for invalid in [
            "",
            "-a",
            "../other",
            "x/y",
            "a:b",
            "path\\name",
            "a b",
            &"a".repeat(49),
        ] {
            assert!(validate(invalid).is_err());
        }
        for valid in ["default", "A_2-3", "7"] {
            validate(valid).unwrap();
        }
    }

    #[test]
    fn session_secrets_are_independent() {
        let a = Endpoint::new("one", 1).unwrap();
        let b = Endpoint::new("one", 1).unwrap();
        assert!(a.key != b.key);
        assert_eq!(URL_SAFE_NO_PAD.decode(a.key).unwrap().len(), 32);
    }
}
