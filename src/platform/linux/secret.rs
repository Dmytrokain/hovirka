//! Passwords in the Secret Service, through the `secret-tool` program.

use std::io::{ErrorKind, Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::APP;
use crate::tr::{fill, tr};

/// Long enough to type the password that unlocks the keyring.
const LIMIT: Duration = Duration::from_secs(30);

pub fn secret(name: &str) -> Option<String> {
    let (ok, out, _) = secret_tool(&["lookup"], name, "").ok()?;
    ok.then(|| String::from_utf8(out).ok()).flatten()
}

pub fn set_secret(name: &str, value: Option<&str>) -> Result<(), String> {
    let Some(value) = value else {
        let (ok, _, complaint) = secret_tool(&["clear"], name, "")?;
        // Some versions fail without a word when there was nothing to remove.
        return if ok || complaint.is_empty() { Ok(()) } else { Err(fill("Couldn't remove the key: {error}", &[("error", &complaint)])) };
    };
    let label = format!("--label={APP}: {name}");
    // The value goes through standard input, as everyone on the computer can read the arguments.
    let (ok, _, complaint) = secret_tool(&["store", &label], name, value)?;
    if ok { Ok(()) } else { Err(fill("Couldn't save the key: {error}", &[("error", &complaint)])) }
}

/// Runs it for the entry of that name: did it succeed, what it printed, and the first line of its complaint.
fn secret_tool(action: &[&str], name: &str, input: &str) -> Result<(bool, Vec<u8>, String), String> {
    let mut child = Command::new("secret-tool")
        .args(action)
        .args(["application", APP, "name", name])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => tr("Can't keep the key: install libsecret-tools (or libsecret)").into(),
            _ => fill("Can't run secret-tool: {error}", &[("error", &e.to_string())]),
        })?;
    // Closed right after, which tells it that the value has ended. If it's gone already, its exit says why.
    _ = child.stdin.take().map(|mut s| s.write_all(input.as_bytes()));
    let end = Instant::now() + LIMIT;
    // What it prints is far smaller than a pipe holds, so it can be read after the end.
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(10)),
            result => {
                _ = child.kill();
                _ = child.wait();
                return Err(match result {
                    Err(e) => fill("Can't run secret-tool: {error}", &[("error", &e.to_string())]),
                    Ok(_) => tr("The keyring didn't answer. Is it locked?").into(),
                });
            }
        }
    };
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    child.stdout.take().map(|mut s| s.read_to_end(&mut out)).transpose().map_err(|e| fill("Can't read from secret-tool: {error}", &[("error", &e.to_string())]))?;
    _ = child.stderr.take().map(|mut s| s.read_to_end(&mut errors));
    let complaint = String::from_utf8_lossy(&errors).lines().next().unwrap_or("").chars().take(80).collect();
    Ok((status.success(), out, complaint))
}
