//! `proto-speak` is the shared `#![no_std]` binary wire protocol for `ProtoStack`.
//!
//! It compiles identically for bare-metal microcontrollers (Teensy 4.1,
//! `thumbv7em-none-eabihf`), browser WebAssembly (`wasm32-unknown-unknown`),
//! and native host targets without heap allocation.

#![no_std]

pub mod error;
pub mod hid;
pub mod manifest;
pub mod mesh;
pub mod messages;
pub mod packet;
pub mod parts;
pub mod profile;
pub mod types;

pub use error::ProtocolError;
pub use hid::{
    HID_CHUNK_DATA_SIZE, HID_MAX_CHUNKS, HID_REPORT_BODY_SIZE, HID_REPORT_ID, HID_REPORT_SIZE,
    HID_VENDOR_USAGE, HID_VENDOR_USAGE_PAGE, HidChunker, HidReassembler, body_from_report,
    chunk_count_for_len, report_from_body,
};
pub use manifest::{
    ColorOrder, DisplayLayout, ESP32S3_MAX_PIN, HardwareManifest, ManifestError, PanelConfig,
    PanelDriver, PanelRotation, PinAssignment, PinSignal, TEENSY41_BREADBOARD_BUTTON_PINS,
    TEENSY41_MAX_PIN, TEENSY41_SMARTLED_BUTTON_PINS,
};
pub use mesh::{
    SOCIAL_BEACON_BYTES, SOCIAL_BEACON_NAME_BYTES, SocialBeacon, SocialMode, SuitSyncState,
};
pub use messages::{
    AckStatus, BOOTLOADER_JUMP_MAGIC, BootloaderJumpRequest, CommitFlashRequest,
    CommitFlashResponse, FaultCode, FaultEntry, FaultLogResponse, FlashSlot, HelloRequest,
    HelloResponse, MAX_HELLO_PARTS, MAX_UPLOAD_CHUNK_BYTES, PanelIdentifyRequest,
    PreviewStateRequest, ProfileUploadRequest, SetManifestRequest, SnapshotCommand,
    SnapshotResponse, StatusCode, TelemetryFrame, TelemetrySubRequest, UploadAck, UploadTarget,
    VirtualButtonEvent, decode_message, decode_payload, encode_message,
};
pub use packet::{
    AUTH_MIC_SIZE, CRC16_SIZE, Domain, HEADER_SIZE, MAX_FRAME_SIZE, MAX_PAYLOAD_SIZE,
    MIN_FRAME_SIZE, NodeId, Opcode, PACKET_CRC16, PacketFlags, PacketHeader, PacketView,
    decode_raw_packet, encode_raw_packet,
};
pub use parts::{
    ControlWidget, MAX_PART_ACTIONS, MAX_PART_CONTROLS, MAX_PART_EVENTS, PartActionDescriptor,
    PartControlDescriptor, PartEventDescriptor, PartKind, ProtoPartDescriptor, SignalValueKind,
};
pub use profile::{
    AssetKind, BuiltInFace, ButtonAction, ButtonConfig, DEFAULT_HOLD_MS, FaceEntry,
    PROFILE_SCHEMA_VERSION, ProfileConfig,
};
pub use types::{
    BoardPreset, CapabilityFlags, DEFAULT_POWER_BUDGET_MA, FaceId, MAX_BUTTON_NAME_BYTES,
    MAX_BUTTONS, MAX_FACE_NAME_BYTES, MAX_FACES, MAX_FAULT_ENTRIES, MAX_HELMET_NAME_BYTES,
    MAX_LABEL_BYTES, MAX_PANELS, MAX_PART_NAME_BYTES, MAX_PARTS, MAX_PIN_ASSIGNMENTS,
    MAX_POWER_BUDGET_MA, MIN_POWER_BUDGET_MA, McuKind, Rgb8, SemVer,
};

/// Current `ProtoSpeak` wire protocol version (4-bit field in header byte 0).
pub const PROTOCOL_VERSION: u8 = 1;
