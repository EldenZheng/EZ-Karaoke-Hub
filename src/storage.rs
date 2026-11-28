use std::{fs::{self, File}, io::Write, path::Path};

/// Acknowledged changes survive a restart. Never truncate the previous state.
pub fn save(path: &Path, value: &serde_json::Value) -> std::io::Result<()> {
    let temp = path.with_extension("pending");
    let mut file = File::create(&temp)?;
    file.write_all(serde_json::to_string(value)?.as_bytes())?;
    file.sync_all()?;
    drop(file);
    #[cfg(windows)] {
        use std::os::windows::ffi::OsStrExt;
        #[link(name="kernel32")]
        extern "system" { fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32; }
        let from: Vec<u16> = temp.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 1 | 8) } == 0 { return Err(std::io::Error::last_os_error()); }
        Ok(())
    }
    #[cfg(not(windows))] { fs::rename(&temp, path)?; File::open(path.parent().unwrap())?.sync_all() }
}

pub fn load(path: &Path) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(serde_json::from_str(&s)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(serde_json::json!({})),
        Err(e) => Err(e.into()),
    }
}
