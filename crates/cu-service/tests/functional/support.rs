// SPDX-License-Identifier: LicenseRef-Proprietary

//! Shared helpers for the service functional tests.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::process::{Child, ChildStderr, Command, Stdio};

use cu_core::uds::frame::FrameCodec;
use serde_json::{Value, json};

/// The protocol name of the version-1 wire.
pub const PROTOCOL: &str = "ANTON-CU-UDS-1";

/// The developer unsigned-peer override variable (DEC-6).
pub const UNSIGNED_OVERRIDE_ENV: &str = "ANTON_CU_ALLOW_UNSIGNED_PEERS";

/// A real service process on a temporary state root.
pub struct Service {
    child: Child,
    root: tempfile::TempDir,
    stderr: BufReader<ChildStderr>,
}

impl Service {
    /// Spawn `anton-cu service` with the dev unsigned override and wait for its start line.
    pub fn start() -> Result<Self, Box<dyn std::error::Error>> {
        Self::start_with_unsigned_override(true)
    }

    /// Spawn `anton-cu service` without the dev unsigned override.
    pub fn start_rejecting_unsigned() -> Result<Self, Box<dyn std::error::Error>> {
        Self::start_with_unsigned_override(false)
    }

    fn start_with_unsigned_override(allow: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let root = tempfile::TempDir::new()?;
        let override_value = if allow { "1" } else { "0" };
        let mut child = Command::new(env!("CARGO_BIN_EXE_anton-cu"))
            .arg("service")
            .env("ANTON_CU_DATA_DIR", root.path())
            .env(UNSIGNED_OVERRIDE_ENV, override_value)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| io::Error::other("the child has no stderr"))?;
        let mut reader = BufReader::new(stderr);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line != "anton-cu runtime: listening on UDS\n" {
            return Err(io::Error::other(format!("unexpected start line: {line:?}")).into());
        }
        Ok(Self {
            child,
            root,
            stderr: reader,
        })
    }

    /// Read the next stderr log line from the service.
    pub fn read_stderr_line(&mut self) -> Result<String, Box<dyn std::error::Error>> {
        let mut line = String::new();
        self.stderr.read_line(&mut line)?;
        Ok(line)
    }

    /// Return the runtime socket path.
    pub fn socket(&self) -> std::path::PathBuf {
        self.root.path().join("runtime.sock")
    }

    /// Return the runtime token text.
    pub fn token(&self) -> Result<String, Box<dyn std::error::Error>> {
        Ok(std::fs::read_to_string(
            self.root.path().join("runtime.token"),
        )?)
    }

    /// Return the distinct approval secret path.
    pub fn approval_path(&self) -> std::path::PathBuf {
        self.root.path().join("runtime.approval")
    }

    /// Return the distinct approval secret text.
    pub fn approval(&self) -> Result<String, Box<dyn std::error::Error>> {
        Ok(std::fs::read_to_string(self.approval_path())?)
    }

    /// Connect one client to the runtime socket.
    pub fn connect(&self) -> Result<UnixStream, Box<dyn std::error::Error>> {
        Ok(UnixStream::connect(self.socket())?)
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Send one JSON body as a length-prefixed frame.
pub fn send_value(
    stream: &mut UnixStream,
    value: &Value,
) -> Result<(), Box<dyn std::error::Error>> {
    let body = serde_json::to_vec(value)?;
    let frame = FrameCodec::encode(&body)?;
    stream.write_all(&frame)?;
    stream.flush()?;
    Ok(())
}

/// Read one length-prefixed frame as a JSON body.
pub fn read_value(stream: &mut UnixStream) -> Result<Value, Box<dyn std::error::Error>> {
    let body = FrameCodec::read_frame(stream)?;
    Ok(serde_json::from_slice(&body)?)
}

/// Return true when the peer closed the connection.
pub fn is_closed(stream: &mut UnixStream) -> bool {
    let mut byte = [0_u8; 1];
    matches!(stream.read(&mut byte), Ok(0))
}

/// Build a correct `hello` request.
pub fn hello_request(id: &str, token: &str) -> Value {
    json!({
        "type": "hello",
        "id": id,
        "protocol": PROTOCOL,
        "versions": [1],
        "token": token,
    })
}

/// Merge `extra` into the base object.
pub fn merged(base: Value, extra: Value) -> Value {
    let mut base = base;
    let patch = extra.as_object().cloned().unwrap_or_default();
    if let Some(object) = base.as_object_mut() {
        object.extend(patch);
    }
    base
}

/// Read the frozen protocol artifact.
pub fn artifact() -> Result<Value, Box<dyn std::error::Error>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../artifacts/kimicu-uds-protocol.json"
    );
    let text = std::fs::read_to_string(path)?;
    Ok(serde_json::from_str(&text)?)
}
