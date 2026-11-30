//! 12-byte `ProtoSpeak` wire envelope and CRC-16 frame codec.
//!
//! Wire layout (little-endian multi-byte fields):
//!
//! ```text
//! Byte 0:      [Ver (4 bits, high nibble) | Domain (4 bits, low nibble)]
//! Byte 1:      Flags (ACK_REQ, IS_ACK, ENCRYPTED, FRAGMENTED, PRIORITY_SAFETY)
//! Bytes 2-3:   Opcode (u16, LE)
//! Bytes 4-5:   Source NodeId (u16, LE)
//! Bytes 6-7:   Dest NodeId (u16, LE)
//! Bytes 8-9:   Sequence number (u16, LE)
//! Bytes 10-11: Payload length (u16, LE)
//! Bytes 12..:  Postcard-encoded payload (`payload_len` bytes)
//! Last 2 B:    CRC-16/CCITT-FALSE (u16, LE) over bytes 0..(12 + payload_len)
//!              (or 4-byte auth MIC when Flags::ENCRYPTED is set in v1.3+)
//! ```

use bitflags::bitflags;
use crc::{CRC_16_IBM_3740, Crc};
use serde::{Deserialize, Serialize};

use crate::PROTOCOL_VERSION;
use crate::error::ProtocolError;

/// `CRC-16/CCITT-FALSE` (`CRC-16/IBM-3740`) instance used for all plaintext frames.
pub const PACKET_CRC16: Crc<u16> = Crc::<u16>::new(&CRC_16_IBM_3740);

/// Fixed `ProtoSpeak` packet header size in bytes.
pub const HEADER_SIZE: usize = 12;

/// Plaintext packet trailer size (CRC-16/CCITT-FALSE, little-endian).
pub const CRC16_SIZE: usize = 2;

/// Encrypted Suit Mesh packet trailer size (4-byte authentication MIC, v1.3+).
pub const AUTH_MIC_SIZE: usize = 4;

/// Smallest valid plaintext frame (12-byte header + 0-byte payload + 2-byte CRC-16).
pub const MIN_FRAME_SIZE: usize = HEADER_SIZE + CRC16_SIZE;

/// Default maximum `ProtoSpeak` frame size (header + payload + CRC-16).
pub const MAX_FRAME_SIZE: usize = 1024;

/// Maximum plaintext payload length inside [`MAX_FRAME_SIZE`].
pub const MAX_PAYLOAD_SIZE: usize = MAX_FRAME_SIZE - HEADER_SIZE - CRC16_SIZE;

/// Communication domain encoded in the low nibble of header byte 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Domain {
    /// Domain 0: Host-to-device control over USB `WebHID` (or `WebBLE` later).
    Control = 0,
    /// Domain 1: Wired (v1.2) or wireless (v1.3) intra-suit peripheral mesh.
    SuitMesh = 1,
    /// Domain 2: Opt-in Proto-to-Proto social proximity beacons (v2.0).
    SocialMesh = 2,
}

impl TryFrom<u8> for Domain {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Control),
            1 => Ok(Self::SuitMesh),
            2 => Ok(Self::SocialMesh),
            other => Err(ProtocolError::InvalidDomain(other)),
        }
    }
}

bitflags! {
    /// Bitflags carried in header byte 1.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct PacketFlags: u8 {
        /// Sender requests an explicit `IS_ACK` response matching this sequence number.
        const ACK_REQ = 1 << 0;
        /// Packet is a response/acknowledgement to a prior request.
        const IS_ACK = 1 << 1;
        /// Payload is encrypted and trailed by a 4-byte auth MIC (Domain 1, v1.3+).
        const ENCRYPTED = 1 << 2;
        /// Packet is part of an application-level fragmented transfer.
        const FRAGMENTED = 1 << 3;
        /// Safety-critical command (e.g. emergency fan/dim override).
        const PRIORITY_SAFETY = 1 << 4;
    }
}

impl PacketFlags {
    /// Parses flag bits, rejecting unknown reserved bits.
    pub const fn try_from_bits(bits: u8) -> Result<Self, ProtocolError> {
        match Self::from_bits(bits) {
            Some(flags) => Ok(flags),
            None => Err(ProtocolError::UnknownFlags(bits & !Self::all().bits())),
        }
    }
}

/// Logical node address in the `ProtoSpeak` network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u16);

impl NodeId {
    /// Host browser (`ProtoUI`) or PC tool.
    pub const HOST: Self = Self(0x0000);
    /// Primary helmet controller (`ProtoBrain`).
    pub const HEAD: Self = Self(0x0001);
    /// Broadcast address to all nodes in a domain.
    pub const BROADCAST: Self = Self(0xFFFF);

    /// Returns the raw `u16` node identifier.
    pub const fn raw(self) -> u16 {
        self.0
    }
}

/// Wire opcodes for `ProtoSpeak` Domain 0 control traffic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum Opcode {
    /// Firmware version, MCU type, preset, protocol version, and capabilities.
    HelloInfo = 0x0001,
    /// Read active hardware manifest (display geometry, pins, buttons, power cap).
    GetManifest = 0x0002,
    /// Update hardware manifest from `/builder` in RAM or flash.
    SetManifest = 0x0003,
    /// Live volatile RAM preview (face, tint, brightness, mirror, virtual button).
    PreviewState = 0x0010,
    /// Chunked upload of profile config or multi-color face animation assets.
    ProfileUpload = 0x0011,
    /// Atomic commit of RAM configuration to A/B ping-pong flash storage.
    CommitFlash = 0x0012,
    /// Save, restore, or query the Factory Snapshot.
    SnapshotCtrl = 0x0013,
    /// Subscribe to or push live helmet telemetry (and optional PC visor mirror).
    TelemetrySub = 0x0020,
    /// Draw orientation arrow and panel index on Panel N for wiring verification.
    PanelIdentify = 0x0030,
    /// Scan I2C/SPI/ADC buses for attached chips (reserved for v1.1).
    SensorScan = 0x0031,
    /// Calibrate 3-axis IMU neutral/tilt poses (reserved for v1.1+).
    CalibratePose = 0x0032,
    /// Read the last 8 brownout/watchdog/crash entries from retained memory.
    GetFaultLog = 0x00F0,
    /// Blank LEDs safely and reboot into USB bootloader (Teensy `HalfKay`).
    BootloaderJump = 0x00FE,
}

impl Opcode {
    /// Returns the raw little-endian wire `u16` opcode value.
    pub const fn as_u16(self) -> u16 {
        self as u16
    }
}

impl TryFrom<u16> for Opcode {
    type Error = ProtocolError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            0x0001 => Ok(Self::HelloInfo),
            0x0002 => Ok(Self::GetManifest),
            0x0003 => Ok(Self::SetManifest),
            0x0010 => Ok(Self::PreviewState),
            0x0011 => Ok(Self::ProfileUpload),
            0x0012 => Ok(Self::CommitFlash),
            0x0013 => Ok(Self::SnapshotCtrl),
            0x0020 => Ok(Self::TelemetrySub),
            0x0030 => Ok(Self::PanelIdentify),
            0x0031 => Ok(Self::SensorScan),
            0x0032 => Ok(Self::CalibratePose),
            0x00F0 => Ok(Self::GetFaultLog),
            0x00FE => Ok(Self::BootloaderJump),
            other => Err(ProtocolError::UnknownOpcode(other)),
        }
    }
}

/// Decoded 12-byte `ProtoSpeak` packet header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHeader {
    pub version: u8,
    pub domain: Domain,
    pub flags: PacketFlags,
    pub opcode: Opcode,
    pub src: NodeId,
    pub dst: NodeId,
    pub seq: u16,
    pub payload_len: u16,
}

impl PacketHeader {
    /// Constructs a Domain 0 host-to-head request header with `ACK_REQ` set.
    pub const fn control_request(opcode: Opcode, seq: u16) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            domain: Domain::Control,
            flags: PacketFlags::ACK_REQ,
            opcode,
            src: NodeId::HOST,
            dst: NodeId::HEAD,
            seq,
            payload_len: 0,
        }
    }

    /// Constructs a Domain 0 head-to-host response header matching a request.
    pub const fn control_response(opcode: Opcode, seq: u16) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            domain: Domain::Control,
            flags: PacketFlags::IS_ACK,
            opcode,
            src: NodeId::HEAD,
            dst: NodeId::HOST,
            seq,
            payload_len: 0,
        }
    }

    /// Constructs an unsolicited Domain 0 head-to-host push header (e.g. telemetry).
    pub const fn control_push(opcode: Opcode, seq: u16) -> Self {
        Self {
            version: PROTOCOL_VERSION,
            domain: Domain::Control,
            flags: PacketFlags::empty(),
            opcode,
            src: NodeId::HEAD,
            dst: NodeId::HOST,
            seq,
            payload_len: 0,
        }
    }

    /// Returns the expected trailer length (2 bytes CRC-16 or 4 bytes auth MIC).
    pub const fn trailer_len(&self) -> usize {
        if self.flags.contains(PacketFlags::ENCRYPTED) {
            AUTH_MIC_SIZE
        } else {
            CRC16_SIZE
        }
    }

    /// Returns the total wire frame length (`HEADER_SIZE + payload_len + trailer_len`).
    pub const fn frame_len(&self) -> usize {
        HEADER_SIZE + (self.payload_len as usize) + self.trailer_len()
    }

    /// Serializes this 12-byte header into `out[..HEADER_SIZE]`.
    pub fn encode(&self, out: &mut [u8]) -> Result<(), ProtocolError> {
        if out.len() < HEADER_SIZE {
            return Err(ProtocolError::BufferTooSmall {
                required: HEADER_SIZE,
                available: out.len(),
            });
        }
        if self.version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion(self.version));
        }

        out[0] = (self.version << 4) | (self.domain as u8 & 0x0F);
        out[1] = self.flags.bits();
        out[2..4].copy_from_slice(&self.opcode.as_u16().to_le_bytes());
        out[4..6].copy_from_slice(&self.src.raw().to_le_bytes());
        out[6..8].copy_from_slice(&self.dst.raw().to_le_bytes());
        out[8..10].copy_from_slice(&self.seq.to_le_bytes());
        out[10..12].copy_from_slice(&self.payload_len.to_le_bytes());
        Ok(())
    }

    /// Decodes a 12-byte header from the start of `bytes`.
    pub fn decode(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() < HEADER_SIZE {
            return Err(ProtocolError::TruncatedFrame {
                expected: HEADER_SIZE,
                actual: bytes.len(),
            });
        }

        let version = bytes[0] >> 4;
        if version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion(version));
        }

        let domain = Domain::try_from(bytes[0] & 0x0F)?;
        let flags = PacketFlags::try_from_bits(bytes[1])?;
        let opcode = Opcode::try_from(u16::from_le_bytes([bytes[2], bytes[3]]))?;
        let src = NodeId(u16::from_le_bytes([bytes[4], bytes[5]]));
        let dst = NodeId(u16::from_le_bytes([bytes[6], bytes[7]]));
        let seq = u16::from_le_bytes([bytes[8], bytes[9]]);
        let payload_len = u16::from_le_bytes([bytes[10], bytes[11]]);

        Ok(Self {
            version,
            domain,
            flags,
            opcode,
            src,
            dst,
            seq,
            payload_len,
        })
    }
}

/// Zero-copy view of a validated plaintext `ProtoSpeak` packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketView<'a> {
    pub header: PacketHeader,
    pub payload: &'a [u8],
    pub crc: u16,
}

/// Encodes a plaintext `ProtoSpeak` frame (12-byte header + `payload` + 2-byte CRC-16)
/// into `out`, returning the total number of bytes written.
///
/// `header.payload_len` is filled automatically from `payload.len()`.
pub fn encode_raw_packet(
    header: &PacketHeader,
    payload: &[u8],
    out: &mut [u8],
) -> Result<usize, ProtocolError> {
    if header.flags.contains(PacketFlags::ENCRYPTED) {
        return Err(ProtocolError::EncryptedFrameUnsupported);
    }
    if payload.len() > MAX_PAYLOAD_SIZE {
        return Err(ProtocolError::PayloadTooLarge {
            length: payload.len(),
            max: MAX_PAYLOAD_SIZE,
        });
    }

    let payload_len = u16::try_from(payload.len()).map_err(|_| ProtocolError::PayloadTooLarge {
        length: payload.len(),
        max: MAX_PAYLOAD_SIZE,
    })?;

    let mut hdr = *header;
    hdr.payload_len = payload_len;

    let total_len = hdr.frame_len();
    if out.len() < total_len {
        return Err(ProtocolError::BufferTooSmall {
            required: total_len,
            available: out.len(),
        });
    }

    hdr.encode(&mut out[..HEADER_SIZE])?;
    let payload_end = HEADER_SIZE + payload.len();
    out[HEADER_SIZE..payload_end].copy_from_slice(payload);

    let crc = PACKET_CRC16.checksum(&out[..payload_end]);
    out[payload_end..total_len].copy_from_slice(&crc.to_le_bytes());
    Ok(total_len)
}

/// Validates and decodes a plaintext `ProtoSpeak` frame from `frame`.
///
/// The slice must contain at least `header.frame_len()` bytes; trailing bytes
/// beyond `header.frame_len()` are rejected unless trimmed first.
pub fn decode_raw_packet(frame: &[u8]) -> Result<PacketView<'_>, ProtocolError> {
    let header = PacketHeader::decode(frame)?;
    if header.flags.contains(PacketFlags::ENCRYPTED) {
        return Err(ProtocolError::EncryptedFrameUnsupported);
    }

    let payload_len = usize::from(header.payload_len);
    if payload_len > MAX_PAYLOAD_SIZE {
        return Err(ProtocolError::PayloadTooLarge {
            length: payload_len,
            max: MAX_PAYLOAD_SIZE,
        });
    }

    let expected_len = header.frame_len();
    if frame.len() < expected_len {
        return Err(ProtocolError::TruncatedFrame {
            expected: expected_len,
            actual: frame.len(),
        });
    }
    if frame.len() > expected_len {
        return Err(ProtocolError::TrailingBytes {
            expected: expected_len,
            actual: frame.len(),
        });
    }

    let payload_end = HEADER_SIZE + payload_len;
    let actual_crc = u16::from_le_bytes([frame[payload_end], frame[payload_end + 1]]);
    let expected_crc = PACKET_CRC16.checksum(&frame[..payload_end]);
    if actual_crc != expected_crc {
        return Err(ProtocolError::CrcMismatch {
            expected: expected_crc,
            actual: actual_crc,
        });
    }

    Ok(PacketView {
        header,
        payload: &frame[HEADER_SIZE..payload_end],
        crc: actual_crc,
    })
}
