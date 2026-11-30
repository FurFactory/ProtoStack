//! `proto-speak` is the shared `#![no_std]` binary wire protocol for `ProtoStack`.
//!
//! It compiles identically for bare-metal microcontrollers (Teensy 4.1,
//! `thumbv7em-none-eabihf`), browser WebAssembly (`wasm32-unknown-unknown`),
//! and native host targets without heap allocation.

#![no_std]

pub mod error;
pub mod hid;
pub mod packet;

pub use error::ProtocolError;
pub use hid::{
    HID_CHUNK_DATA_SIZE, HID_MAX_CHUNKS, HID_REPORT_BODY_SIZE, HID_REPORT_ID, HID_REPORT_SIZE,
    HID_VENDOR_USAGE, HID_VENDOR_USAGE_PAGE, HidChunker, HidReassembler, body_from_report,
    chunk_count_for_len, report_from_body,
};
pub use packet::{
    AUTH_MIC_SIZE, CRC16_SIZE, Domain, HEADER_SIZE, MAX_FRAME_SIZE, MAX_PAYLOAD_SIZE,
    MIN_FRAME_SIZE, NodeId, Opcode, PACKET_CRC16, PacketFlags, PacketHeader, PacketView,
    decode_raw_packet, encode_raw_packet,
};

/// Current `ProtoSpeak` wire protocol version (4-bit field in header byte 0).
pub const PROTOCOL_VERSION: u8 = 1;
