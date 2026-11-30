//! USB `WebHID` 64-byte report chunking and zero-allocation reassembly.
//!
//! Wire layout of a 64-byte USB HID interrupt report:
//! ```text
//! Byte 0:      Report ID (`0x01`)
//! Byte 1:      `chunk_index` (`0..total_chunks`)
//! Byte 2:      `total_chunks` (`1..=255`)
//! Bytes 3..64: Up to 61 bytes of `ProtoSpeak` frame bytes (zero-padded on last chunk)
//! ```
//!
//! Browser `WebHID` (`device.sendReport(0x01, body)` and `inputreport` events)
//! passes the 63-byte body (`Bytes 1..64`) separately from `HID_REPORT_ID`,
//! whereas USB device firmware (`usbd-hid`) reads and writes the full 64-byte
//! report. Both helpers are provided here to prevent Report-ID off-by-one bugs.

use crate::error::ProtocolError;
use crate::packet::{MAX_FRAME_SIZE, MIN_FRAME_SIZE, PacketHeader};

/// VIA-compatible Vendor Usage Page for driverless `WebHID` discovery.
pub const HID_VENDOR_USAGE_PAGE: u16 = 0xFF60;

/// VIA-compatible Vendor Usage ID for driverless `WebHID` discovery.
pub const HID_VENDOR_USAGE: u16 = 0x0061;

/// HID Report ID used for all `ProtoSpeak` Domain 0 control reports.
pub const HID_REPORT_ID: u8 = 0x01;

/// Full USB HID interrupt report size (Report ID + chunk header + payload).
pub const HID_REPORT_SIZE: usize = 64;

/// `WebHID` report body size (excluding the leading `HID_REPORT_ID` byte).
pub const HID_REPORT_BODY_SIZE: usize = HID_REPORT_SIZE - 1;

/// Number of `ProtoSpeak` frame bytes carried per HID chunk.
pub const HID_CHUNK_DATA_SIZE: usize = HID_REPORT_SIZE - 3;

/// Maximum chunk count representable in a single `u8`.
pub const HID_MAX_CHUNKS: usize = u8::MAX as usize;

/// Wraps a 63-byte `WebHID` body into a full 64-byte USB HID report with
/// leading [`HID_REPORT_ID`].
pub fn report_from_body(body: &[u8; HID_REPORT_BODY_SIZE]) -> [u8; HID_REPORT_SIZE] {
    let mut report = [0u8; HID_REPORT_SIZE];
    report[0] = HID_REPORT_ID;
    report[1..].copy_from_slice(body);
    report
}

/// Extracts the 63-byte `WebHID` body from a full 64-byte USB HID report after
/// verifying [`HID_REPORT_ID`].
pub fn body_from_report(
    report: &[u8; HID_REPORT_SIZE],
) -> Result<&[u8; HID_REPORT_BODY_SIZE], ProtocolError> {
    if report[0] != HID_REPORT_ID {
        return Err(ProtocolError::InvalidHidReportId {
            expected: HID_REPORT_ID,
            actual: report[0],
        });
    }
    report[1..]
        .try_into()
        .map_err(|_| ProtocolError::BufferTooSmall {
            required: HID_REPORT_BODY_SIZE,
            available: report.len().saturating_sub(1),
        })
}

/// Computes how many 64-byte HID chunks are required for a frame of `frame_len` bytes.
pub const fn chunk_count_for_len(frame_len: usize) -> usize {
    if frame_len == 0 {
        0
    } else {
        frame_len.div_ceil(HID_CHUNK_DATA_SIZE)
    }
}

/// Zero-allocation iterator splitting a `ProtoSpeak` wire frame into 64-byte
/// USB HID reports.
#[derive(Debug, Clone)]
pub struct HidChunker<'a> {
    frame: &'a [u8],
    chunk_index: u8,
    total_chunks: u8,
}

impl<'a> HidChunker<'a> {
    /// Creates a chunker for a complete `ProtoSpeak` wire frame.
    pub fn new(frame: &'a [u8]) -> Result<Self, ProtocolError> {
        if frame.len() < MIN_FRAME_SIZE {
            return Err(ProtocolError::TruncatedFrame {
                expected: MIN_FRAME_SIZE,
                actual: frame.len(),
            });
        }
        let chunks = chunk_count_for_len(frame.len());
        let total_chunks = u8::try_from(chunks).map_err(|_| ProtocolError::PayloadTooLarge {
            length: frame.len(),
            max: HID_MAX_CHUNKS * HID_CHUNK_DATA_SIZE,
        })?;
        Ok(Self {
            frame,
            chunk_index: 0,
            total_chunks,
        })
    }

    /// Returns the total number of HID reports this chunker will yield.
    pub const fn total_chunks(&self) -> u8 {
        self.total_chunks
    }

    /// Returns the next 63-byte `WebHID` report body (without Report ID).
    pub fn next_body(&mut self) -> Option<[u8; HID_REPORT_BODY_SIZE]> {
        if self.chunk_index >= self.total_chunks {
            return None;
        }
        let idx = usize::from(self.chunk_index);
        let start = idx * HID_CHUNK_DATA_SIZE;
        let end = (start + HID_CHUNK_DATA_SIZE).min(self.frame.len());
        let slice = &self.frame[start..end];

        let mut body = [0u8; HID_REPORT_BODY_SIZE];
        body[0] = self.chunk_index;
        body[1] = self.total_chunks;
        body[2..2 + slice.len()].copy_from_slice(slice);

        self.chunk_index += 1;
        Some(body)
    }
}

impl Iterator for HidChunker<'_> {
    type Item = [u8; HID_REPORT_SIZE];

    fn next(&mut self) -> Option<Self::Item> {
        self.next_body().map(|body| report_from_body(&body))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = usize::from(self.total_chunks - self.chunk_index);
        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for HidChunker<'_> {}

/// Fixed-capacity reassembler for chunked USB `WebHID` reports.
///
/// Reads the 12-byte `ProtoSpeak` header from chunk 0 to determine the exact
/// expected frame length, eliminating ambiguity from trailing zero-padding in
/// the final 64-byte HID report.
#[derive(Debug, Clone)]
pub struct HidReassembler<const N: usize = MAX_FRAME_SIZE> {
    buf: [u8; N],
    expected_frame_len: usize,
    expected_total_chunks: u8,
    next_chunk_index: u8,
    in_progress: bool,
}

impl<const N: usize> Default for HidReassembler<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> HidReassembler<N> {
    /// Creates an empty reassembler ready for chunk 0.
    pub const fn new() -> Self {
        Self {
            buf: [0u8; N],
            expected_frame_len: 0,
            expected_total_chunks: 0,
            next_chunk_index: 0,
            in_progress: false,
        }
    }

    /// Clears any partial frame state.
    pub const fn reset(&mut self) {
        self.expected_frame_len = 0;
        self.expected_total_chunks = 0;
        self.next_chunk_index = 0;
        self.in_progress = false;
    }

    /// Returns `true` if at least chunk 0 of a multi-chunk frame has been buffered.
    pub const fn is_in_progress(&self) -> bool {
        self.in_progress
    }

    /// Feeds a full 64-byte USB HID report (starting with [`HID_REPORT_ID`]).
    ///
    /// Returns `Ok(Some(frame_bytes))` once all chunks have arrived.
    pub fn push_report(
        &mut self,
        report: &[u8; HID_REPORT_SIZE],
    ) -> Result<Option<&[u8]>, ProtocolError> {
        let body = body_from_report(report)?;
        self.push_body(body)
    }

    /// Feeds a 63-byte `WebHID` report body (without Report ID).
    ///
    /// Returns `Ok(Some(frame_bytes))` once all chunks have arrived.
    pub fn push_body(
        &mut self,
        body: &[u8; HID_REPORT_BODY_SIZE],
    ) -> Result<Option<&[u8]>, ProtocolError> {
        let chunk_index = body[0];
        let total_chunks = body[1];
        let data = &body[2..];

        if total_chunks == 0 || chunk_index >= total_chunks {
            self.reset();
            return Err(ProtocolError::InvalidHidChunkHeader {
                index: chunk_index,
                total: total_chunks,
            });
        }

        // Chunk 0 always starts a fresh frame so a dropped previous transfer
        // cannot wedge the receiver.
        if chunk_index == 0 {
            self.reset();
            let header = PacketHeader::decode(data)?;
            let frame_len = header.frame_len();
            if frame_len > N {
                return Err(ProtocolError::HidReassemblyOverflow {
                    required: frame_len,
                    capacity: N,
                });
            }
            let expected_chunks = chunk_count_for_len(frame_len);
            if expected_chunks != usize::from(total_chunks) {
                return Err(ProtocolError::HidLengthChunkMismatch {
                    frame_len,
                    expected_chunks,
                    declared_chunks: total_chunks,
                });
            }

            self.expected_frame_len = frame_len;
            self.expected_total_chunks = total_chunks;
            self.next_chunk_index = 0;
            self.in_progress = true;
        } else {
            if !self.in_progress || chunk_index != self.next_chunk_index {
                let expected = if self.in_progress {
                    self.next_chunk_index
                } else {
                    0
                };
                self.reset();
                return Err(ProtocolError::UnexpectedHidChunkIndex {
                    expected,
                    actual: chunk_index,
                });
            }
            if total_chunks != self.expected_total_chunks {
                let expected = self.expected_total_chunks;
                self.reset();
                return Err(ProtocolError::HidChunkCountMismatch {
                    expected,
                    actual: total_chunks,
                });
            }
        }

        let offset = usize::from(chunk_index) * HID_CHUNK_DATA_SIZE;
        let remaining = self.expected_frame_len.saturating_sub(offset);
        let copy_len = remaining.min(HID_CHUNK_DATA_SIZE);
        self.buf[offset..offset + copy_len].copy_from_slice(&data[..copy_len]);
        self.next_chunk_index += 1;

        if self.next_chunk_index == self.expected_total_chunks {
            let final_len = self.expected_frame_len;
            self.in_progress = false;
            self.next_chunk_index = 0;
            self.expected_total_chunks = 0;
            Ok(Some(&self.buf[..final_len]))
        } else {
            Ok(None)
        }
    }
}
