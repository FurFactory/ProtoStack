use proto_speak::{
    CRC16_SIZE, HEADER_SIZE, HID_REPORT_ID, HidChunker, HidReassembler, MAX_FRAME_SIZE,
    MAX_PAYLOAD_SIZE, Opcode, PACKET_CRC16, PacketFlags, PacketHeader, ProtocolError,
    decode_raw_packet, encode_raw_packet,
};

#[test]
fn packet_crc16_matches_ccitt_false_standard_vector() {
    assert_eq!(PACKET_CRC16.checksum(b"123456789"), 0x29B1);
}

#[test]
fn header_byte_layout_matches_spec() {
    let mut header = PacketHeader::control_request(Opcode::PreviewState, 0x1234);
    header.flags = PacketFlags::ACK_REQ | PacketFlags::PRIORITY_SAFETY;
    header.payload_len = 0x0005;

    let mut buf = [0u8; HEADER_SIZE];
    header.encode(&mut buf).unwrap();

    // Byte 0: Ver=1 (high nibble) | Domain=0 (low nibble) => 0x10
    assert_eq!(buf[0], 0x10);
    // Byte 1: ACK_REQ (0x01) | PRIORITY_SAFETY (0x10) => 0x11
    assert_eq!(buf[1], 0x11);
    // Bytes 2..4: Opcode 0x0010 LE
    assert_eq!(&buf[2..4], &[0x10, 0x00]);
    // Bytes 4..6: Src HOST 0x0000 LE
    assert_eq!(&buf[4..6], &[0x00, 0x00]);
    // Bytes 6..8: Dst HEAD 0x0001 LE
    assert_eq!(&buf[6..8], &[0x01, 0x00]);
    // Bytes 8..10: Seq 0x1234 LE
    assert_eq!(&buf[8..10], &[0x34, 0x12]);
    // Bytes 10..12: Len 5 LE
    assert_eq!(&buf[10..12], &[0x05, 0x00]);

    assert_eq!(PacketHeader::decode(&buf).unwrap(), header);
}

#[test]
fn raw_packet_round_trip_and_crc_verification() {
    let hdr = PacketHeader::control_request(Opcode::HelloInfo, 42);
    let payload = [0xAA, 0xBB, 0xCC];
    let mut buf = [0u8; 64];

    let len = encode_raw_packet(&hdr, &payload, &mut buf).unwrap();
    assert_eq!(len, HEADER_SIZE + payload.len() + CRC16_SIZE);

    let view = decode_raw_packet(&buf[..len]).unwrap();
    assert_eq!(view.header.opcode, Opcode::HelloInfo);
    assert_eq!(view.header.seq, 42);
    assert_eq!(view.payload, &payload);

    // Flip one payload bit -> CRC mismatch
    buf[HEADER_SIZE + 1] ^= 0x04;
    assert!(matches!(
        decode_raw_packet(&buf[..len]),
        Err(ProtocolError::CrcMismatch { .. })
    ));
}

#[test]
fn rejects_invalid_version_domain_flags_opcode_and_truncation() {
    let hdr = PacketHeader::control_request(Opcode::GetManifest, 1);
    let mut buf = [0u8; 32];
    let len = encode_raw_packet(&hdr, &[], &mut buf).unwrap();

    let mut bad_ver = buf;
    bad_ver[0] = 0x20;
    assert_eq!(
        decode_raw_packet(&bad_ver[..len]),
        Err(ProtocolError::UnsupportedVersion(2))
    );

    let mut bad_dom = buf;
    bad_dom[0] = 0x15;
    assert_eq!(
        decode_raw_packet(&bad_dom[..len]),
        Err(ProtocolError::InvalidDomain(5))
    );

    let mut bad_flags = buf;
    bad_flags[1] = 0x80;
    assert_eq!(
        decode_raw_packet(&bad_flags[..len]),
        Err(ProtocolError::UnknownFlags(0x80))
    );

    let mut bad_op = buf;
    bad_op[2] = 0x99;
    bad_op[3] = 0x99;
    assert_eq!(
        decode_raw_packet(&bad_op[..len]),
        Err(ProtocolError::UnknownOpcode(0x9999))
    );

    assert_eq!(
        decode_raw_packet(&buf[..len - 1]),
        Err(ProtocolError::TruncatedFrame {
            expected: len,
            actual: len - 1
        })
    );
}

#[test]
fn encrypted_flag_rejected_by_plaintext_codec() {
    let mut hdr = PacketHeader::control_request(Opcode::HelloInfo, 1);
    hdr.flags = PacketFlags::ENCRYPTED;
    let mut buf = [0u8; 32];
    assert_eq!(
        encode_raw_packet(&hdr, &[1, 2], &mut buf),
        Err(ProtocolError::EncryptedFrameUnsupported)
    );
}

#[test]
fn hid_single_chunk_round_trip() {
    let hdr = PacketHeader::control_request(Opcode::HelloInfo, 7);
    let payload = [1u8, 2, 3, 4];
    let mut wire = [0u8; MAX_FRAME_SIZE];
    let wire_len = encode_raw_packet(&hdr, &payload, &mut wire).unwrap();

    let mut chunker = HidChunker::new(&wire[..wire_len]).unwrap();
    assert_eq!(chunker.total_chunks(), 1);
    assert_eq!(chunker.len(), 1);

    let report = chunker.next().unwrap();
    assert_eq!(report[0], HID_REPORT_ID);
    assert_eq!(report[1], 0);
    assert_eq!(report[2], 1);
    assert!(chunker.next().is_none());

    let mut rx = HidReassembler::<MAX_FRAME_SIZE>::new();
    let frame = rx.push_report(&report).unwrap().unwrap();
    assert_eq!(frame, &wire[..wire_len]);
    let decoded = decode_raw_packet(frame).unwrap();
    assert_eq!(decoded.payload, &payload);
}

#[test]
fn hid_max_size_frame_round_trip_exact_capacity() {
    // 1024-byte frame needs 17 chunks (17 * 61 = 1037 > 1024), verifying
    // trailing zero padding does not overflow HidReassembler<1024>.
    let hdr = PacketHeader::control_request(Opcode::ProfileUpload, 99);
    let mut payload = [0u8; MAX_PAYLOAD_SIZE];
    for (i, slot) in payload.iter_mut().enumerate() {
        *slot = u8::try_from(i % 251).unwrap();
    }

    let mut wire = [0u8; MAX_FRAME_SIZE];
    let wire_len = encode_raw_packet(&hdr, &payload, &mut wire).unwrap();
    assert_eq!(wire_len, MAX_FRAME_SIZE);

    let chunker = HidChunker::new(&wire[..wire_len]).unwrap();
    assert_eq!(chunker.total_chunks(), 17);

    let mut rx = HidReassembler::<MAX_FRAME_SIZE>::new();
    let mut completed = [0u8; MAX_FRAME_SIZE];
    let mut completed_len = None;
    for report in chunker {
        if let Some(frame) = rx.push_report(&report).unwrap() {
            completed[..frame.len()].copy_from_slice(frame);
            completed_len = Some(frame.len());
        }
    }
    let completed_len = completed_len.expect("reassembly should complete on final chunk");
    assert_eq!(&completed[..completed_len], &wire[..wire_len]);

    let view = decode_raw_packet(&completed[..completed_len]).unwrap();
    assert_eq!(view.payload, &payload);
}

#[test]
fn hid_mid_transfer_reset_recovers_on_new_chunk_zero() {
    let hdr_a = PacketHeader::control_request(Opcode::ProfileUpload, 1);
    let payload_a = [0xAAu8; 150]; // 3 chunks
    let mut wire_a = [0u8; MAX_FRAME_SIZE];
    let len_a = encode_raw_packet(&hdr_a, &payload_a, &mut wire_a).unwrap();

    let hdr_b = PacketHeader::control_request(Opcode::GetManifest, 2);
    let mut wire_b = [0u8; MAX_FRAME_SIZE];
    let len_b = encode_raw_packet(&hdr_b, &[], &mut wire_b).unwrap();

    let mut rx = HidReassembler::<MAX_FRAME_SIZE>::new();
    let first_chunk_a = HidChunker::new(&wire_a[..len_a]).unwrap().next().unwrap();
    assert!(rx.push_report(&first_chunk_a).unwrap().is_none());
    assert!(rx.is_in_progress());

    // Host aborts A and sends fresh single-chunk B
    let chunk_b = HidChunker::new(&wire_b[..len_b]).unwrap().next().unwrap();
    let frame_b = rx.push_report(&chunk_b).unwrap().unwrap();
    assert_eq!(frame_b, &wire_b[..len_b]);
    assert!(!rx.is_in_progress());
}

#[test]
fn hid_rejects_bad_report_id_and_out_of_order_chunks() {
    let hdr = PacketHeader::control_request(Opcode::ProfileUpload, 3);
    let payload = [0x55u8; 120]; // 3 chunks
    let mut wire = [0u8; MAX_FRAME_SIZE];
    let len = encode_raw_packet(&hdr, &payload, &mut wire).unwrap();

    let mut chunks = HidChunker::new(&wire[..len]).unwrap();
    let mut bad_id = chunks.next().unwrap();
    let c1 = chunks.next().unwrap();
    let c2 = chunks.next().unwrap();

    let mut rx = HidReassembler::<MAX_FRAME_SIZE>::new();

    bad_id[0] = 0x02;
    assert_eq!(
        rx.push_report(&bad_id),
        Err(ProtocolError::InvalidHidReportId {
            expected: HID_REPORT_ID,
            actual: 0x02
        })
    );

    // Skipping chunk 0
    assert_eq!(
        rx.push_report(&c1),
        Err(ProtocolError::UnexpectedHidChunkIndex {
            expected: 0,
            actual: 1
        })
    );

    // Sending chunk 0 then chunk 2 (skipping chunk 1)
    bad_id[0] = HID_REPORT_ID;
    assert!(rx.push_report(&bad_id).unwrap().is_none());
    assert_eq!(
        rx.push_report(&c2),
        Err(ProtocolError::UnexpectedHidChunkIndex {
            expected: 1,
            actual: 2
        })
    );
}

#[test]
fn hid_rejects_mismatched_chunk_count_or_overflow() {
    let hdr = PacketHeader::control_request(Opcode::ProfileUpload, 4);
    let payload = [0x11u8; 120];
    let mut wire = [0u8; MAX_FRAME_SIZE];
    let len = encode_raw_packet(&hdr, &payload, &mut wire).unwrap();

    let mut report = HidChunker::new(&wire[..len]).unwrap().next().unwrap();

    // Small reassembler rejects frame on chunk 0
    let mut tiny_rx = HidReassembler::<64>::new();
    assert_eq!(
        tiny_rx.push_report(&report),
        Err(ProtocolError::HidReassemblyOverflow {
            required: len,
            capacity: 64
        })
    );

    // Lying about total_chunks in chunk 0
    let mut rx = HidReassembler::<MAX_FRAME_SIZE>::new();
    report[2] = 9;
    assert!(matches!(
        rx.push_report(&report),
        Err(ProtocolError::HidLengthChunkMismatch {
            declared_chunks: 9,
            ..
        })
    ));
}
