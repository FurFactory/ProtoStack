use thiserror::Error;

/// Errors returned while encoding, decoding, or framing `ProtoSpeak` packets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ProtocolError {
    /// Provided output buffer is smaller than the required wire length.
    #[error("output buffer too small: required {required} bytes, got {available}")]
    BufferTooSmall { required: usize, available: usize },
    /// Input frame is shorter than the header or declared payload length.
    #[error("truncated frame: expected {expected} bytes, got {actual}")]
    TruncatedFrame { expected: usize, actual: usize },
    /// Input frame contains unexpected bytes past the declared frame length.
    #[error("trailing frame bytes: expected {expected} bytes, got {actual}")]
    TrailingBytes { expected: usize, actual: usize },
    /// Frame carries an unsupported 4-bit protocol version.
    #[error("unsupported protocol version {0}")]
    UnsupportedVersion(u8),
    /// Frame carries an unrecognized 4-bit domain value.
    #[error("invalid protocol domain {0}")]
    InvalidDomain(u8),
    /// Frame sets reserved/unknown flag bits.
    #[error("unknown packet flag bits 0x{0:02X}")]
    UnknownFlags(u8),
    /// Frame carries an unrecognized opcode value.
    #[error("unknown opcode 0x{0:04X}")]
    UnknownOpcode(u16),
    /// Payload length exceeds the allowed frame capacity.
    #[error("payload too large: {length} bytes (max {max})")]
    PayloadTooLarge { length: usize, max: usize },
    /// CRC-16 check failed over header and payload.
    #[error("CRC-16 mismatch: expected 0x{expected:04X}, got 0x{actual:04X}")]
    CrcMismatch { expected: u16, actual: u16 },
    /// Encrypted frames (Domain 1 v1.3+) are not handled by the plaintext CRC parser.
    #[error("encrypted frame cannot be verified with plaintext CRC-16")]
    EncryptedFrameUnsupported,
    /// USB HID report did not start with `HID_REPORT_ID` (`0x01`).
    #[error("invalid HID report ID: expected 0x{expected:02X}, got 0x{actual:02X}")]
    InvalidHidReportId { expected: u8, actual: u8 },
    /// USB HID chunk header had `total == 0` or `index >= total`.
    #[error("invalid HID chunk header: index {index}, total {total}")]
    InvalidHidChunkHeader { index: u8, total: u8 },
    /// USB HID chunk arrived out of sequence.
    #[error("unexpected HID chunk index: expected {expected}, got {actual}")]
    UnexpectedHidChunkIndex { expected: u8, actual: u8 },
    /// Subsequent USB HID chunk disagreed with `total_chunks` declared in chunk 0.
    #[error("HID chunk count mismatch: expected {expected}, got {actual}")]
    HidChunkCountMismatch { expected: u8, actual: u8 },
    /// Declared frame length does not match `total_chunks` in the HID header.
    #[error(
        "HID chunk count {declared_chunks} does not match frame length {frame_len} (expected {expected_chunks} chunks)"
    )]
    HidLengthChunkMismatch {
        frame_len: usize,
        expected_chunks: usize,
        declared_chunks: u8,
    },
    /// Incoming frame exceeds the `HidReassembler` buffer capacity.
    #[error("HID frame length {required} exceeds reassembler capacity {capacity}")]
    HidReassemblyOverflow { required: usize, capacity: usize },
    /// Postcard payload serialization failed (e.g. buffer too small).
    #[error("payload serialization failed")]
    SerializationFailed,
    /// Postcard payload deserialization failed (malformed or truncated payload).
    #[error("payload deserialization failed")]
    DeserializationFailed,
}
