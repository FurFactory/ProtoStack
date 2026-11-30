//! Domain 0 control message payloads and typed postcard frame codecs.

use heapless::Vec;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;
use crate::manifest::HardwareManifest;
use crate::packet::{
    CRC16_SIZE, HEADER_SIZE, MAX_PAYLOAD_SIZE, PACKET_CRC16, PacketFlags, PacketHeader,
    decode_raw_packet,
};
use crate::parts::ProtoPartDescriptor;
use crate::profile::AssetKind;
use crate::types::{
    BoardPreset, CapabilityFlags, FaceId, MAX_FAULT_ENTRIES, McuKind, Rgb8, SemVer,
};

/// Safety magic required by `BOOTLOADER_JUMP` (`"PROT"` in ASCII) so stray
/// frames cannot accidentally reboot a helmet into bootloader mode.
pub const BOOTLOADER_JUMP_MAGIC: u32 = 0x5052_4F54;

/// Maximum raw asset bytes carried per `PROFILE_UPLOAD` `Data` packet.
pub const MAX_UPLOAD_CHUNK_BYTES: usize = 512;

/// Maximum `ProtoPartDescriptor` entries returned inline in `HELLO_INFO`.
pub const MAX_HELLO_PARTS: usize = 4;

/// Explicit command status returned in every `IS_ACK` response ("no silent actions").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatusCode {
    Ok,
    InvalidPayload,
    InvalidManifest,
    Busy,
    UnsupportedOpcode,
    FlashError,
    NoFactorySnapshot,
    UploadMismatch,
    InvalidMagic,
}

/// Generic acknowledgement payload for state-mutating commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AckStatus {
    pub status: StatusCode,
    pub detail: u16,
}

impl AckStatus {
    /// Successful acknowledgement with `detail = 0`.
    pub const fn ok() -> Self {
        Self {
            status: StatusCode::Ok,
            detail: 0,
        }
    }

    /// Error acknowledgement carrying a machine-readable detail code.
    pub const fn err(status: StatusCode, detail: u16) -> Self {
        Self { status, detail }
    }
}

/// Active A/B ping-pong flash slot holding the latest committed configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlashSlot {
    SlotA,
    SlotB,
}

/// Request payload for `Opcode::HelloInfo` (`0x0001`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelloRequest {
    pub host_protocol_version: u8,
}

/// Response payload for `Opcode::HelloInfo` (`0x0001`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelloResponse {
    pub firmware_version: SemVer,
    pub protocol_version: u8,
    pub mcu: McuKind,
    pub preset: BoardPreset,
    pub capabilities: CapabilityFlags,
    pub max_packet_size: u16,
    pub flash_slot_bytes: u32,
    pub parts: Vec<ProtoPartDescriptor, MAX_HELLO_PARTS>,
}

/// Request payload for `Opcode::SetManifest` (`0x0003`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetManifestRequest {
    pub manifest: HardwareManifest,
    pub persist_to_flash: bool,
}

/// Virtual paw button press/release injected from `ProtoUI` in RAM preview mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualButtonEvent {
    pub index: u8,
    pub pressed: bool,
}

/// Volatile RAM-only patch payload for `Opcode::PreviewState` (`0x0010`).
///
/// Only `Some(...)` fields are modified so rapid slider drags stay tiny and
/// never wear flash memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PreviewStateRequest {
    pub active_face: Option<FaceId>,
    pub global_tint: Option<Rgb8>,
    pub brightness: Option<u8>,
    pub mirror_panels: Option<bool>,
    pub power_budget_ma: Option<u16>,
    pub virtual_button: Option<VirtualButtonEvent>,
}

/// Destination object for a chunked `PROFILE_UPLOAD` session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UploadTarget {
    /// Postcard-encoded [`crate::ProfileConfig`].
    ProfileConfig,
    /// Raw pixel/frame data for a custom face animation asset.
    FaceAsset {
        face_id: FaceId,
        width: u16,
        height: u16,
        frame_count: u16,
        fps: u8,
    },
}

/// Request payload for `Opcode::ProfileUpload` (`0x0011`).
///
/// Uses an inline `heapless::Vec` rather than `Box` to stay `#![no_std]` and
/// heap-free on Teensy 4.1.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileUploadRequest {
    Begin {
        session_id: u16,
        total_bytes: u32,
        asset_kind: AssetKind,
        target: UploadTarget,
        /// IEEE 802.3 CRC-32 over the complete payload bytes.
        crc32: u32,
    },
    Data {
        session_id: u16,
        offset: u32,
        bytes: Vec<u8, MAX_UPLOAD_CHUNK_BYTES>,
    },
    Finish {
        session_id: u16,
    },
    Abort {
        session_id: u16,
    },
}

/// Response payload for `Opcode::ProfileUpload` (`0x0011`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadAck {
    pub session_id: u16,
    pub next_offset: u32,
    pub status: StatusCode,
}

/// Request payload for `Opcode::CommitFlash` (`0x0012`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CommitFlashRequest {
    /// Optional optimistic-concurrency guard against concurrent writes.
    pub expected_generation: Option<u32>,
}

/// Response payload for `Opcode::CommitFlash` (`0x0012`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitFlashResponse {
    pub status: StatusCode,
    pub active_slot: FlashSlot,
    pub generation: u32,
}

/// Request payload for `Opcode::SnapshotCtrl` (`0x0013`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SnapshotCommand {
    SaveFactory,
    RestoreFactory,
    QueryStatus,
}

/// Response payload for `Opcode::SnapshotCtrl` (`0x0013`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotResponse {
    pub status: StatusCode,
    pub has_factory_snapshot: bool,
    pub active_generation: u32,
}

/// Request payload for `Opcode::TelemetrySub` (`0x0020`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetrySubRequest {
    pub enabled: bool,
    pub interval_ms: u16,
    pub include_visor_mirror: bool,
}

/// Unsolicited push payload emitted on `Opcode::TelemetrySub` (`0x0020`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelemetryFrame {
    pub uptime_ms: u32,
    pub active_face: FaceId,
    /// Bit `i` is set while physical/virtual paw button `i` (`0..8`) is pressed.
    pub button_mask: u8,
    pub estimated_ma: u16,
    pub budget_ma: u16,
    pub brightness_requested: u8,
    pub brightness_effective: u8,
    pub fps: u8,
    /// `true` when RAM state differs from the last committed flash slot.
    pub dirty_ram: bool,
    pub visor_frame_seq: u16,
}

/// Request payload for `Opcode::PanelIdentify` (`0x0030`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelIdentifyRequest {
    /// `Some(n)` highlights panel `n` with an orientation arrow; `None` cancels.
    pub panel_index: Option<u8>,
    pub duration_ms: u16,
}

/// Fault classification recorded in retained helmet memory (`GET_FAULT_LOG`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FaultCode {
    Brownout,
    WatchdogReset,
    FlashCorruptFallback,
    ManifestRejected,
    UsbOverflow,
    Panic,
}

/// Single entry inside the retained 8-entry fault log ring buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaultEntry {
    pub uptime_ms: u32,
    pub code: FaultCode,
    pub detail: u16,
}

/// Response payload for `Opcode::GetFaultLog` (`0x00F0`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FaultLogResponse {
    pub entries: Vec<FaultEntry, MAX_FAULT_ENTRIES>,
}

/// Request payload for `Opcode::BootloaderJump` (`0x00FE`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootloaderJumpRequest {
    /// Must equal [`BOOTLOADER_JUMP_MAGIC`] (`0x5052_4F54`).
    pub magic: u32,
}

impl BootloaderJumpRequest {
    /// Creates a valid bootloader jump request carrying [`BOOTLOADER_JUMP_MAGIC`].
    pub const fn armed() -> Self {
        Self {
            magic: BOOTLOADER_JUMP_MAGIC,
        }
    }

    /// Returns `true` if `magic` matches [`BOOTLOADER_JUMP_MAGIC`].
    pub const fn is_valid(self) -> bool {
        self.magic == BOOTLOADER_JUMP_MAGIC
    }
}

/// Serializes `body` with `postcard` directly into `out` as a complete
/// `ProtoSpeak` wire frame (12-byte header + postcard payload + 2-byte CRC-16)
/// with zero intermediate buffer copy.
pub fn encode_message<T: Serialize>(
    header: &PacketHeader,
    body: &T,
    out: &mut [u8],
) -> Result<usize, ProtocolError> {
    if header.flags.contains(PacketFlags::ENCRYPTED) {
        return Err(ProtocolError::EncryptedFrameUnsupported);
    }
    if out.len() < HEADER_SIZE + CRC16_SIZE {
        return Err(ProtocolError::BufferTooSmall {
            required: HEADER_SIZE + CRC16_SIZE,
            available: out.len(),
        });
    }

    let max_payload_avail = (out.len() - HEADER_SIZE - CRC16_SIZE).min(MAX_PAYLOAD_SIZE);
    let written_payload =
        postcard::to_slice(body, &mut out[HEADER_SIZE..HEADER_SIZE + max_payload_avail])
            .map_err(|_| ProtocolError::SerializationFailed)?;
    let payload_len = written_payload.len();

    let payload_len_u16 =
        u16::try_from(payload_len).map_err(|_| ProtocolError::PayloadTooLarge {
            length: payload_len,
            max: MAX_PAYLOAD_SIZE,
        })?;

    let mut hdr = *header;
    hdr.payload_len = payload_len_u16;
    hdr.encode(&mut out[..HEADER_SIZE])?;

    let payload_end = HEADER_SIZE + payload_len;
    let crc = PACKET_CRC16.checksum(&out[..payload_end]);
    out[payload_end..payload_end + CRC16_SIZE].copy_from_slice(&crc.to_le_bytes());

    Ok(payload_end + CRC16_SIZE)
}

/// Decodes a `postcard` payload slice after inspecting a [`crate::PacketView`].
pub fn decode_payload<T: DeserializeOwned>(payload: &[u8]) -> Result<T, ProtocolError> {
    postcard::from_bytes(payload).map_err(|_| ProtocolError::DeserializationFailed)
}

/// Validates a complete wire frame (header + CRC-16) and deserializes its
/// `postcard` payload into `T`.
pub fn decode_message<T: DeserializeOwned>(
    frame: &[u8],
) -> Result<(PacketHeader, T), ProtocolError> {
    let view = decode_raw_packet(frame)?;
    let body = decode_payload(view.payload)?;
    Ok((view.header, body))
}
