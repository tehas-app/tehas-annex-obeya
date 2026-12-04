//! Industry's keys as Obeya meets them: their names, the rules a key must
//! meet, a key's file, the scrub that keeps them from a child process, and the
//! compare that says nothing of them.

/// The variable that holds industry's key for Obeya, its annex key
/// (tehas-industry #2263). Read from the environment only, never from a
/// file or a command line.
pub const OBEYA_KEY: &str = "INDUSTRY_ANNEX_OBEYA_KEY";

/// The gateway key Obeya uses: the millwright's, as the wizard does.
pub const GATEWAY_KEY_FILE: &str = "INDUSTRY_GATEWAY_KEY_MILLWRIGHT";

/// The shortest key industry writes.
pub const KEY_MIN: usize = 32;

/// `cmd` without any of industry's keys in its environment.
pub fn scrubbed(cmd: &mut std::process::Command) -> &mut std::process::Command {
    for (name, _) in std::env::vars_os() {
        let Some(name) = name.to_str() else { continue };
        if name.starts_with("INDUSTRY_") && name.contains("KEY") {
            cmd.env_remove(name);
        }
    }
    cmd.env_remove(OBEYA_KEY)
}

/// Industry's key for Obeya, from the environment only, as industry gives
/// it: never a file or an argument. One word of `KEY_MIN` characters or
/// more; the error names the variable, never what is in it.
pub fn obeya_key() -> Result<String, String> {
    match std::env::var(OBEYA_KEY).map(|k| k.trim().to_owned()) {
        Ok(k) if k.chars().count() >= KEY_MIN && !k.contains(char::is_whitespace) => Ok(k),
        Ok(k) if !k.is_empty() => Err(format!(
            "{OBEYA_KEY} is not one word of {KEY_MIN} characters or more"
        )),
        _ => Err(format!("{OBEYA_KEY} is not set")),
    }
}

/// A key's file a service reads through its group: mode 600, or 640 and
/// root's, and not empty. The error names the file, never what is in it.
pub fn group_secret(path: &std::path::Path) -> Result<String, String> {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let at = path.display();
    let meta = std::fs::metadata(path).map_err(|e| format!("{at}: {e}"))?;
    let (mode, uid) = (meta.permissions().mode(), meta.uid());
    if !(mode & 0o077 == 0 || (uid == 0 && mode & 0o037 == 0)) {
        return Err(format!(
            "{at}: a secret's file must be mode 600, or 640 and root's"
        ));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{at}: {e}"))?;
    let value = text.trim();
    if value.is_empty() {
        return Err(format!("{at}: empty"));
    }
    Ok(value.to_owned())
}

/// Whether two secrets are equal, in a time that says neither where they
/// differ nor how long either is: their hashes are compared, every byte.
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    let (a, b) = (obeya_core::digest::sha256(a), obeya_core::digest::sha256(b));
    let diff = a.iter().zip(&b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
    std::hint::black_box(diff) == 0
}
