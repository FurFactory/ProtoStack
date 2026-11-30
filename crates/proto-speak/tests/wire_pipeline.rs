use heapless::Vec;
use proto_speak::{
    BootloaderJumpRequest, HEADER_SIZE, HID_CHUNK_DATA_SIZE, HID_REPORT_ID, HardwareManifest,
    HelloRequest, HidChunker, HidReassembler, MAX_FRAME_SIZE, MAX_UPLOAD_CHUNK_BYTES, Opcode,
    PACKET_CRC16, PROTOCOL_VERSION, PacketHeader, ProfileUploadRequest, ProtocolError,
    SetManifestRequest, decode_message, decode_payload, decode_raw_packet, encode_message,
    encode_raw_packet, report_from_body,
};

fn send_over_hid_and_decode<T>(header: PacketHeader, body: &T) -> (PacketHeader, T, usize)
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    let mut wire = [0u8; MAX_FRAME_SIZE];
    let wire_len = encode_message(&header, body, &mut wire).unwrap();

    // Exercise the exact browser WebHID 63-byte body -> firmware 64-byte report path.
    let mut chunker = HidChunker::new(&wire[..wire_len]).unwrap();
    let chunk_count = usize::from(chunker.total_chunks());
    let mut rx = HidReassembler::<MAX_FRAME_SIZE>::new();
    let mut assembled = [0u8; MAX_FRAME_SIZE];
    let mut assembled_len = None;

    while let Some(body63) = chunker.next_body() {
        let report64 = report_from_body(&body63);
        assert_eq!(report64[0], HID_REPORT_ID);
        if let Some(frame) = rx.push_report(&report64).unwrap() {
            assembled[..frame.len()].copy_from_slice(frame);
            assembled_len = Some(frame.len());
        }
    }

    let final_len = assembled_len.expect("HID pipeline must yield complete frame");
    assert_eq!(final_len, wire_len);

    let view = decode_raw_packet(&assembled[..final_len]).unwrap();
    let decoded = decode_payload::<T>(view.payload).unwrap();
    (view.header, decoded, chunk_count)
}

#[test]
fn end_to_end_hid_pipeline_single_and_multi_chunk() {
    let hello = HelloRequest {
        host_protocol_version: PROTOCOL_VERSION,
    };
    let (hdr, decoded, chunks) =
        send_over_hid_and_decode(PacketHeader::control_request(Opcode::HelloInfo, 1), &hello);
    assert_eq!(chunks, 1);
    assert_eq!(hdr.opcode, Opcode::HelloInfo);
    assert_eq!(decoded, hello);

    let set_manifest = SetManifestRequest {
        manifest: HardwareManifest::teensy41_coela_delta(8),
        persist_to_flash: true,
    };
    let (hdr, decoded, chunks) = send_over_hid_and_decode(
        PacketHeader::control_request(Opcode::SetManifest, 2),
        &set_manifest,
    );
    assert!(chunks >= 2, "manifest should span multiple HID reports");
    assert_eq!(hdr.opcode, Opcode::SetManifest);
    assert_eq!(decoded, set_manifest);

    let mut payload = Vec::<u8, MAX_UPLOAD_CHUNK_BYTES>::new();
    for i in 0..MAX_UPLOAD_CHUNK_BYTES {
        payload.push(u8::try_from((i * 37) % 256).unwrap()).unwrap();
    }
    let upload = ProfileUploadRequest::Data {
        session_id: 9,
        offset: 1024,
        bytes: payload,
    };
    let (hdr, decoded, chunks) = send_over_hid_and_decode(
        PacketHeader::control_request(Opcode::ProfileUpload, 3),
        &upload,
    );
    assert_eq!(chunks, 9);
    assert_eq!(hdr.opcode, Opcode::ProfileUpload);
    assert_eq!(decoded, upload);
}

#[test]
fn golden_wire_vector_hello_info_request() {
    let header = PacketHeader::control_request(Opcode::HelloInfo, 1);
    let body = HelloRequest {
        host_protocol_version: PROTOCOL_VERSION,
    };

    let mut wire = [0u8; 32];
    let len = encode_message(&header, &body, &mut wire).unwrap();

    // 12-byte header + 1-byte postcard payload (0x01) + 2-byte CRC-16 = 15 bytes
    assert_eq!(len, 15);
    let expected_prefix: [u8; 13] = [
        0x10, // Ver=1 | Domain=0 (Control)
        0x01, // Flags=ACK_REQ
        0x01, 0x00, // Opcode=0x0001 (HelloInfo)
        0x00, 0x00, // Src=HOST
        0x01, 0x00, // Dst=HEAD
        0x01, 0x00, // Seq=1
        0x01, 0x00, // PayloadLen=1
        0x01, // Postcard HelloRequest { host_protocol_version: 1 }
    ];
    assert_eq!(&wire[..13], &expected_prefix);

    let expected_crc = PACKET_CRC16.checksum(&expected_prefix).to_le_bytes();
    assert_eq!(&wire[13..15], &expected_crc);

    let (decoded_hdr, decoded_body) = decode_message::<HelloRequest>(&wire[..len]).unwrap();
    assert_eq!(decoded_hdr.opcode, Opcode::HelloInfo);
    assert_eq!(decoded_body, body);
}

#[test]
fn hid_chunk_boundary_lengths_exact_and_adjacent() {
    // Frame sizes around exact multiples of HID_CHUNK_DATA_SIZE (61):
    // 60, 61, 62, 121, 122, 123 bytes.
    let target_frame_lens = [
        HID_CHUNK_DATA_SIZE - 1,
        HID_CHUNK_DATA_SIZE,
        HID_CHUNK_DATA_SIZE + 1,
        HID_CHUNK_DATA_SIZE * 2 - 1,
        HID_CHUNK_DATA_SIZE * 2,
        HID_CHUNK_DATA_SIZE * 2 + 1,
    ];

    for target_len in target_frame_lens {
        let payload_len = target_len - HEADER_SIZE - 2;
        let payload = [0x5Au8; 256];
        let hdr = PacketHeader::control_request(Opcode::PreviewState, 100);
        let mut wire = [0u8; MAX_FRAME_SIZE];
        let actual_len = encode_raw_packet(&hdr, &payload[..payload_len], &mut wire).unwrap();
        assert_eq!(actual_len, target_len);

        let mut rx = HidReassembler::<MAX_FRAME_SIZE>::new();
        let mut got = None;
        for report in HidChunker::new(&wire[..actual_len]).unwrap() {
            if let Some(frame) = rx.push_report(&report).unwrap() {
                got = Some(frame.len());
                assert_eq!(frame, &wire[..actual_len]);
            }
        }
        assert_eq!(got, Some(target_len));
    }
}

#[test]
fn corrupted_bit_inside_hid_chunk_fails_crc_after_reassembly() {
    let hdr = PacketHeader::control_request(Opcode::BootloaderJump, 77);
    let body = BootloaderJumpRequest::armed();
    let mut wire = [0u8; MAX_FRAME_SIZE];
    let len = encode_message(&hdr, &body, &mut wire).unwrap();

    let mut report = HidChunker::new(&wire[..len]).unwrap().next().unwrap();
    // Flip a bit in the payload byte inside the HID report (after 3-byte HID prefix + 12-byte header)
    report[3 + HEADER_SIZE] ^= 0x80;

    let mut rx = HidReassembler::<MAX_FRAME_SIZE>::new();
    let frame = rx.push_report(&report).unwrap().unwrap();
    assert!(matches!(
        decode_message::<BootloaderJumpRequest>(frame),
        Err(ProtocolError::CrcMismatch { .. })
    ));
}
