//! Local persistence: IndexedDB when available, pathname-scoped localStorage fallback on `file://`.
//!
//! Pure recovery/rotation helpers are portable; effectful backends are wasm32-gated.

use crate::crdt::CrdtDoc;
use serde::{Deserialize, Serialize};

pub const DB_NAME: &str = "master-task-list";
pub const DB_VERSION: u32 = 1;
pub const STORE_NAME: &str = "local_store";
pub const RECORD_KEY: &str = "local";
pub const SAVE_DEBOUNCE_MS: i32 = 600;
pub const DEFAULT_DEVICE_LABEL: &str = "Paired device";
pub const FALLBACK_KEY_PREFIX: &str = "master-task-list:v1:";

/// Which durable backend is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageBackend {
    IndexedDb,
    LocalStorage,
}

/// User-visible persistence lifecycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageStatus {
    Saved,
    Saving,
    Unavailable(String),
}

impl StorageStatus {
    pub fn message(&self) -> &str {
        match self {
            Self::Saved => "Saved locally",
            Self::Saving => "Saving…",
            Self::Unavailable(msg) => msg,
        }
    }
}

/// Single local record (two-generation rotation).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalStoreRecord {
    pub schema_version: u32,
    pub current_snapshot: Vec<u8>,
    pub previous_snapshot: Option<Vec<u8>>,
    pub device_label: String,
}

/// JSON envelope stored in localStorage (base64 snapshot fields).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct FallbackPayload {
    current_snapshot: String,
    previous_snapshot: Option<String>,
    schema_version: u32,
    device_label: String,
}

/// Result of trying `current` then `previous` as importable Loro snapshots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryOutcome {
    NoLocalState,
    Loaded,
    RecoveredFromPrevious,
    Unrecoverable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    Unavailable(String),
    OpenFailed(String),
    LoadFailed(String),
    SaveFailed(String),
    QuotaExceeded,
    DecodeFailed(String),
    ProbeFailed(String),
    /// Legacy alias used by older call sites.
    Io(String),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(s) => write!(f, "storage unavailable: {s}"),
            Self::OpenFailed(s) => write!(f, "open failed: {s}"),
            Self::LoadFailed(s) => write!(f, "load failed: {s}"),
            Self::SaveFailed(s) => write!(f, "save failed: {s}"),
            Self::QuotaExceeded => write!(f, "storage quota exceeded"),
            Self::DecodeFailed(s) => write!(f, "decode failed: {s}"),
            Self::ProbeFailed(s) => write!(f, "probe failed: {s}"),
            Self::Io(s) => write!(f, "local store error: {s}"),
        }
    }
}

/// Try `current` first, then `previous`. No I/O; never calls `set_peer_id`.
pub fn select_recovery(current: Option<&[u8]>, previous: Option<&[u8]>) -> RecoveryOutcome {
    match (current, previous) {
        (None, None) => RecoveryOutcome::NoLocalState,
        (current, previous) => {
            if current.is_some_and(|bytes| CrdtDoc::from_snapshot(bytes).is_ok()) {
                RecoveryOutcome::Loaded
            } else if previous.is_some_and(|bytes| CrdtDoc::from_snapshot(bytes).is_ok()) {
                RecoveryOutcome::RecoveredFromPrevious
            } else {
                RecoveryOutcome::Unrecoverable
            }
        }
    }
}

/// Stable FNV-1a hash for pathname-scoped localStorage keys.
pub fn fnv1a_hash(input: &str) -> u64 {
    const OFFSET: u64 = 0xcbf29ce484222325;
    const PRIME: u64 = 0x100000001b3;
    let mut hash = OFFSET;
    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}

/// localStorage key derived from the absolute file pathname (or HTTP path).
pub fn fallback_storage_key(pathname: &str) -> String {
    format!("{FALLBACK_KEY_PREFIX}{:016x}", fnv1a_hash(pathname))
}

/// Rotate snapshots: new write becomes current, prior current becomes previous.
pub fn rotate_record(
    existing: Option<&LocalStoreRecord>,
    new_current: Vec<u8>,
    schema_version: u32,
    device_label: Option<&str>,
) -> LocalStoreRecord {
    let (previous_snapshot, label) = match existing {
        Some(rec) => {
            let prev = if rec.current_snapshot.is_empty() {
                rec.previous_snapshot.clone()
            } else {
                Some(rec.current_snapshot.clone())
            };
            let label = device_label
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| rec.device_label.clone());
            (prev, label)
        }
        None => (
            None,
            device_label
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| DEFAULT_DEVICE_LABEL.to_owned()),
        ),
    };
    LocalStoreRecord {
        current_snapshot: new_current,
        previous_snapshot,
        schema_version,
        device_label: label,
    }
}

pub fn encode_fallback_record(record: &LocalStoreRecord) -> Result<String, StoreError> {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    let payload = FallbackPayload {
        current_snapshot: engine.encode(&record.current_snapshot),
        previous_snapshot: record
            .previous_snapshot
            .as_ref()
            .map(|b| engine.encode(b)),
        schema_version: record.schema_version,
        device_label: record.device_label.clone(),
    };
    serde_json::to_string(&payload).map_err(|e| StoreError::SaveFailed(e.to_string()))
}

pub fn decode_fallback_record(json: &str) -> Result<LocalStoreRecord, StoreError> {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    let payload: FallbackPayload =
        serde_json::from_str(json).map_err(|e| StoreError::DecodeFailed(e.to_string()))?;
    let current_snapshot = engine
        .decode(&payload.current_snapshot)
        .map_err(|e| StoreError::DecodeFailed(e.to_string()))?;
    let previous_snapshot = match payload.previous_snapshot {
        Some(s) => Some(
            engine
                .decode(&s)
                .map_err(|e| StoreError::DecodeFailed(e.to_string()))?,
        ),
        None => None,
    };
    Ok(LocalStoreRecord {
        current_snapshot,
        previous_snapshot,
        schema_version: payload.schema_version,
        device_label: payload.device_label,
    })
}

#[cfg(target_arch = "wasm32")]
fn map_quota_error(err: &str) -> StoreError {
    let lower = err.to_lowercase();
    if lower.contains("quota") || lower.contains("exceeded") || lower.contains("full") {
        StoreError::QuotaExceeded
    } else {
        StoreError::SaveFailed(err.to_string())
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;
    use js_sys::{Promise, Reflect, Uint8Array};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{
        Event, IdbDatabase, IdbOpenDbRequest, IdbRequest, IdbTransactionMode, IdbVersionChangeEvent,
        Storage,
    };

    #[derive(Clone)]
    enum Backend {
        IndexedDb {
            db: IdbDatabase,
            pending: Rc<Cell<bool>>,
            latest: Rc<RefCell<Option<(Vec<u8>, u32)>>>,
            writing: Rc<Cell<bool>>,
        },
        LocalStorage {
            key: String,
            storage: Storage,
        },
    }

    /// Effectful local store. Clone shares the same backend handle.
    #[derive(Clone)]
    pub struct LocalStore {
        backend: Backend,
    }

    impl LocalStore {
        pub fn backend_kind(&self) -> StorageBackend {
            match &self.backend {
                Backend::IndexedDb { .. } => StorageBackend::IndexedDb,
                Backend::LocalStorage { .. } => StorageBackend::LocalStorage,
            }
        }

        pub fn saves_synchronously(&self) -> bool {
            matches!(self.backend, Backend::LocalStorage { .. })
        }

        pub fn is_save_pending(&self) -> bool {
            match &self.backend {
                Backend::IndexedDb { pending, .. } => pending.get(),
                Backend::LocalStorage { .. } => false,
            }
        }

        pub async fn open() -> Result<Self, StoreError> {
            match Self::try_open_indexed_db().await {
                Ok(store) => Ok(store),
                Err(_) => Self::try_open_local_storage(),
            }
        }

        async fn try_open_indexed_db() -> Result<Self, StoreError> {
            let window =
                web_sys::window().ok_or_else(|| StoreError::Unavailable("no window".into()))?;
            let factory = window
                .indexed_db()
                .map_err(|e| StoreError::ProbeFailed(format!("{e:?}")))?
                .ok_or_else(|| StoreError::ProbeFailed("IndexedDB blocked".into()))?;

            let request = factory
                .open_with_u32(DB_NAME, DB_VERSION)
                .map_err(|e| StoreError::OpenFailed(format!("{e:?}")))?;

            let on_upgrade =
                Closure::<dyn FnMut(IdbVersionChangeEvent)>::new(move |event: IdbVersionChangeEvent| {
                    let Some(target) = event.target() else {
                        return;
                    };
                    let Ok(req) = target.dyn_into::<IdbOpenDbRequest>() else {
                        return;
                    };
                    let Ok(db) = req.result().and_then(|v| v.dyn_into::<IdbDatabase>()) else {
                        return;
                    };
                    if !db.object_store_names().contains(STORE_NAME) {
                        let _ = db.create_object_store(STORE_NAME);
                    }
                });
            request.set_onupgradeneeded(Some(on_upgrade.as_ref().unchecked_ref()));
            on_upgrade.forget();

            let value = request_as_future(request.unchecked_into()).await?;
            let db = value
                .dyn_into::<IdbDatabase>()
                .map_err(|_| StoreError::OpenFailed("open did not yield IdbDatabase".into()))?;

            Self::probe_indexed_db(&db).await?;

            Ok(Self {
                backend: Backend::IndexedDb {
                    db,
                    pending: Rc::new(Cell::new(false)),
                    latest: Rc::new(RefCell::new(None)),
                    writing: Rc::new(Cell::new(false)),
                },
            })
        }

        async fn probe_indexed_db(db: &IdbDatabase) -> Result<(), StoreError> {
            const PROBE_KEY: &str = "__mtl_probe__";
            let tx = db
                .transaction_with_str_and_mode(STORE_NAME, IdbTransactionMode::Readwrite)
                .map_err(|e| StoreError::ProbeFailed(format!("{e:?}")))?;
            let store = tx
                .object_store(STORE_NAME)
                .map_err(|e| StoreError::ProbeFailed(format!("{e:?}")))?;

            let put_req = store
                .put_with_key(&JsValue::from_str("1"), &JsValue::from_str(PROBE_KEY))
                .map_err(|e| StoreError::ProbeFailed(format!("{e:?}")))?;
            request_as_future(put_req)
                .await
                .map_err(|e| StoreError::ProbeFailed(format!("write probe: {e}")))?;

            let get_req = store
                .get(&JsValue::from_str(PROBE_KEY))
                .map_err(|e| StoreError::ProbeFailed(format!("{e:?}")))?;
            let val = request_as_future(get_req)
                .await
                .map_err(|e| StoreError::ProbeFailed(format!("read probe: {e}")))?;
            if val.as_string().as_deref() != Some("1") {
                return Err(StoreError::ProbeFailed("read probe mismatch".into()));
            }

            let del_req = store
                .delete(&JsValue::from_str(PROBE_KEY))
                .map_err(|e| StoreError::ProbeFailed(format!("{e:?}")))?;
            request_as_future(del_req)
                .await
                .map_err(|e| StoreError::ProbeFailed(format!("delete probe: {e}")))?;

            Ok(())
        }

        fn try_open_local_storage() -> Result<Self, StoreError> {
            let window =
                web_sys::window().ok_or_else(|| StoreError::Unavailable("no window".into()))?;
            let storage = window
                .local_storage()
                .map_err(|_| StoreError::Unavailable("localStorage unavailable".into()))?
                .ok_or_else(|| StoreError::Unavailable("localStorage unavailable".into()))?;

            let pathname = window
                .location()
                .pathname()
                .unwrap_or_else(|_| "/".into());
            let key = fallback_storage_key(&pathname);

            Self::probe_local_storage(&storage, &key)?;

            Ok(Self {
                backend: Backend::LocalStorage { key, storage },
            })
        }

        fn probe_local_storage(storage: &Storage, key: &str) -> Result<(), StoreError> {
            let probe_key = format!("{key}:probe");
            storage
                .set_item(&probe_key, "1")
                .map_err(|e| map_quota_error(&format!("{e:?}")))?;
            let val = storage
                .get_item(&probe_key)
                .map_err(|e| StoreError::ProbeFailed(format!("{e:?}")))?;
            if val.as_deref() != Some("1") {
                return Err(StoreError::ProbeFailed(
                    "localStorage read probe mismatch".into(),
                ));
            }
            storage
                .remove_item(&probe_key)
                .map_err(|e| StoreError::ProbeFailed(format!("{e:?}")))?;
            Ok(())
        }

        pub async fn load(&self) -> Result<Option<LocalStoreRecord>, StoreError> {
            match &self.backend {
                Backend::IndexedDb { db, .. } => Self::load_indexed_db(db).await,
                Backend::LocalStorage { key, storage } => Self::load_local_storage(storage, key),
            }
        }

        async fn load_indexed_db(db: &IdbDatabase) -> Result<Option<LocalStoreRecord>, StoreError> {
            let tx = db
                .transaction_with_str_and_mode(STORE_NAME, IdbTransactionMode::Readonly)
                .map_err(|e| StoreError::LoadFailed(format!("{e:?}")))?;
            let store = tx
                .object_store(STORE_NAME)
                .map_err(|e| StoreError::LoadFailed(format!("{e:?}")))?;
            let request = store
                .get(&JsValue::from_str(RECORD_KEY))
                .map_err(|e| StoreError::LoadFailed(format!("{e:?}")))?;
            let value = request_as_future(request).await?;
            Ok(parse_idb_record(&value))
        }

        fn load_local_storage(storage: &Storage, key: &str) -> Result<Option<LocalStoreRecord>, StoreError> {
            let raw = storage
                .get_item(key)
                .map_err(|e| StoreError::LoadFailed(format!("{e:?}")))?;
            match raw {
                Some(json) if !json.is_empty() => decode_fallback_record(&json).map(Some),
                _ => Ok(None),
            }
        }

        /// Synchronous write for the localStorage backend (completes before return).
        pub fn persist_snapshot_sync(
            &self,
            bytes: &[u8],
            schema_version: u32,
        ) -> Result<(), StoreError> {
            let Backend::LocalStorage { key, storage } = &self.backend else {
                return Err(StoreError::Unavailable(
                    "persist_snapshot_sync requires localStorage backend".into(),
                ));
            };
            let existing = Self::load_local_storage(storage, key)?;
            let record = rotate_record(existing.as_ref(), bytes.to_vec(), schema_version, None);
            Self::save_local_storage(storage, key, &record)
        }

        pub fn persist_device_label_sync(&self, label: &str) -> Result<(), StoreError> {
            let Backend::LocalStorage { key, storage } = &self.backend else {
                return Err(StoreError::Unavailable(
                    "persist_device_label_sync requires localStorage backend".into(),
                ));
            };
            let existing = Self::load_local_storage(storage, key)?;
            let record = match existing {
                Some(mut rec) => {
                    rec.device_label = label.to_owned();
                    rec
                }
                None => LocalStoreRecord {
                    current_snapshot: Vec::new(),
                    previous_snapshot: None,
                    schema_version: 0,
                    device_label: label.to_owned(),
                },
            };
            Self::save_local_storage(storage, key, &record)
        }

        pub async fn save_snapshot(&self, bytes: &[u8], schema_version: u32) -> Result<(), StoreError> {
            match &self.backend {
                Backend::LocalStorage { .. } => self.persist_snapshot_sync(bytes, schema_version),
                Backend::IndexedDb {
                    db,
                    pending,
                    latest,
                    writing,
                } => {
                    *latest.borrow_mut() = Some((bytes.to_vec(), schema_version));
                    if writing.get() {
                        pending.set(true);
                        return Ok(());
                    }
                    Self::drain_indexed_db_writes(db, pending, latest, writing).await
                }
            }
        }

        pub async fn save_device_label(&self, label: &str) -> Result<(), StoreError> {
            match &self.backend {
                Backend::LocalStorage { .. } => self.persist_device_label_sync(label),
                Backend::IndexedDb { .. } => {
                    let label = label.to_owned();
                    self.mutate_record(move |existing| {
                        let schema_version = existing.as_ref().map(|r| r.schema_version).unwrap_or(1);
                        let current = existing
                            .as_ref()
                            .map(|r| r.current_snapshot.clone())
                            .unwrap_or_default();
                        let previous = existing.as_ref().and_then(|r| r.previous_snapshot.clone());
                        let device_label = if label.is_empty() {
                            DEFAULT_DEVICE_LABEL.to_owned()
                        } else {
                            label
                        };
                        build_idb_record(schema_version, &current, previous.as_deref(), &device_label)
                    })
                    .await
                }
            }
        }

        async fn drain_indexed_db_writes(
            db: &IdbDatabase,
            pending: &Rc<Cell<bool>>,
            latest: &Rc<RefCell<Option<(Vec<u8>, u32)>>>,
            writing: &Rc<Cell<bool>>,
        ) -> Result<(), StoreError> {
            loop {
                let next = latest.borrow_mut().take();
                let Some((bytes, schema_version)) = next else {
                    writing.set(false);
                    pending.set(false);
                    return Ok(());
                };
                writing.set(true);
                pending.set(true);
                let new_current = bytes;
                let result = Self {
                    backend: Backend::IndexedDb {
                        db: db.clone(),
                        pending: pending.clone(),
                        latest: latest.clone(),
                        writing: writing.clone(),
                    },
                }
                .mutate_record(move |existing| {
                    let record = rotate_record(existing.as_ref(), new_current, schema_version, None);
                    build_idb_record(
                        record.schema_version,
                        &record.current_snapshot,
                        record.previous_snapshot.as_deref(),
                        &record.device_label,
                    )
                })
                .await;
                if result.is_err() {
                    writing.set(false);
                    pending.set(false);
                    return result;
                }
                if latest.borrow().is_none() {
                    writing.set(false);
                    pending.set(false);
                    return Ok(());
                }
            }
        }

        async fn mutate_record<F>(&self, build: F) -> Result<(), StoreError>
        where
            F: FnOnce(Option<LocalStoreRecord>) -> js_sys::Object + 'static,
        {
            let Backend::IndexedDb { db, .. } = &self.backend else {
                return Err(StoreError::Unavailable("IndexedDB backend required".into()));
            };
            let tx = db
                .transaction_with_str_and_mode(STORE_NAME, IdbTransactionMode::Readwrite)
                .map_err(|e| StoreError::SaveFailed(format!("{e:?}")))?;
            let store = tx
                .object_store(STORE_NAME)
                .map_err(|e| StoreError::SaveFailed(format!("{e:?}")))?;
            let build = Rc::new(RefCell::new(Some(build)));

            let promise = Promise::new(&mut |resolve, reject| {
                let key = JsValue::from_str(RECORD_KEY);
                let get_req = match store.get(&key) {
                    Ok(r) => r,
                    Err(e) => {
                        let _ = reject.call1(&JsValue::UNDEFINED, &e);
                        return;
                    }
                };

                let store_c = store.clone();
                let reject_get = reject.clone();
                let build_c = build.clone();
                let on_success = Closure::once(move |event: Event| {
                    let Some(target) = event.target() else {
                        let _ = reject_get
                            .call1(&JsValue::UNDEFINED, &JsValue::from_str("get missing target"));
                        return;
                    };
                    let req: IdbRequest = target.unchecked_into();
                    let existing = req.result().unwrap_or(JsValue::UNDEFINED);
                    let Some(build_fn) = build_c.borrow_mut().take() else {
                        let _ = reject_get
                            .call1(&JsValue::UNDEFINED, &JsValue::from_str("build already used"));
                        return;
                    };
                    let obj = build_fn(parse_idb_record(&existing));
                    if let Err(e) = store_c.put_with_key(&obj, &JsValue::from_str(RECORD_KEY)) {
                        let _ = reject_get.call1(&JsValue::UNDEFINED, &e);
                    }
                });
                get_req.set_onsuccess(Some(on_success.as_ref().unchecked_ref()));
                on_success.forget();

                let reject_err = reject.clone();
                let on_error = Closure::once(move |_event: Event| {
                    let _ = reject_err
                        .call1(&JsValue::UNDEFINED, &JsValue::from_str("idb get failed"));
                });
                get_req.set_onerror(Some(on_error.as_ref().unchecked_ref()));
                on_error.forget();

                let on_complete = Closure::once(move |_event: Event| {
                    let _ = resolve.call0(&JsValue::UNDEFINED);
                });
                tx.set_oncomplete(Some(on_complete.as_ref().unchecked_ref()));
                on_complete.forget();

                let reject_tx = reject.clone();
                let on_tx_error = Closure::once(move |_event: Event| {
                    let _ = reject_tx
                        .call1(&JsValue::UNDEFINED, &JsValue::from_str("idb tx failed"));
                });
                tx.set_onerror(Some(on_tx_error.as_ref().unchecked_ref()));
                on_tx_error.forget();

                let reject_abort = reject.clone();
                let on_abort = Closure::once(move |_event: Event| {
                    let _ = reject_abort
                        .call1(&JsValue::UNDEFINED, &JsValue::from_str("idb tx aborted"));
                });
                tx.set_onabort(Some(on_abort.as_ref().unchecked_ref()));
                on_abort.forget();
            });

            JsFuture::from(promise)
                .await
                .map_err(|e| StoreError::SaveFailed(format!("{e:?}")))?;
            Ok(())
        }

        fn save_local_storage(
            storage: &Storage,
            key: &str,
            record: &LocalStoreRecord,
        ) -> Result<(), StoreError> {
            let json = encode_fallback_record(record)?;
            storage
                .set_item(key, &json)
                .map_err(|e| map_quota_error(&format!("{e:?}")))?;
            Ok(())
        }
    }

    fn request_as_future(
        request: IdbRequest,
    ) -> impl std::future::Future<Output = Result<JsValue, StoreError>> {
        let promise = Promise::new(&mut |resolve, reject| {
            let reject_success = reject.clone();
            let success = Closure::once_into_js(move |event: Event| {
                let Some(target) = event.target() else {
                    let _ = reject_success.call1(
                        &JsValue::UNDEFINED,
                        &JsValue::from_str("idb success without target"),
                    );
                    return;
                };
                let req: IdbRequest = target.unchecked_into();
                match req.result() {
                    Ok(v) => {
                        let _ = resolve.call1(&JsValue::UNDEFINED, &v);
                    }
                    Err(e) => {
                        let _ = reject_success.call1(&JsValue::UNDEFINED, &e);
                    }
                }
            });
            let reject_error = reject.clone();
            let error = Closure::once_into_js(move |_event: Event| {
                let _ = reject_error.call1(&JsValue::UNDEFINED, &JsValue::from_str("idb request failed"));
            });
            request.set_onsuccess(Some(success.unchecked_ref()));
            request.set_onerror(Some(error.unchecked_ref()));
        });
        async move {
            JsFuture::from(promise)
                .await
                .map_err(|e| StoreError::SaveFailed(format!("{e:?}")))
        }
    }

    fn field(obj: &JsValue, key: &str) -> JsValue {
        Reflect::get(obj, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED)
    }

    fn set_field(obj: &js_sys::Object, key: &str, value: &JsValue) {
        let _ = Reflect::set(obj, &JsValue::from_str(key), value);
    }

    fn opt_bytes(value: &JsValue) -> Option<Vec<u8>> {
        if value.is_undefined() || value.is_null() {
            return None;
        }
        let bytes = if let Some(arr) = value.dyn_ref::<Uint8Array>() {
            arr.to_vec()
        } else {
            let buf = value.dyn_ref::<js_sys::ArrayBuffer>()?;
            Uint8Array::new(buf).to_vec()
        };
        if bytes.is_empty() {
            None
        } else {
            Some(bytes)
        }
    }

    fn parse_idb_record(value: &JsValue) -> Option<LocalStoreRecord> {
        if value.is_undefined() || value.is_null() {
            return None;
        }
        let current = opt_bytes(&field(value, "current_snapshot")).unwrap_or_default();
        let previous = opt_bytes(&field(value, "previous_snapshot"));
        let device_label = field(value, "device_label")
            .as_string()
            .unwrap_or_else(|| DEFAULT_DEVICE_LABEL.to_owned());
        let schema_version = field(value, "schema_version").as_f64().unwrap_or(0.0) as u32;
        Some(LocalStoreRecord {
            schema_version,
            current_snapshot: current,
            previous_snapshot: previous,
            device_label,
        })
    }

    fn build_idb_record(
        schema_version: u32,
        current: &[u8],
        previous: Option<&[u8]>,
        device_label: &str,
    ) -> js_sys::Object {
        let obj = js_sys::Object::new();
        set_field(
            &obj,
            "schema_version",
            &JsValue::from(f64::from(schema_version)),
        );
        set_field(
            &obj,
            "current_snapshot",
            &Uint8Array::from(current).into(),
        );
        if let Some(prev) = previous {
            set_field(
                &obj,
                "previous_snapshot",
                &Uint8Array::from(prev).into(),
            );
        }
        set_field(&obj, "device_label", &JsValue::from_str(device_label));
        obj
    }
}

#[cfg(target_arch = "wasm32")]
pub use wasm::LocalStore;

#[cfg(not(target_arch = "wasm32"))]
pub struct LocalStore;

#[cfg(not(target_arch = "wasm32"))]
impl LocalStore {
    pub async fn open() -> Result<Self, StoreError> {
        Err(StoreError::Unavailable("LocalStore is wasm-only".into()))
    }
}
