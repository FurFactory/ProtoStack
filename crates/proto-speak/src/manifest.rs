//! Hardware manifest, HUB75 display timing/geometry, Teensy 4.1 board presets,
//! and strict pin-safety validation.

use heapless::Vec;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::types::{
    BoardPreset, DEFAULT_POWER_BUDGET_MA, MAX_BUTTONS, MAX_PANELS, MAX_PIN_ASSIGNMENTS,
    MAX_POWER_BUDGET_MA, MIN_POWER_BUDGET_MA, McuKind,
};

/// Highest exposed digital GPIO pin index on PJRC Teensy 4.1 (`0..=41`).
pub const TEENSY41_MAX_PIN: u8 = 41;

/// Highest exposed GPIO pin index on ESP32-S3 (`0..=48`).
pub const ESP32S3_MAX_PIN: u8 = 48;

/// RGB sub-pixel wiring order for HUB75 LED matrix panels.
///
/// Runtime-configurable so `RBG` or `BGR` panels never require firmware edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ColorOrder {
    #[default]
    Rgb,
    Rbg,
    Bgr,
    Grb,
    Gbr,
    Brg,
}

/// Shift-register driver IC variant on HUB75 panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PanelDriver {
    /// Standard DP5020B / ICN2037S shift registers.
    #[default]
    Standard,
    /// FM6126A panels requiring init register sequence and <=150 ns latch pulse.
    Fm6126a,
}

/// Per-panel physical mounting rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PanelRotation {
    #[default]
    Deg0,
    Deg90,
    Deg180,
    Deg270,
}

/// Geometry and orientation for one physical panel in the HUB75 chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PanelConfig {
    pub chain_index: u8,
    pub rotation: PanelRotation,
    pub flip_x: bool,
    pub flip_y: bool,
}

/// Logical visor dimensions plus HUB75 electrical/timing parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayLayout {
    pub width: u16,
    pub height: u16,
    pub panel_width: u16,
    pub panel_height: u16,
    /// Multiplex scan ratio denominator (e.g. `16` for 1/16 scan).
    pub scan_rate: u8,
    pub color_order: ColorOrder,
    pub driver: PanelDriver,
    /// Teensy 4.1 `FlexIO` clock divider on 480 MHz PLL3 (`26` = 18.462 MHz).
    pub clock_divider: u8,
    /// Latch pulse width in nanoseconds (`100` ns safe for both DP5020B and FM6126A).
    pub latch_ns: u16,
    /// Latch-to-clock DMA guard delay in nanoseconds (`400` ns verified default).
    pub latch_to_clock_ns: u16,
    pub panels: Vec<PanelConfig, MAX_PANELS>,
}

impl DisplayLayout {
    /// Standard dual `64x32` P3 (1/16 scan) Protogen visor (`128x32` logical).
    pub fn dual_64x32(color_order: ColorOrder, driver: PanelDriver) -> Self {
        let mut panels = Vec::new();
        let _ = panels.push(PanelConfig {
            chain_index: 0,
            rotation: PanelRotation::Deg0,
            flip_x: false,
            flip_y: false,
        });
        let _ = panels.push(PanelConfig {
            chain_index: 1,
            rotation: PanelRotation::Deg0,
            flip_x: false,
            flip_y: false,
        });

        Self {
            width: 128,
            height: 32,
            panel_width: 64,
            panel_height: 32,
            scan_rate: 16,
            color_order,
            driver,
            clock_divider: 26,
            latch_ns: 100,
            latch_to_clock_ns: 400,
            panels,
        }
    }
}

/// Logical electrical signal assigned to a physical MCU pin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PinSignal {
    Hub75R1,
    Hub75G1,
    Hub75B1,
    Hub75R2,
    Hub75G2,
    Hub75B2,
    Hub75AddrA,
    Hub75AddrB,
    Hub75AddrC,
    Hub75AddrD,
    Hub75AddrE,
    Hub75Clk,
    Hub75Lat,
    Hub75Oe,
    /// `SmartLED` Shield V5 APA102 clock / buffer helper.
    ApaClk,
    /// `SmartLED` Shield V5 APA102 data / buffer helper.
    ApaData,
    /// `SmartLED` Shield V5 level-shifter output enable.
    PanelEnable,
    /// Wired paw/chin button `0..8` (active-low with internal pull-up).
    PawButton(u8),
    /// Reserved v1.1 digital boop input.
    BoopDigital,
    /// Reserved v1.1 I2C SDA line.
    I2cSda,
    /// Reserved v1.1 I2C SCL line.
    I2cScl,
    /// Reserved v1.1 5V cooling fan PWM output.
    FanPwm,
    /// Reserved v1.1 cooling fan tachometer input.
    FanTach,
    /// Reserved v1.1 auxiliary WS2812B LED data line.
    AuxWs2812,
}

/// Binding of one physical MCU pin number to one logical [`PinSignal`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinAssignment {
    pub pin: u8,
    pub signal: PinSignal,
}

/// Validation failure returned by [`HardwareManifest::validate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ManifestError {
    #[error("display dimensions must be non-zero")]
    InvalidDisplayDimensions,
    #[error("display must declare at least one panel")]
    EmptyPanelList,
    #[error("unsupported HUB75 scan rate 1/{0}")]
    InvalidScanRate(u8),
    #[error("invalid HUB75 clock divider {0}")]
    InvalidClockDivider(u8),
    #[error("invalid HUB75 latch timing")]
    InvalidLatchTiming,
    #[error("button count {count} exceeds maximum {max}")]
    TooManyButtons { count: u8, max: u8 },
    #[error("power budget {ma} mA out of allowed range {min}..={max}")]
    PowerBudgetOutOfRange { ma: u16, min: u16, max: u16 },
    #[error("pin {pin} is out of valid GPIO range for {mcu:?}")]
    PinOutOfRange { mcu: McuKind, pin: u8 },
    #[error("pin {pin} is assigned to multiple signals")]
    DuplicatePin { pin: u8 },
    #[error("signal {signal:?} is assigned to multiple pins")]
    DuplicateSignal { signal: PinSignal },
    #[error("paw button index {index} out of range 0..{max}")]
    ButtonIndexOutOfRange { index: u8, max: u8 },
}

/// Complete device hardware description exchanged via `GET_MANIFEST` / `SET_MANIFEST`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareManifest {
    pub preset: BoardPreset,
    pub mcu: McuKind,
    pub display: DisplayLayout,
    pub button_count: u8,
    pub power_budget_ma: u16,
    pub pins: Vec<PinAssignment, MAX_PIN_ASSIGNMENTS>,
}

/// Default Teensy 4.1 paw button pins on the breadboard preset.
///
/// Intentionally skips pins `18` (`SDA0`) and `19` (`SCL0`) so v1.1 I2C sensors
/// (`APDS-9960` boop) plug in without rewiring any v1.0 buttons.
pub const TEENSY41_BREADBOARD_BUTTON_PINS: [u8; MAX_BUTTONS] = [14, 15, 16, 17, 20, 21, 22, 23];

/// Default Teensy 4.1 paw button pins on `SmartLED` Shield V5 (skips pin 22 `APA_EN`
/// and pins 18/19 `I2C0`).
pub const TEENSY41_SMARTLED_BUTTON_PINS: [u8; MAX_BUTTONS] = [14, 15, 16, 17, 20, 21, 23, 28];

impl HardwareManifest {
    /// Phase 1 / Phase 2 Teensy 4.1 breadboard preset (`2x SN74HCT245N` + 0-8 buttons).
    pub fn teensy41_breadboard(button_count: u8) -> Self {
        let clamped_buttons = usize::from(button_count).min(MAX_BUTTONS);
        let mut pins = Vec::new();
        for (pin, signal) in [
            (2, PinSignal::Hub75Oe),
            (3, PinSignal::Hub75Lat),
            (6, PinSignal::Hub75R1),
            (7, PinSignal::Hub75Clk),
            (9, PinSignal::Hub75G1),
            (10, PinSignal::Hub75B1),
            (11, PinSignal::Hub75G2),
            (12, PinSignal::Hub75R2),
            (13, PinSignal::Hub75B2),
            (24, PinSignal::Hub75AddrA),
            (25, PinSignal::Hub75AddrB),
            (26, PinSignal::Hub75AddrC),
            (27, PinSignal::Hub75AddrD),
        ] {
            let _ = pins.push(PinAssignment { pin, signal });
        }
        for (idx, &pin) in TEENSY41_BREADBOARD_BUTTON_PINS[..clamped_buttons]
            .iter()
            .enumerate()
        {
            if let Ok(button_idx) = u8::try_from(idx) {
                let _ = pins.push(PinAssignment {
                    pin,
                    signal: PinSignal::PawButton(button_idx),
                });
            }
        }

        Self {
            preset: BoardPreset::Teensy41Breadboard,
            mcu: McuKind::Teensy41,
            display: DisplayLayout::dual_64x32(ColorOrder::Rgb, PanelDriver::Standard),
            button_count: u8::try_from(clamped_buttons).unwrap_or(0),
            power_budget_ma: DEFAULT_POWER_BUDGET_MA,
            pins,
        }
    }

    /// Pixelmatix `SmartLED` Shield V5 preset for Teensy 4.1.
    pub fn teensy41_smartled_v5(button_count: u8) -> Self {
        let clamped_buttons = usize::from(button_count).min(MAX_BUTTONS);
        let mut pins = Vec::new();
        for (pin, signal) in [
            (2, PinSignal::Hub75Oe),
            (3, PinSignal::Hub75Lat),
            (4, PinSignal::ApaClk),
            (5, PinSignal::ApaData),
            (6, PinSignal::Hub75R1),
            (7, PinSignal::Hub75Clk),
            (9, PinSignal::Hub75G1),
            (10, PinSignal::Hub75B1),
            (11, PinSignal::Hub75G2),
            (12, PinSignal::Hub75R2),
            (13, PinSignal::Hub75B2),
            (22, PinSignal::PanelEnable),
        ] {
            let _ = pins.push(PinAssignment { pin, signal });
        }
        for (idx, &pin) in TEENSY41_SMARTLED_BUTTON_PINS[..clamped_buttons]
            .iter()
            .enumerate()
        {
            if let Ok(button_idx) = u8::try_from(idx) {
                let _ = pins.push(PinAssignment {
                    pin,
                    signal: PinSignal::PawButton(button_idx),
                });
            }
        }

        Self {
            preset: BoardPreset::Teensy41SmartLedV5,
            mcu: McuKind::Teensy41,
            display: DisplayLayout::dual_64x32(ColorOrder::Rgb, PanelDriver::Standard),
            button_count: u8::try_from(clamped_buttons).unwrap_or(0),
            power_budget_ma: DEFAULT_POWER_BUDGET_MA,
            pins,
        }
    }

    /// Coela `ProtoTracer` Delta shield preset (`RBG` color order + `FM6126A`).
    pub fn teensy41_coela_delta(button_count: u8) -> Self {
        let mut manifest = Self::teensy41_smartled_v5(button_count);
        manifest.preset = BoardPreset::Teensy41CoelaDelta;
        manifest.display = DisplayLayout::dual_64x32(ColorOrder::Rbg, PanelDriver::Fm6126a);
        manifest
    }

    /// Browser/host simulator preset (no hardware pins required, 8 virtual buttons).
    pub fn simulator() -> Self {
        Self {
            preset: BoardPreset::Teensy41Breadboard,
            mcu: McuKind::Simulator,
            display: DisplayLayout::dual_64x32(ColorOrder::Rgb, PanelDriver::Standard),
            button_count: u8::try_from(MAX_BUTTONS).unwrap_or(8),
            power_budget_ma: DEFAULT_POWER_BUDGET_MA,
            pins: Vec::new(),
        }
    }

    /// Validates display geometry, timing limits, power budget, pin bounds, and
    /// guarantees zero duplicate pins or signals.
    pub fn validate(&self) -> Result<(), ManifestError> {
        if self.display.width == 0
            || self.display.height == 0
            || self.display.panel_width == 0
            || self.display.panel_height == 0
        {
            return Err(ManifestError::InvalidDisplayDimensions);
        }
        if self.display.panels.is_empty() {
            return Err(ManifestError::EmptyPanelList);
        }
        if !matches!(self.display.scan_rate, 4 | 8 | 16 | 32) {
            return Err(ManifestError::InvalidScanRate(self.display.scan_rate));
        }
        if self.display.clock_divider < 12 {
            return Err(ManifestError::InvalidClockDivider(
                self.display.clock_divider,
            ));
        }
        if self.display.latch_ns == 0 || self.display.latch_ns > 500 {
            return Err(ManifestError::InvalidLatchTiming);
        }
        if self.display.driver == PanelDriver::Fm6126a && self.display.latch_ns >= 150 {
            return Err(ManifestError::InvalidLatchTiming);
        }
        let max_buttons = u8::try_from(MAX_BUTTONS).unwrap_or(8);
        if self.button_count > max_buttons {
            return Err(ManifestError::TooManyButtons {
                count: self.button_count,
                max: max_buttons,
            });
        }
        if self.power_budget_ma < MIN_POWER_BUDGET_MA || self.power_budget_ma > MAX_POWER_BUDGET_MA
        {
            return Err(ManifestError::PowerBudgetOutOfRange {
                ma: self.power_budget_ma,
                min: MIN_POWER_BUDGET_MA,
                max: MAX_POWER_BUDGET_MA,
            });
        }

        let max_pin = match self.mcu {
            McuKind::Teensy41 => Some(TEENSY41_MAX_PIN),
            McuKind::Esp32S3 => Some(ESP32S3_MAX_PIN),
            McuKind::Simulator | McuKind::LinuxSbc => None,
        };

        for (i, entry) in self.pins.iter().enumerate() {
            if let Some(limit) = max_pin
                && entry.pin > limit
            {
                return Err(ManifestError::PinOutOfRange {
                    mcu: self.mcu,
                    pin: entry.pin,
                });
            }
            if let PinSignal::PawButton(idx) = entry.signal
                && idx >= max_buttons
            {
                return Err(ManifestError::ButtonIndexOutOfRange {
                    index: idx,
                    max: max_buttons,
                });
            }
            for other in &self.pins[i + 1..] {
                if entry.pin == other.pin {
                    return Err(ManifestError::DuplicatePin { pin: entry.pin });
                }
                if entry.signal == other.signal {
                    return Err(ManifestError::DuplicateSignal {
                        signal: entry.signal,
                    });
                }
            }
        }

        Ok(())
    }
}
