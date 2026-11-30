//! Self-describing `ProtoPart` hardware descriptors.
//!
//! Every hardware attachment (`Visor` and `ButtonBank` in v1.0; `BoopSensor` and
//! `CoolingFan` in v1.1; custom tails, wings, chest panels, or props over wired
//! or wireless Domain 1 in v1.2+) describes its events, actions, and UI controls
//! using [`ProtoPartDescriptor`] so `ProtoBrain` and `ProtoUI` can integrate new
//! parts without hardcoding every accessory.

use heapless::{String, Vec};
use serde::{Deserialize, Serialize};

use crate::packet::NodeId;
use crate::types::{MAX_LABEL_BYTES, MAX_PART_NAME_BYTES};

/// Maximum events declared by a single `ProtoPart`.
pub const MAX_PART_EVENTS: usize = 4;

/// Maximum actions declared by a single `ProtoPart`.
pub const MAX_PART_ACTIONS: usize = 4;

/// Maximum generic UI controls declared by a single `ProtoPart`.
pub const MAX_PART_CONTROLS: usize = 4;

/// High-level category of a `ProtoPart`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartKind {
    /// Primary LED visor display.
    Visor,
    /// Bank of 1-8 wired or remote paw/chin buttons.
    ButtonBank,
    /// Proximity or capacitive touch boop sensor (v1.1+).
    BoopSensor,
    /// PWM cooling fan (v1.1+).
    CoolingFan,
    /// Auxiliary LED zone (cheeks, ears, tail, chest, wings).
    LightZone,
    /// Generic sensor module (IMU, ambient light, mic, voltage).
    Sensor,
    /// Community-built custom accessory (v1.2+).
    Custom,
}

/// Typed value shape carried by a part event or action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignalValueKind {
    /// No payload value (trigger pulse).
    Unit,
    /// Boolean active/inactive state.
    Bool,
    /// Unsigned 8-bit scalar (e.g. button index, face ID, percentage).
    U8,
    /// Unsigned 16-bit scalar (e.g. millimeter distance, RPM, mA).
    U16,
    /// Signed 16-bit scalar (e.g. tilt angle, temperature).
    I16,
    /// 24-bit RGB color.
    Rgb8,
}

/// An event a `ProtoPart` can emit to `ProtoBrain` (e.g. `ButtonTapped(u8)`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartEventDescriptor {
    pub id: u8,
    pub name: String<MAX_LABEL_BYTES>,
    pub value_kind: SignalValueKind,
}

/// An action a `ProtoPart` accepts from `ProtoBrain` (e.g. `SetColor(Rgb8)`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartActionDescriptor {
    pub id: u8,
    pub name: String<MAX_LABEL_BYTES>,
    pub value_kind: SignalValueKind,
}

/// Simple UI widget hint allowing `ProtoUI` to render controls for unknown parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlWidget {
    Toggle,
    Slider { min: i16, max: i16, step: u16 },
    ColorPicker,
    Dropdown { option_count: u8 },
}

/// A generic UI control exposed by a `ProtoPart`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartControlDescriptor {
    pub id: u8,
    pub label: String<MAX_LABEL_BYTES>,
    pub widget: ControlWidget,
}

/// Self-describing metadata for one modular hardware attachment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtoPartDescriptor {
    pub part_id: u8,
    pub node_id: NodeId,
    pub display_name: String<MAX_PART_NAME_BYTES>,
    pub kind: PartKind,
    pub events: Vec<PartEventDescriptor, MAX_PART_EVENTS>,
    pub actions: Vec<PartActionDescriptor, MAX_PART_ACTIONS>,
    pub controls: Vec<PartControlDescriptor, MAX_PART_CONTROLS>,
}

pub(crate) fn bounded_str<const N: usize>(text: &str) -> String<N> {
    let mut out = String::new();
    for ch in text.chars() {
        if out.push(ch).is_err() {
            break;
        }
    }
    out
}

impl ProtoPartDescriptor {
    /// Builds the standard v1.0 `Visor` part descriptor.
    pub fn visor(part_id: u8, node_id: NodeId) -> Self {
        let mut actions = Vec::new();
        let _ = actions.push(PartActionDescriptor {
            id: 0,
            name: bounded_str("SetFace"),
            value_kind: SignalValueKind::U8,
        });
        let _ = actions.push(PartActionDescriptor {
            id: 1,
            name: bounded_str("SetTint"),
            value_kind: SignalValueKind::Rgb8,
        });
        let _ = actions.push(PartActionDescriptor {
            id: 2,
            name: bounded_str("SetBrightness"),
            value_kind: SignalValueKind::U8,
        });

        let mut controls = Vec::new();
        let _ = controls.push(PartControlDescriptor {
            id: 0,
            label: bounded_str("Brightness"),
            widget: ControlWidget::Slider {
                min: 0,
                max: 255,
                step: 1,
            },
        });
        let _ = controls.push(PartControlDescriptor {
            id: 1,
            label: bounded_str("Visor Tint"),
            widget: ControlWidget::ColorPicker,
        });

        Self {
            part_id,
            node_id,
            display_name: bounded_str("Visor"),
            kind: PartKind::Visor,
            events: Vec::new(),
            actions,
            controls,
        }
    }

    /// Builds the standard v1.0 `ButtonBank` part descriptor.
    pub fn button_bank(part_id: u8, node_id: NodeId) -> Self {
        let mut events = Vec::new();
        let _ = events.push(PartEventDescriptor {
            id: 0,
            name: bounded_str("ButtonTapped"),
            value_kind: SignalValueKind::U8,
        });
        let _ = events.push(PartEventDescriptor {
            id: 1,
            name: bounded_str("ButtonHeld"),
            value_kind: SignalValueKind::U8,
        });
        let _ = events.push(PartEventDescriptor {
            id: 2,
            name: bounded_str("ButtonReleased"),
            value_kind: SignalValueKind::U8,
        });

        Self {
            part_id,
            node_id,
            display_name: bounded_str("Paw Buttons"),
            kind: PartKind::ButtonBank,
            events,
            actions: Vec::new(),
            controls: Vec::new(),
        }
    }
}
