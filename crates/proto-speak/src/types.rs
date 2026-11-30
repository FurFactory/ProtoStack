//! Core primitive types, bounded capacity constants, and capability bitflags
//! shared across `ProtoSpeak` messages.

use bitflags::bitflags;
use serde::{Deserialize, Serialize};

/// Maximum UTF-8 byte length for a helmet display name.
pub const MAX_HELMET_NAME_BYTES: usize = 24;

/// Maximum UTF-8 byte length for a face/expression display name.
pub const MAX_FACE_NAME_BYTES: usize = 20;

/// Maximum UTF-8 byte length for a paw button display name.
pub const MAX_BUTTON_NAME_BYTES: usize = 16;

/// Maximum UTF-8 byte length for a `ProtoPart` display name.
pub const MAX_PART_NAME_BYTES: usize = 24;

/// Maximum UTF-8 byte length for event, action, and control labels.
pub const MAX_LABEL_BYTES: usize = 20;

/// Maximum wired paw buttons supported in v1.0 (`0..8`).
pub const MAX_BUTTONS: usize = 8;

/// Maximum expressions/faces stored in a v1.0 profile.
pub const MAX_FACES: usize = 16;

/// Maximum chained HUB75 panels described in a hardware manifest.
pub const MAX_PANELS: usize = 4;

/// Maximum `ProtoPart` entries tracked in the v1.0 registry.
pub const MAX_PARTS: usize = 8;

/// Maximum retained fault entries returned by `GET_FAULT_LOG`.
pub const MAX_FAULT_ENTRIES: usize = 8;

/// Maximum pin assignments in a single `HardwareManifest`.
pub const MAX_PIN_ASSIGNMENTS: usize = 32;

/// Minimum allowed 5V LED current budget (mA).
pub const MIN_POWER_BUDGET_MA: u16 = 500;

/// Maximum allowed 5V LED current budget (mA).
pub const MAX_POWER_BUDGET_MA: u16 = 20_000;

/// Default 5V LED current budget (3.0 A typical USB power bank).
pub const DEFAULT_POWER_BUDGET_MA: u16 = 3_000;

/// Semantic firmware version reported in `HELLO_INFO`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemVer {
    pub major: u8,
    pub minor: u8,
    pub patch: u8,
}

impl SemVer {
    /// Creates a new semantic version triplet.
    pub const fn new(major: u8, minor: u8, patch: u8) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

/// 24-bit sRGB color triplet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rgb8 {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb8 {
    pub const BLACK: Self = Self::new(0, 0, 0);
    pub const WHITE: Self = Self::new(255, 255, 255);
    pub const CYAN: Self = Self::new(56, 189, 248);

    /// Creates an RGB color triplet.
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// Stable identifier for an expression/face within a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct FaceId(pub u8);

/// Target hardware platform running `ProtoBrain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum McuKind {
    /// Browser WASM or host simulator backend.
    Simulator,
    /// PJRC Teensy 4.1 (NXP i.MX RT1062 Cortex-M7).
    Teensy41,
    /// Espressif ESP32-S3 (planned v1.1+).
    Esp32S3,
    /// Linux single-board computer such as Raspberry Pi / `OrangePi` (planned v2.0+).
    LinuxSbc,
}

/// Built-in hardware wiring presets selectable in `/builder`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BoardPreset {
    /// Phase 1/2 breadboard setup (`Teensy 4.1` + `2x SN74HCT245N` + 0-8 buttons).
    Teensy41Breadboard,
    /// Pixelmatix `SmartLED` Shield V5 pinout for Teensy 4.1.
    Teensy41SmartLedV5,
    /// Coela `ProtoTracer` Delta shield pinout (`RBG` + `FM6126A`).
    Teensy41CoelaDelta,
    /// User-defined custom pin mapping created in `/builder`.
    Custom,
}

bitflags! {
    /// Feature capability bitflags advertised in `HELLO_INFO`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
    #[serde(transparent)]
    pub struct CapabilityFlags: u32 {
        /// Streams live visor state/frames over USB for PC monitor mirroring.
        const VISOR_MIRROR = 1 << 0;
        /// Drives physical HUB75 RGB LED panels directly.
        const PHYSICAL_HUB75 = 1 << 1;
        /// Supports 0-8 wired paw/chin GPIO buttons.
        const BUTTON_BANK = 1 << 2;
        /// Supports atomic A/B ping-pong flash commits.
        const FLASH_AB_SLOTS = 1 << 3;
        /// Supports saving and restoring a Factory Snapshot.
        const FACTORY_SNAPSHOT = 1 << 4;
        /// Supports software reboot into USB bootloader (`BOOTLOADER_JUMP`).
        const BOOTLOADER_JUMP = 1 << 5;
        /// Retains a ring buffer of fault/brownout entries (`GET_FAULT_LOG`).
        const FAULT_LOG = 1 << 6;
        /// Supports boop proximity/touch sensing (v1.1).
        const BOOP_SENSOR = 1 << 7;
        /// Supports 5V PWM cooling fan control (v1.1).
        const COOLING_FAN = 1 << 8;
        /// Supports wired Domain 1 intra-suit bus (v1.2).
        const WIRED_SUIT_BUS = 1 << 9;
        /// Supports encrypted wireless Domain 1 intra-suit mesh (v1.3).
        const WIRELESS_SUIT_MESH = 1 << 10;
    }
}
