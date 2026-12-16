// @arch module local: Keep one credential per gateway, in the Keychain or a private file
//! The sign-in credential store: one entry per id base address.
//!
//! On macOS the entry lives in the login Keychain (`/usr/bin/security`, service `endo-functorial`,
//! account = the base address). Elsewhere, when the Keychain call fails, or when
//! `ENDO_CREDENTIALS_FILE` is set, it lives in a JSON file of mode 0600 in a directory of mode 0700.
//! A token never appears on a command line: the Keychain write goes through the stdin of
//! `security -i`, and the value is hex, so it needs no quoting.

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

const KEYCHAIN_SERVICE: &str = "endo-functorial";
const SECURITY: &str = "/usr/bin/security";

// @arch node: A token that never prints itself
/// A token. `Debug` never shows it, there is no `Display`, and the only way to read it is `expose`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn new(s: impl Into<String>) -> Secret {
        Secret(s.into())
    }
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub access_token: Secret,
    pub refresh_token: Secret,
    /// Unix seconds at which the access token ends.
    pub expires_at: i64,
    /// For display only.
    #[serde(default)]
    pub email: String,
}

#[derive(Default, Serialize, Deserialize)]
struct Db {
    #[serde(default)]
    entries: BTreeMap<String, Entry>,
}

// @arch node: Where credentials live
// @arch external keychain: macOS Keychain · Reached through /usr/bin/security
// @arch external credentials: Credentials file · ~/.config/endo/credentials.json, mode 0600, with a lock file beside it
#[derive(Debug, Clone)]
pub struct Store {
    file: PathBuf,
    keychain: bool,
    /// The file is in the default place, so its directory is ours to tighten.
    default_dir: bool,
}

/// `$XDG_CONFIG_HOME/endo`, else `~/.config/endo`.
fn config_dir() -> Option<PathBuf> {
    let xdg = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let base = xdg.or_else(|| {
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(|h| PathBuf::from(h).join(".config"))
    })?;
    Some(base.join("endo"))
}

impl Store {
    /// From the environment: `ENDO_CREDENTIALS_FILE` forces the file and skips the Keychain.
    pub fn from_env() -> Result<Store> {
        if let Some(p) = std::env::var_os("ENDO_CREDENTIALS_FILE").filter(|v| !v.is_empty()) {
            return Ok(Store {
                file: PathBuf::from(p),
                keychain: false,
                default_dir: false,
            });
        }
        let dir = config_dir().ok_or_else(|| {
            anyhow!("no place for the credentials: neither XDG_CONFIG_HOME nor HOME is set")
        })?;
        Ok(Store {
            file: dir.join("credentials.json"),
            keychain: cfg!(target_os = "macos"),
            default_dir: true,
        })
    }

    #[cfg(test)]
    pub fn file(path: impl Into<PathBuf>) -> Store {
        Store {
            file: path.into(),
            keychain: false,
            default_dir: false,
        }
    }

    // @arch node: Read an entry, the Keychain first
    pub fn load(&self, base: &str) -> Result<Option<Entry>> {
        if self.keychain {
            if let Some(e) = keychain_read(base) {
                return Ok(Some(e));
            }
        }
        Ok(self.read_db()?.entries.remove(base))
    }

    // @arch node: Write an entry, and remove the stale copy in the other place
    pub fn save(&self, base: &str, entry: &Entry) -> Result<()> {
        if self.keychain && keychain_write(base, entry).is_ok() {
            // An older copy in the file would be stale.
            self.delete_file_entry(base)?;
            return Ok(());
        }
        if self.keychain {
            // The Keychain did not take it. An older entry there would be read before the file.
            keychain_delete(base);
        }
        let mut db = self.read_db()?;
        db.entries.insert(base.to_string(), entry.clone());
        self.write_db(&db)
    }

    pub fn delete(&self, base: &str) -> Result<()> {
        if self.keychain {
            keychain_delete(base);
        }
        self.delete_file_entry(base)
    }

    fn delete_file_entry(&self, base: &str) -> Result<()> {
        let mut db = self.read_db()?;
        if db.entries.remove(base).is_some() {
            self.write_db(&db)?;
        }
        Ok(())
    }

    // @arch node: Read the file, refusing symbolic links and other owners
    // @arch io credentials: Reads every entry
    fn read_db(&self) -> Result<Db> {
        check_file(&self.file)?;
        let read = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&self.file)
            .and_then(|mut f| {
                let mut s = String::new();
                f.read_to_string(&mut s).map(|_| s)
            });
        match read {
            Ok(s) if s.trim().is_empty() => Ok(Db::default()),
            // Never echo credential values from malformed JSON.
            Ok(s) => serde_json::from_str(&s).map_err(|e| {
                anyhow!(
                    "invalid credentials file {} at line {}, column {}",
                    self.file.display(),
                    e.line(),
                    e.column()
                )
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Db::default()),
            Err(e) => Err(e).with_context(|| format!("read {}", self.file.display())),
        }
    }

    // @arch node: Replace the file atomically
    // @arch io credentials: Replaces the file through a temporary one
    fn write_db(&self, db: &Db) -> Result<()> {
        self.ensure_dir()?;
        check_file(&self.file)?;
        // @arch step login 115: opt the Keychain is not available
        // @arch step login 120: auth::creds -> credentials: replace the file
        // @arch step login 125: end
        let mut tmp = tempfile::NamedTempFile::new_in(self.directory())?;
        serde_json::to_writer(tmp.as_file_mut(), db)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&self.file)
            .with_context(|| format!("replace {}", self.file.display()))?;
        Ok(())
    }

    fn directory(&self) -> &Path {
        self.file
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    }

    fn ensure_dir(&self) -> Result<()> {
        check_dir(self.directory(), self.default_dir)
    }

    // @arch node: Hold an exclusive lock across "re-read, refresh, write"
    // @arch io credentials: Locks credentials.json.lock
    /// An exclusive lock around "re-read, refresh if still needed, write". Held until dropped.
    /// A lock file next to the credentials file, so every endo that shares the store shares the lock.
    pub fn lock(&self) -> Result<File> {
        self.ensure_dir()?;
        let mut name = self.file.as_os_str().to_owned();
        name.push(".lock");
        let f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(PathBuf::from(&name))
            .map_err(|e| {
                anyhow!(
                    "open the credentials lock {}: {e} (a symbolic link is refused)",
                    PathBuf::from(&name).display()
                )
            })?;
        check_owner(&f.metadata()?, &PathBuf::from(&name))?;
        f.lock().context("lock the credentials")?;
        Ok(f)
    }
}

fn uid() -> u32 {
    // SAFETY: no arguments, cannot fail.
    unsafe { libc::geteuid() }
}

fn check_owner(m: &std::fs::Metadata, path: &Path) -> Result<()> {
    if m.uid() != uid() {
        bail!(
            "{} is not owned by you. Fix its owner and mode, or set ENDO_CREDENTIALS_FILE",
            path.display()
        );
    }
    Ok(())
}

/// A credentials file, or a file next to it, must not be a symbolic link and must be ours.
fn check_file(path: &Path) -> Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => bail!("{} is a symbolic link, which endo will not follow. Remove it, or set ENDO_CREDENTIALS_FILE", path.display()),
        Ok(m) if !m.is_file() => bail!("{} must be a regular file", path.display()),
        Ok(m) => check_owner(&m, path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("look at {}", path.display())),
    }
}

// @arch node: Require a directory only this user can write
// @arch io credentials: Creates or tightens the directory
/// Create the directory (mode 0700) if it is missing. Refuse one that is not ours, or that group or others can
/// write. With `tighten`, a wider mode is cut to 0700, and a failure to do so is an error.
fn check_dir(dir: &Path, tighten: bool) -> Result<()> {
    if !dir.exists() {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .with_context(|| format!("create {}", dir.display()))?;
    }
    let m = std::fs::metadata(dir).with_context(|| format!("look at {}", dir.display()))?;
    let hint = format!("{} must be owned by you and closed to others. Fix its owner and mode, or set ENDO_CREDENTIALS_FILE", dir.display());
    if m.uid() != uid() {
        bail!("{hint}");
    }
    if tighten && m.permissions().mode() & 0o077 != 0 {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| anyhow!("{hint} ({e})"))?;
    } else if !tighten && m.permissions().mode() & 0o022 != 0 {
        bail!("{hint}");
    }
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

// @arch node: Read an entry from the Keychain
// @arch io keychain: security find-generic-password
fn keychain_read(base: &str) -> Option<Entry> {
    let out = std::process::Command::new(SECURITY)
        .args([
            "find-generic-password",
            "-s",
            KEYCHAIN_SERVICE,
            "-a",
            base,
            "-w",
        ])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let bytes = unhex(String::from_utf8(out.stdout).ok()?.trim())?;
    serde_json::from_slice(&bytes).ok()
}

// @arch node: Write an entry through stdin, then read it back
// @arch io keychain: security -i, so a token is never an argument
fn keychain_write(base: &str, entry: &Entry) -> Result<()> {
    if base
        .chars()
        .any(|c| c == '"' || c == '\\' || c.is_control() || c.is_whitespace())
    {
        bail!("the base address cannot be a Keychain account");
    }
    let value = hex(serde_json::to_string(entry)?.as_bytes());
    let mut child = std::process::Command::new(SECURITY)
        .arg("-i")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .context("run security")?;
    // @arch step login 110: auth::creds -> keychain: add-generic-password through stdin
    let cmd = format!("add-generic-password -s {KEYCHAIN_SERVICE} -a \"{base}\" -U -w {value}\n");
    child
        .stdin
        .take()
        .ok_or_else(|| anyhow!("no stdin"))?
        .write_all(cmd.as_bytes())?;
    if !child.wait()?.success() {
        bail!("security failed");
    }
    // `security -i` exits 0 when the command inside it failed, so read the entry back.
    match keychain_read(base) {
        Some(e) if &e == entry => Ok(()),
        _ => bail!("the Keychain did not keep the entry"),
    }
}

// @arch node: Remove an entry from the Keychain
// @arch io keychain: security delete-generic-password
fn keychain_delete(base: &str) {
    let _ = std::process::Command::new(SECURITY)
        .args([
            "delete-generic-password",
            "-s",
            KEYCHAIN_SERVICE,
            "-a",
            base,
        ])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(n: &str) -> Entry {
        Entry {
            access_token: Secret::new(format!("functorial_at_{n}")),
            refresh_token: Secret::new(format!("functorial_rt_{n}")),
            expires_at: 1_700_000_000,
            email: format!("{n}@example.com"),
        }
    }

    #[test]
    fn debug_never_shows_a_token() {
        let e = entry("secretvalue");
        let s = format!("{e:?} {:?}", e.access_token);
        assert!(
            !s.contains("functorial_at_") && !s.contains("functorial_rt_"),
            "{s}"
        );
        assert!(s.contains("redacted"));
    }

    #[test]
    fn file_store_modes_entries_and_atomic_write() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("sub/credentials.json");
        let s = Store::file(&path);
        assert!(s.load("https://a").unwrap().is_none());
        s.save("https://a", &entry("a")).unwrap();
        s.save("https://b", &entry("b")).unwrap();
        assert_eq!(s.load("https://a").unwrap().unwrap(), entry("a"));
        assert_eq!(s.load("https://b").unwrap().unwrap(), entry("b"));
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
        // No temp file is left behind.
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["credentials.json".to_string()], "{names:?}");
        s.delete("https://a").unwrap();
        assert!(s.load("https://a").unwrap().is_none());
        assert!(s.load("https://b").unwrap().is_some());
        // The lock file is private too, and a second lock after release works.
        drop(s.lock().unwrap());
        drop(s.lock().unwrap());
        assert_eq!(mode(&d.path().join("sub/credentials.json.lock")), 0o600);
    }

    #[test]
    fn a_writable_directory_is_refused() {
        let d = tempfile::tempdir().unwrap();
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o777)).unwrap();
        let s = Store::file(d.path().join("credentials.json"));
        let e = s.save("https://a", &entry("a")).unwrap_err().to_string();
        assert!(
            e.contains(&d.path().display().to_string()) && e.contains("ENDO_CREDENTIALS_FILE"),
            "{e}"
        );
        assert!(s.lock().is_err());
        // Group-writable is refused too, and it was not changed.
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o770)).unwrap();
        assert!(
            s.load("https://a").is_ok(),
            "reading a missing file needs no directory check"
        );
        assert!(s.save("https://a", &entry("a")).is_err());
        assert_eq!(
            std::fs::metadata(d.path()).unwrap().permissions().mode() & 0o777,
            0o770
        );
        // The default directory is tightened instead.
        let mut dflt = Store::file(d.path().join("credentials.json"));
        dflt.default_dir = true;
        dflt.save("https://a", &entry("a")).unwrap();
        assert_eq!(
            std::fs::metadata(d.path()).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    #[test]
    fn a_symlinked_credentials_file_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let target = d.path().join("elsewhere.json");
        std::fs::write(&target, "{}").unwrap();
        std::os::unix::fs::symlink(&target, d.path().join("credentials.json")).unwrap();
        let s = Store::file(d.path().join("credentials.json"));
        assert!(s
            .load("https://a")
            .unwrap_err()
            .to_string()
            .contains("symbolic link"));
        assert!(s.save("https://a", &entry("a")).is_err());
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "{}");
        // And a symlinked lock file.
        let d2 = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(d2.path().join("x"), d2.path().join("credentials.json.lock"))
            .unwrap();
        assert!(Store::file(d2.path().join("credentials.json"))
            .lock()
            .is_err());
    }

    #[test]
    fn hex_round_trips() {
        assert_eq!(unhex(&hex(b"{\"a\":1}")).unwrap(), b"{\"a\":1}");
        assert!(unhex("abc").is_none());
    }
}
