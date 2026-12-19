// SPDX-License-Identifier: LicenseRef-Proprietary

//! `uds26`: the start line, the socket mode and the token file.

use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

/// Return the permission bits of `path`.
fn mode_of(path: &std::path::Path) -> Result<u32, Box<dyn std::error::Error>> {
    let metadata = std::fs::metadata(path)?;
    Ok(metadata.permissions().mode() & 0o777)
}

#[test]
fn uds26_server_start_stderr() -> Result<(), Box<dyn std::error::Error>> {
    // Arrange
    let root = tempfile::TempDir::new()?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_anton-cu"))
        .arg("service")
        .env("ANTON_CU_DATA_DIR", root.path())
        .env("ANTON_CU_ALLOW_UNSIGNED_PEERS", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| std::io::Error::other("the child has no stderr"))?;
    let mut reader = BufReader::new(stderr);
    let mut line = String::new();

    // Act
    let read = reader.read_line(&mut line)?;
    let socket = root.path().join("runtime.sock");
    let socket_exists = socket.exists();
    let socket_mode = mode_of(&socket);
    let token = std::fs::read_to_string(root.path().join("runtime.token"));
    child.kill()?;
    child.wait()?;

    // Assert
    assert_eq!(read, 35);
    assert_eq!(line, "anton-cu runtime: listening on UDS\n");
    assert!(
        socket_exists,
        "the runtime socket exists after the start line"
    );
    assert_eq!(socket_mode?, 0o600);
    assert_eq!(token?.len(), 36);
    Ok(())
}
