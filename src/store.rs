use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

fn path(name: &str) -> io::Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or(io::ErrorKind::NotFound)?;
    Ok(PathBuf::from(home)
        .join("Library/Application Support/phone-trackpad")
        .join(name))
}

fn write(name: &str, content: &str) -> io::Result<()> {
    let path = path(name)?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    // The mode above only applies to a new file.
    file.set_permissions(Permissions::from_mode(0o600))?;
    file.write_all(content.as_bytes())
}

pub fn load_token() -> io::Result<String> {
    match fs::read_to_string(path("token")?) {
        Ok(token) if token.len() == 32 => Ok(token),
        _ => new_token(),
    }
}

pub fn new_token() -> io::Result<String> {
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    write("token", &token)?;
    Ok(token)
}

/// The networks the user allowed, one signature per line.
pub fn networks() -> Vec<String> {
    let saved = path("networks").and_then(fs::read_to_string);
    saved
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

pub fn allow_network(signature: &str) -> io::Result<()> {
    let mut networks = networks();
    if !networks.iter().any(|known| known == signature) {
        networks.push(signature.to_owned());
    }
    write("networks", &networks.join("\n"))
}
