// SPDX-License-Identifier: LicenseRef-Proprietary

//! Frozen RE3 parity selector shot12: the shared 8 MiB response cap.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::thread;

use cu_core::uds::frame::{FrameCodec, MAX_BODY};
use cu_core::uds::json::RpcId;
use cu_core::uds::response::{PrepareOutcome, ResultEnvelope, prepare};
use serde_json::json;

#[test]
fn shot12_response_cap() -> Result<(), Box<dyn std::error::Error>> {
    // A 9 MiB base64 payload makes the hydrated envelope exceed the 8 MiB cap.
    let payload = vec![b'A'; 9 * 1024 * 1024];
    let data_base64 = String::from_utf8(payload)?;
    let value = json!({
        "ok": true,
        "screenshot_id": "shot-cap",
        "image_b64": data_base64,
    });
    let envelope = ResultEnvelope::from_value(RpcId::Null, value);
    assert_eq!(envelope.attachments.len(), 1);

    // Act: the shared prepare path replaces the oversize envelope with the
    // 300-byte response_too_large fallback; a cap smaller than the fallback
    // closes with no frame.
    let outcome = prepare(&envelope, MAX_BODY);
    let PrepareOutcome::Body { body, discarded } = outcome else {
        return Err("over-cap response should produce the fallback body".into());
    };
    assert!(discarded);
    assert_eq!(prepare(&envelope, 16), PrepareOutcome::Close);

    // Real socket round-trip of the fallback body.
    let (mut client, server) = UnixStream::pair()?;
    let frame = FrameCodec::encode(&body)?;
    let writer = thread::spawn(move || client.write_all(&frame).map(|_| client));
    let received = {
        let mut connection = cu_core::uds::conn::Connection::new(server);
        connection.read_frame()?
    };
    let mut handle = writer
        .join()
        .map_err(|_| std::io::Error::other("writer thread panicked"))??;
    let mut extra = [0_u8; 1];
    assert_eq!(handle.read(&mut extra)?, 0, "server closed after the reply");

    let decoded = ResultEnvelope::from_body(&received)?;
    assert!(!decoded.ok);
    assert_eq!(decoded.error_code.as_deref(), Some("response_too_large"));
    assert_eq!(decoded.error.as_deref().map(str::len), Some(300));
    Ok(())
}
