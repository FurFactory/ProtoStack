use heapless::Vec;
use proto_speak::{
    AckStatus, AssetKind, BoardPreset, BootloaderJumpRequest, CapabilityFlags, CommitFlashRequest,
    CommitFlashResponse, FaceId, FaultCode, FaultEntry, FaultLogResponse, FlashSlot,
    HardwareManifest, HelloRequest, HelloResponse, MAX_FRAME_SIZE, MAX_UPLOAD_CHUNK_BYTES, McuKind,
    NodeId, Opcode, PROTOCOL_VERSION, PacketHeader, PanelIdentifyRequest, PreviewStateRequest,
    ProfileConfig, ProfileUploadRequest, ProtoPartDescriptor, Rgb8, SOCIAL_BEACON_BYTES, SemVer,
    SetManifestRequest, SnapshotCommand, SnapshotResponse, SocialBeacon, StatusCode,
    TelemetryFrame, TelemetrySubRequest, UploadAck, UploadTarget, VirtualButtonEvent,
    decode_message, encode_message,
};

fn assert_round_trip<T>(header: PacketHeader, body: &T) -> usize
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + core::fmt::Debug,
{
    let mut wire = [0u8; MAX_FRAME_SIZE];
    let len = encode_message(&header, body, &mut wire).unwrap();
    assert!(len <= MAX_FRAME_SIZE);
    let (decoded_hdr, decoded_body) = decode_message::<T>(&wire[..len]).unwrap();
    assert_eq!(decoded_hdr.opcode, header.opcode);
    assert_eq!(decoded_hdr.seq, header.seq);
    assert_eq!(decoded_hdr.flags, header.flags);
    assert_eq!(&decoded_body, body);
    len
}

#[test]
fn hello_info_and_manifest_messages_round_trip() {
    assert_round_trip(
        PacketHeader::control_request(Opcode::HelloInfo, 1),
        &HelloRequest {
            host_protocol_version: PROTOCOL_VERSION,
        },
    );

    let mut parts = Vec::new();
    parts
        .push(ProtoPartDescriptor::visor(0, NodeId::HEAD))
        .unwrap();
    parts
        .push(ProtoPartDescriptor::button_bank(1, NodeId::HEAD))
        .unwrap();

    let hello_resp = HelloResponse {
        firmware_version: SemVer::new(0, 1, 0),
        protocol_version: PROTOCOL_VERSION,
        mcu: McuKind::Teensy41,
        preset: BoardPreset::Teensy41Breadboard,
        capabilities: CapabilityFlags::VISOR_MIRROR
            | CapabilityFlags::BUTTON_BANK
            | CapabilityFlags::FLASH_AB_SLOTS
            | CapabilityFlags::FACTORY_SNAPSHOT
            | CapabilityFlags::BOOTLOADER_JUMP
            | CapabilityFlags::FAULT_LOG,
        max_packet_size: u16::try_from(MAX_FRAME_SIZE).unwrap(),
        flash_slot_bytes: 512 * 1024,
        parts,
    };
    let hello_len = assert_round_trip(
        PacketHeader::control_response(Opcode::HelloInfo, 1),
        &hello_resp,
    );
    assert!(
        hello_len < 300,
        "HelloResponse stayed compact ({hello_len} B)"
    );

    let manifest = HardwareManifest::teensy41_breadboard(8);
    assert_round_trip(
        PacketHeader::control_response(Opcode::GetManifest, 2),
        &manifest,
    );

    assert_round_trip(
        PacketHeader::control_request(Opcode::SetManifest, 3),
        &SetManifestRequest {
            manifest,
            persist_to_flash: true,
        },
    );
    assert_round_trip(
        PacketHeader::control_response(Opcode::SetManifest, 3),
        &AckStatus::ok(),
    );
}

#[test]
fn preview_and_upload_messages_round_trip() {
    assert_round_trip(
        PacketHeader::control_request(Opcode::PreviewState, 10),
        &PreviewStateRequest {
            active_face: Some(FaceId(2)),
            global_tint: Some(Rgb8::new(100, 255, 180)),
            brightness: Some(200),
            mirror_panels: Some(true),
            power_budget_ma: Some(2500),
            virtual_button: Some(VirtualButtonEvent {
                index: 1,
                pressed: true,
            }),
        },
    );

    // Full 512-byte upload chunk must fit comfortably inside MAX_FRAME_SIZE
    let mut chunk = Vec::<u8, MAX_UPLOAD_CHUNK_BYTES>::new();
    chunk.resize(MAX_UPLOAD_CHUNK_BYTES, 0xA5).unwrap();
    assert_round_trip(
        PacketHeader::control_request(Opcode::ProfileUpload, 11),
        &ProfileUploadRequest::Begin {
            session_id: 7,
            total_bytes: 4096,
            asset_kind: AssetKind::IndexedSprite,
            target: UploadTarget::FaceAsset {
                face_id: FaceId(3),
                width: 128,
                height: 32,
                frame_count: 12,
                fps: 24,
            },
            crc32: 0xDEAD_BEEF,
        },
    );
    assert_round_trip(
        PacketHeader::control_request(Opcode::ProfileUpload, 12),
        &ProfileUploadRequest::Data {
            session_id: 7,
            offset: 512,
            bytes: chunk,
        },
    );
    assert_round_trip(
        PacketHeader::control_response(Opcode::ProfileUpload, 12),
        &UploadAck {
            session_id: 7,
            next_offset: 1024,
            status: StatusCode::Ok,
        },
    );
}

#[test]
fn flash_snapshot_telemetry_faults_and_bootloader_round_trip() {
    assert_round_trip(
        PacketHeader::control_request(Opcode::CommitFlash, 13),
        &CommitFlashRequest {
            expected_generation: Some(4),
        },
    );
    assert_round_trip(
        PacketHeader::control_response(Opcode::CommitFlash, 13),
        &CommitFlashResponse {
            status: StatusCode::Ok,
            active_slot: FlashSlot::SlotB,
            generation: 5,
        },
    );

    assert_round_trip(
        PacketHeader::control_request(Opcode::SnapshotCtrl, 14),
        &SnapshotCommand::RestoreFactory,
    );
    assert_round_trip(
        PacketHeader::control_response(Opcode::SnapshotCtrl, 14),
        &SnapshotResponse {
            status: StatusCode::Ok,
            has_factory_snapshot: true,
            active_generation: 1,
        },
    );

    assert_round_trip(
        PacketHeader::control_request(Opcode::TelemetrySub, 15),
        &TelemetrySubRequest {
            enabled: true,
            interval_ms: 50,
            include_visor_mirror: true,
        },
    );
    assert_round_trip(
        PacketHeader::control_push(Opcode::TelemetrySub, 16),
        &TelemetryFrame {
            uptime_ms: 12_345,
            active_face: FaceId(0),
            button_mask: 0b0000_0101,
            estimated_ma: 1450,
            budget_ma: 3000,
            brightness_requested: 220,
            brightness_effective: 195,
            fps: 60,
            dirty_ram: true,
            visor_frame_seq: 42,
        },
    );

    assert_round_trip(
        PacketHeader::control_request(Opcode::PanelIdentify, 17),
        &PanelIdentifyRequest {
            panel_index: Some(0),
            duration_ms: 3000,
        },
    );

    let mut entries = Vec::new();
    entries
        .push(FaultEntry {
            uptime_ms: 900,
            code: FaultCode::Brownout,
            detail: 4200,
        })
        .unwrap();
    assert_round_trip(
        PacketHeader::control_response(Opcode::GetFaultLog, 18),
        &FaultLogResponse { entries },
    );

    let jump = BootloaderJumpRequest::armed();
    assert!(jump.is_valid());
    assert!(!(BootloaderJumpRequest { magic: 0 }).is_valid());
    assert_round_trip(
        PacketHeader::control_request(Opcode::BootloaderJump, 19),
        &jump,
    );
}

#[test]
fn default_starter_profile_serializes_within_frame_budget() {
    let profile = ProfileConfig::default_starter();
    assert_eq!(profile.faces.len(), 3);
    assert_eq!(profile.buttons.len(), 4);

    let mut buf = [0u8; MAX_FRAME_SIZE];
    let encoded = postcard::to_slice(&profile, &mut buf).unwrap();
    let decoded: ProfileConfig = postcard::from_bytes(encoded).unwrap();
    assert_eq!(decoded, profile);
}

#[test]
fn social_beacon_packs_to_exact_24_bytes() {
    let mut name = [0u8; 16];
    name[..5].copy_from_slice(b"Proto");
    let beacon = SocialBeacon {
        session_id: [0x11, 0x22, 0x33, 0x44],
        primary_color: Rgb8::CYAN,
        mood_tag: 2,
        display_name: name,
    };

    let raw = beacon.to_bytes();
    assert_eq!(raw.len(), SOCIAL_BEACON_BYTES);
    assert_eq!(SocialBeacon::from_bytes(&raw), beacon);
}
