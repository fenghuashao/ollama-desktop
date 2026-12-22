use std::process::{Command, Stdio};

use crate::error::CoreError;

/// Returns true when an `ollama` process is currently running.
pub fn check_process() -> bool {
    #[cfg(target_os = "windows")]
    {
        let out = Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq ollama.exe", "/NH"])
            .output();
        return out
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .to_lowercase()
                    .contains("ollama.exe")
            })
            .unwrap_or(false);
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new("pgrep")
            .args(["-x", "ollama"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

/// Spawns `ollama serve` detached from the current process.
pub fn start_service() -> Result<(), CoreError> {
    let mut cmd = Command::new("ollama");
    cmd.arg("serve")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let child = cmd.spawn().map_err(CoreError::Io)?;
    // Detach: the child keeps running after this process exits.
    drop(child);
    Ok(())
}

/// Stops the running `ollama` process.
pub fn stop_service() -> Result<(), CoreError> {
    #[cfg(target_os = "windows")]
    {
        let status = Command::new("taskkill")
            .args(["/IM", "ollama.exe", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(CoreError::Io)?;
        if !status.success() {
            return Err(CoreError::InvalidInput(
                "no running ollama.exe process found".into(),
            ));
        }
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let status = Command::new("pkill")
            .arg("ollama")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(CoreError::Io)?;
        if !status.success() {
            return Err(CoreError::InvalidInput(
                "no running ollama process found".into(),
            ));
        }
        Ok(())
    }
}

/// Parses the version from `ollama --version`.
pub fn cli_version() -> Option<String> {
    let out = Command::new("ollama").arg("--version").output().ok()?;
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    for token in text.split_whitespace() {
        let t = token.trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
        let parts: Vec<&str> = t.split('.').collect();
        if parts.len() >= 2
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        {
            return Some(t.to_string());
        }
    }
    None
}
