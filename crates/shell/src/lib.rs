//! Imperative shell: CRDT, peer, pairing, UI, LocalStore.

pub mod crdt;
pub mod frame;
pub mod pairing;
pub mod store;

#[cfg(target_arch = "wasm32")]
pub mod peer;
#[cfg(target_arch = "wasm32")]
pub mod ui;

pub use crdt::{ApplyError, CrdtDoc, ImportError, Origin};
pub use frame::{
    parse_frame, wrap_snapshot_frame, wrap_update_frame, FRAME_SNAPSHOT, FRAME_UPDATE,
};
pub use pairing::{decode_payload, encode_payload, PairingError, PairingPayload, PairingRole};
pub use store::{
    select_recovery, LocalStoreRecord, RecoveryOutcome, StoreError, DEFAULT_DEVICE_LABEL,
};

#[cfg(target_arch = "wasm32")]
pub use store::LocalStore;

#[cfg(target_arch = "wasm32")]
pub use peer::PeerSession;
#[cfg(target_arch = "wasm32")]
pub use peer::PeerStatus;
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
