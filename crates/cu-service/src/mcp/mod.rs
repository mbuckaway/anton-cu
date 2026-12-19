// SPDX-License-Identifier: LicenseRef-Proprietary

//! The MCP stdio front-end: line-delimited JSON-RPC 2.0 over a UDS client.
//!
//! The front-end is a separate invocation of the binary and a UDS client of
//! the service (`RD-4`). It never links the tool engine in-process.

pub mod client;
pub mod observe;
pub mod recording;
pub mod result;
pub mod server;
pub mod tools;
