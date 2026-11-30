//! Reserved wire types for Domain 1 (Intra-Suit Mesh, v1.2/v1.3) and
//! Domain 2 (Proto-to-Proto Social Beacons, v2.0).

use serde::{Deserialize, Serialize};

use crate::types::Rgb8;

/// Fixed wire size in bytes of an unencrypted Domain 2 convention social beacon.
pub const SOCIAL_BEACON_BYTES: usize = 24;

/// Maximum UTF-8 bytes of the optional display name inside a [`SocialBeacon`].
pub const SOCIAL_BEACON_NAME_BYTES: usize = 16;

/// Autonomous fallback state machine for Domain 1 peripheral suit nodes (v1.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SuitSyncState {
    /// Following heartbeats from the highest-priority coordinator.
    Synced,
    /// No coordinator heartbeat for 3s; crossfaded to standalone animation.
    #[default]
    Autonomous,
    /// Coordinator returned; smoothly crossfading back into sync.
    Rejoining,
}

/// Opt-in privacy mode for Domain 2 proximity beacons (v2.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SocialMode {
    #[default]
    Off,
    FriendsOnly,
    PublicCon,
}

/// Compact 24-byte unencrypted convention proximity beacon (Domain 2, v2.0).
///
/// Layout:
/// - Bytes `0..4`: rotating ephemeral `session_id`
/// - Bytes `4..7`: primary RGB color
/// - Byte `7`: mood tag
/// - Bytes `8..24`: optional UTF-8 display name, zero-padded
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocialBeacon {
    pub session_id: [u8; 4],
    pub primary_color: Rgb8,
    pub mood_tag: u8,
    pub display_name: [u8; SOCIAL_BEACON_NAME_BYTES],
}

impl SocialBeacon {
    /// Packs the beacon into its exact 24-byte broadcast wire representation.
    pub fn to_bytes(&self) -> [u8; SOCIAL_BEACON_BYTES] {
        let mut out = [0u8; SOCIAL_BEACON_BYTES];
        out[0..4].copy_from_slice(&self.session_id);
        out[4] = self.primary_color.r;
        out[5] = self.primary_color.g;
        out[6] = self.primary_color.b;
        out[7] = self.mood_tag;
        out[8..24].copy_from_slice(&self.display_name);
        out
    }

    /// Unpacks a 24-byte broadcast payload into a [`SocialBeacon`].
    pub fn from_bytes(bytes: &[u8; SOCIAL_BEACON_BYTES]) -> Self {
        let mut session_id = [0u8; 4];
        session_id.copy_from_slice(&bytes[0..4]);
        let mut display_name = [0u8; SOCIAL_BEACON_NAME_BYTES];
        display_name.copy_from_slice(&bytes[8..24]);
        Self {
            session_id,
            primary_color: Rgb8::new(bytes[4], bytes[5], bytes[6]),
            mood_tag: bytes[7],
            display_name,
        }
    }
}
