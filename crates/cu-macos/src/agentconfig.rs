// SPDX-License-Identifier: LicenseRef-Proprietary

//! The macOS agent configuration layer: detection and the four adapters.
//!
//! `cu-core::agentconfig` owns the platform-independent contract. This module
//! reads the documented host signals and writes each detected agent's
//! user-scope configuration through its adapter, journal and backup paths.

pub mod claude_code;
pub mod codex;
pub mod detect;
pub mod gemini;
pub mod journal;
pub mod kimi_code;

pub use detect::{AgentHost, apply_agent, detect_and_resolve};

#[cfg(test)]
mod tests;
