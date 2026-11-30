//! Owner profile configuration, face asset metadata, and paw button bindings.

use heapless::{String, Vec};
use serde::{Deserialize, Serialize};

use crate::parts::bounded_str;
use crate::types::{
    DEFAULT_POWER_BUDGET_MA, FaceId, MAX_BUTTON_NAME_BYTES, MAX_BUTTONS, MAX_FACE_NAME_BYTES,
    MAX_FACES, MAX_HELMET_NAME_BYTES, Rgb8,
};

/// Current serialized profile schema version stored in flash and `.protoprofile`.
pub const PROFILE_SCHEMA_VERSION: u16 = 1;

/// Default hold duration in milliseconds before a paw button Hold action triggers.
pub const DEFAULT_HOLD_MS: u16 = 450;

/// Built-in 1-bit starter expressions shipped in `ProtoBrain`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuiltInFace {
    Happy,
    Neutral,
    Blush,
    Wink,
    Angry,
    Sleepy,
}

/// Renderer backend kind for a face entry.
///
/// Decouples `ProtoSpeak` asset metadata from the `FaceSource` renderer inside
/// `ProtoBrain` so built-in faces, uploaded multi-color GIFs, and future v2.0
/// procedural/3D faces share one pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssetKind {
    /// Built-in 1-bit animated starter face tinted with `Rgb8`.
    BuiltIn1Bit(BuiltInFace),
    /// Palette-indexed multi-color PNG/GIF sprite animation.
    IndexedSprite,
    /// Direct 16-bit `RGB565` multi-color sprite animation.
    Rgb565Sprite,
    /// Procedural 2D effect renderer (reserved for v2.0).
    Procedural2D,
    /// Real-time 3D blendshape mesh renderer (reserved for v2.0).
    Blendshape3D,
}

/// Metadata for a single expression/face in a profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FaceEntry {
    pub id: FaceId,
    pub name: String<MAX_FACE_NAME_BYTES>,
    pub asset_kind: AssetKind,
    pub tint: Rgb8,
    pub mirror_panels: bool,
    pub fps: u8,
    pub frame_count: u16,
    /// Byte offset inside the profile asset blob (0 for built-in faces).
    pub data_offset: u32,
    /// Byte length inside the profile asset blob (0 for built-in faces).
    pub data_len: u32,
}

/// Action executed on a paw button Tap or Hold event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ButtonAction {
    #[default]
    None,
    /// Permanently switches active expression to `FaceId`.
    SetFace(FaceId),
    /// Temporarily shows `FaceId` while held, reverting on release.
    TemporaryFace(FaceId),
    /// Advances to the next expression in the profile.
    CycleFaceNext,
    /// Steps back to the previous expression in the profile.
    CycleFacePrev,
    /// Toggles dimmed brightness mode.
    ToggleDim,
    /// Toggles panel horizontal mirroring.
    ToggleMirror,
    /// Invokes a generic `ProtoPart` action (bridges buttons to modular parts).
    PartAction {
        part_id: u8,
        action_id: u8,
        param: u16,
    },
}

/// Configuration for one wired paw button (`0..8`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonConfig {
    pub index: u8,
    pub name: String<MAX_BUTTON_NAME_BYTES>,
    pub tap: ButtonAction,
    pub hold: ButtonAction,
    pub hold_ms: u16,
}

/// Complete active owner profile stored in RAM, A/B flash, and Factory Snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileConfig {
    pub schema_version: u16,
    pub helmet_name: String<MAX_HELMET_NAME_BYTES>,
    pub active_face: FaceId,
    pub global_tint: Rgb8,
    pub brightness: u8,
    pub power_budget_ma: u16,
    pub faces: Vec<FaceEntry, MAX_FACES>,
    pub buttons: Vec<ButtonConfig, MAX_BUTTONS>,
}

impl ProfileConfig {
    /// Returns a sensible factory starter profile with 3 built-in faces and
    /// 4 mapped paw buttons.
    pub fn default_starter() -> Self {
        let mut faces = Vec::new();
        for (id, name, preset) in [
            (0, "Happy", BuiltInFace::Happy),
            (1, "Neutral", BuiltInFace::Neutral),
            (2, "Blush", BuiltInFace::Blush),
        ] {
            let _ = faces.push(FaceEntry {
                id: FaceId(id),
                name: bounded_str(name),
                asset_kind: AssetKind::BuiltIn1Bit(preset),
                tint: Rgb8::CYAN,
                mirror_panels: true,
                fps: 12,
                frame_count: 1,
                data_offset: 0,
                data_len: 0,
            });
        }

        let mut buttons = Vec::new();
        for (idx, name, tap, hold) in [
            (
                0,
                "Paw L1",
                ButtonAction::SetFace(FaceId(0)),
                ButtonAction::TemporaryFace(FaceId(2)),
            ),
            (
                1,
                "Paw L2",
                ButtonAction::SetFace(FaceId(1)),
                ButtonAction::ToggleDim,
            ),
            (
                2,
                "Paw L3",
                ButtonAction::CycleFaceNext,
                ButtonAction::CycleFacePrev,
            ),
            (
                3,
                "Paw L4",
                ButtonAction::SetFace(FaceId(2)),
                ButtonAction::ToggleMirror,
            ),
        ] {
            let _ = buttons.push(ButtonConfig {
                index: idx,
                name: bounded_str(name),
                tap,
                hold,
                hold_ms: DEFAULT_HOLD_MS,
            });
        }

        Self {
            schema_version: PROFILE_SCHEMA_VERSION,
            helmet_name: bounded_str("ProtoStack"),
            active_face: FaceId(0),
            global_tint: Rgb8::CYAN,
            brightness: 180,
            power_budget_ma: DEFAULT_POWER_BUDGET_MA,
            faces,
            buttons,
        }
    }
}
