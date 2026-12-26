//! Pure decision and packet-handling core for the gtor privacy lab.
//!
//! This crate mirrors the Android-free logic that also lives in Kotlin under
//! `app/src/main/java/org/torproject/vpn/{overlay,autonomy}`. It performs no I/O: no Android
//! APIs, no JNI, no sockets, no file system. Every function is deterministic and side-effect
//! free, so the same inputs always produce the same outputs.
//!
//! The Kotlin implementation remains the shipping one until a reviewed JNI bridge replaces it.
//! This crate exists so the logic can be compiled, tested, fuzzed, and audited in Rust first.

#![forbid(unsafe_code)]

pub mod automation;
pub mod autonomy;
pub mod benchmark;
pub mod blocklist;
pub mod chain;
pub mod circuit_policy;
pub mod cover_traffic;
pub mod event_journal;
pub mod features;
pub mod hybrid;
pub mod ipcp;
pub mod isolation;
pub mod jitter;
pub mod l2tp;
pub mod leak;
pub mod mesh;
pub mod network_trust;
pub mod openvpn;
pub mod overlay;
pub mod protocol;
pub mod recovery;
pub mod request_route;
pub mod service;
pub mod split_tunnel;
pub mod timing;
pub mod wire_guard;
