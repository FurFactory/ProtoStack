//! `proto-speak` is the shared `#![no_std]` binary wire protocol for `ProtoStack`.
//!
//! It compiles identically for bare-metal microcontrollers (Teensy 4.1,
//! `thumbv7em-none-eabihf`), browser WebAssembly (`wasm32-unknown-unknown`),
//! and native host targets without heap allocation.

#![no_std]

/// Current `ProtoSpeak` wire protocol version (4-bit field in header byte 0).
pub const PROTOCOL_VERSION: u8 = 1;
