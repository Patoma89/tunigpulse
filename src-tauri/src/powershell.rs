use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x08000000;
const DEFAULT_POWERSHELL_TIMEOUT: Duration = Duration::from_secs(45);

/// Executes a PowerShell script silently with UTF-8 output encoding and a hard timeout.
pub fn run_powershell_with_timeout(script: &str, timeout: Duration) -> Result<String, String> {
    let wrapped = format!(
        "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8; {}",
        script
    );

    let mut child = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &wrapped,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Failed to spawn PowerShell: {}", e))?;

    // Drain stdout and stderr concurrently before polling exit status to avoid >4 KiB pipe deadlocks.
    let stdout_handle = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });
    let stderr_handle = child.stderr.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = pipe.read_to_end(&mut buf);
            buf
        })
    });

    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("Error esperando PowerShell: {}", e));
            }
        }
    };

    let Some(exit_status) = status else {
        return Err(format!(
            "PowerShell superó el tiempo límite ({}s).",
            timeout.as_secs().max(1)
        ));
    };

    let stdout_bytes = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    let stderr_bytes = stderr_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();

    let stdout = String::from_utf8_lossy(&stdout_bytes).trim().to_string();
    let stderr = String::from_utf8_lossy(&stderr_bytes).trim().to_string();

    if !exit_status.success() && stdout.is_empty() {
        return Err(format!("PowerShell failed ({}): {}", exit_status, stderr));
    }

    Ok(stdout)
}

/// Executes a PowerShell script silently with UTF-8 output encoding and the default 45s timeout.
pub fn run_powershell(script: &str) -> Result<String, String> {
    run_powershell_with_timeout(script, DEFAULT_POWERSHELL_TIMEOUT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_powershell_captures_utf8_output() {
        let out = run_powershell("Write-Output 'ok-134'").expect("ps should succeed");
        assert_eq!(out, "ok-134");
    }

    #[test]
    fn run_powershell_with_timeout_kills_hung_command() {
        let err = run_powershell_with_timeout("Start-Sleep -Seconds 5", Duration::from_millis(450))
            .expect_err("hung script should time out");
        assert!(
            err.contains("tiempo límite"),
            "unexpected timeout error: {}",
            err
        );
    }
}
