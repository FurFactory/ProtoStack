use proto_speak::{
    HardwareManifest, ManifestError, McuKind, NodeId, PartKind, PinAssignment, PinSignal,
    ProtoPartDescriptor,
};

#[test]
fn v1_default_parts_populate_cleanly() {
    let visor = ProtoPartDescriptor::visor(0, NodeId::HEAD);
    assert_eq!(visor.kind, PartKind::Visor);
    assert_eq!(visor.actions.len(), 3);
    assert_eq!(visor.controls.len(), 2);

    let buttons = ProtoPartDescriptor::button_bank(1, NodeId::HEAD);
    assert_eq!(buttons.kind, PartKind::ButtonBank);
    assert_eq!(buttons.events.len(), 3);
}

#[test]
fn all_builtin_presets_validate() {
    for count in 0..=8 {
        HardwareManifest::teensy41_breadboard(count)
            .validate()
            .unwrap();
        HardwareManifest::teensy41_smartled_v5(count)
            .validate()
            .unwrap();
        HardwareManifest::teensy41_coela_delta(count)
            .validate()
            .unwrap();
    }
    HardwareManifest::simulator().validate().unwrap();
}

#[test]
fn rejects_duplicate_pins_and_signals() {
    let mut dup_pin = HardwareManifest::teensy41_breadboard(2);
    dup_pin
        .pins
        .push(PinAssignment {
            pin: 14,
            signal: PinSignal::PawButton(3),
        })
        .unwrap();
    assert_eq!(
        dup_pin.validate(),
        Err(ManifestError::DuplicatePin { pin: 14 })
    );

    let mut dup_sig = HardwareManifest::teensy41_breadboard(2);
    dup_sig
        .pins
        .push(PinAssignment {
            pin: 30,
            signal: PinSignal::PawButton(0),
        })
        .unwrap();
    assert_eq!(
        dup_sig.validate(),
        Err(ManifestError::DuplicateSignal {
            signal: PinSignal::PawButton(0)
        })
    );
}

#[test]
fn rejects_out_of_range_teensy_pin_and_unsafe_fm6126a_latch() {
    let mut bad_pin = HardwareManifest::teensy41_breadboard(0);
    bad_pin
        .pins
        .push(PinAssignment {
            pin: 42,
            signal: PinSignal::PawButton(0),
        })
        .unwrap();
    assert_eq!(
        bad_pin.validate(),
        Err(ManifestError::PinOutOfRange {
            mcu: McuKind::Teensy41,
            pin: 42
        })
    );

    let mut bad_latch = HardwareManifest::teensy41_coela_delta(0);
    bad_latch.display.latch_ns = 160;
    assert_eq!(bad_latch.validate(), Err(ManifestError::InvalidLatchTiming));
}

#[test]
fn breadboard_preset_keeps_teensy_i2c0_free_for_v1_1_boop() {
    let manifest = HardwareManifest::teensy41_breadboard(8);
    assert!(
        manifest.pins.iter().all(|p| p.pin != 18 && p.pin != 19),
        "pins 18 (SDA0) and 19 (SCL0) must stay free by default"
    );
}
