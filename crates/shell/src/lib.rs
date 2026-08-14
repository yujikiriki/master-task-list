//! Imperative shell: CRDT, peer, pairing, UI.

pub mod crdt;
pub mod pairing;

#[cfg(target_arch = "wasm32")]
pub mod peer;
#[cfg(target_arch = "wasm32")]
pub mod ui;

pub use crdt::{CrdtDoc, ImportError, Origin};
pub use pairing::{decode_payload, encode_payload, PairingError, PairingPayload, PairingRole};

#[cfg(target_arch = "wasm32")]
pub use peer::{parse_frame, PeerSession, PeerStatus, FRAME_SNAPSHOT, FRAME_UPDATE};
#[cfg(target_arch = "wasm32")]
pub use ui::{bind_delegated, Ui, UiEvent};

/// Mint a new TaskId in the shell (RNG lives here, not in core).
pub fn mint_task_id() -> core::TaskId {
    core::TaskId::new(uuid::Uuid::new_v4().to_string())
}

/// Wall-clock milliseconds for decide().
#[cfg(target_arch = "wasm32")]
pub fn now_millis() -> core::Timestamp {
    let ms = js_sys::Date::now() as u64;
    core::Timestamp::from_millis(ms)
}

/// Native clock helper (xtask / native tests).
#[cfg(not(target_arch = "wasm32"))]
pub fn now_millis() -> core::Timestamp {
    use std::time::{SystemTime, UNIX_EPOCH};
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    core::Timestamp::from_millis(ms)
}
