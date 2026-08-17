//! LocalStore / IndexedDB persistence and pure recovery selection.
//!
//! Effectful IndexedDB open/get/put calls are wasm32-gated. `select_recovery`
//! and the record/outcome types are portable so native tests can exercise the
//! decision that matters for correctness (contracts/local-store.md).

use crate::crdt::CrdtDoc;

/// Fixed debounce used by the app-layer save scheduler (research.md: short,
/// unmeasured default on the order of a few hundred milliseconds).
pub const SAVE_DEBOUNCE_MS: i32 = 300;

/// Placeholder nickname until the user names the paired device.
pub const DEFAULT_DEVICE_LABEL: &str = "Paired device";

/// Single IndexedDB record this device holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalStoreRecord {
    pub schema_version: u32,
    pub current_snapshot: Vec<u8>,
    pub previous_snapshot: Option<Vec<u8>>,
    pub device_label: String,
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
    Io(String),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::Unavailable(msg) => write!(f, "local store unavailable: {msg}"),
            StoreError::Io(msg) => write!(f, "local store error: {msg}"),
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

#[cfg(target_arch = "wasm32")]
mod idb {
    use super::{
        LocalStoreRecord, StoreError, DEFAULT_DEVICE_LABEL,
    };
    use js_sys::{Promise, Reflect, Uint8Array};
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{
        Event, IdbDatabase, IdbOpenDbRequest, IdbRequest, IdbTransactionMode,
        IdbVersionChangeEvent,
    };

    const DB_NAME: &str = "master-task-list";
    const STORE_NAME: &str = "local_store";
    const RECORD_KEY: &str = "local";
    const DB_VERSION: u32 = 1;

    /// Effectful IndexedDB shell. Clone shares the same open database handle.
    #[derive(Clone)]
    pub struct LocalStore {
        db: IdbDatabase,
    }

    impl LocalStore {
        pub async fn open() -> Result<Self, StoreError> {
            let window = web_sys::window()
                .ok_or_else(|| StoreError::Unavailable("no window".into()))?;
            let factory = window
                .indexed_db()
                .map_err(|e| StoreError::Unavailable(format!("{e:?}")))?
                .ok_or_else(|| StoreError::Unavailable("IndexedDB blocked".into()))?;
            let request = factory
                .open_with_u32(DB_NAME, DB_VERSION)
                .map_err(|e| StoreError::Io(format!("open: {e:?}")))?;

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
                .map_err(|_| StoreError::Io("open did not yield IdbDatabase".into()))?;
            Ok(Self { db })
        }

        pub async fn load(&self) -> Result<Option<LocalStoreRecord>, StoreError> {
            let tx = self
                .db
                .transaction_with_str_and_mode(STORE_NAME, IdbTransactionMode::Readonly)
                .map_err(|e| StoreError::Io(format!("tx: {e:?}")))?;
            let store = tx
                .object_store(STORE_NAME)
                .map_err(|e| StoreError::Io(format!("store: {e:?}")))?;
            let request = store
                .get(&JsValue::from_str(RECORD_KEY))
                .map_err(|e| StoreError::Io(format!("get: {e:?}")))?;
            let value = request_as_future(request).await?;
            Ok(parse_record(&value))
        }

        /// One atomic readwrite transaction: rotate old current → previous, then
        /// install the new current. First save leaves `previous_snapshot` absent.
        pub async fn save_snapshot(
            &self,
            bytes: &[u8],
            schema_version: u32,
        ) -> Result<(), StoreError> {
            let new_current = bytes.to_vec();
            self.mutate_record(move |existing| {
                let previous = existing.as_ref().and_then(|r| {
                    if r.current_snapshot.is_empty() {
                        None
                    } else {
                        Some(r.current_snapshot.clone())
                    }
                });
                let device_label = existing
                    .as_ref()
                    .map(|r| r.device_label.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| DEFAULT_DEVICE_LABEL.to_owned());
                build_record(schema_version, &new_current, previous.as_deref(), &device_label)
            })
            .await
        }

        /// Independent, non-debounced write of `device_label` only.
        pub async fn save_device_label(&self, label: &str) -> Result<(), StoreError> {
            let label = label.to_owned();
            self.mutate_record(move |existing| {
                let schema_version = existing.as_ref().map(|r| r.schema_version).unwrap_or(1);
                let current = existing
                    .as_ref()
                    .map(|r| r.current_snapshot.clone())
                    .unwrap_or_default();
                let previous = existing.as_ref().and_then(|r| r.previous_snapshot.clone());
                build_record(schema_version, &current, previous.as_deref(), &label)
            })
            .await
        }

        /// Get-then-put inside one transaction without yielding to the event loop
        /// between the two requests (IndexedDB would otherwise auto-commit).
        async fn mutate_record<F>(&self, build: F) -> Result<(), StoreError>
        where
            F: FnOnce(Option<LocalStoreRecord>) -> js_sys::Object + 'static,
        {
            let tx = self
                .db
                .transaction_with_str_and_mode(STORE_NAME, IdbTransactionMode::Readwrite)
                .map_err(|e| StoreError::Io(format!("tx: {e:?}")))?;
            let store = tx
                .object_store(STORE_NAME)
                .map_err(|e| StoreError::Io(format!("store: {e:?}")))?;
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
                    let obj = build_fn(parse_record(&existing));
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
                .map_err(|e| StoreError::Io(format!("{e:?}")))?;
            Ok(())
        }
    }

    fn request_as_future(request: IdbRequest) -> impl std::future::Future<Output = Result<JsValue, StoreError>> {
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
                .map_err(|e| StoreError::Io(format!("{e:?}")))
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
        } else if let Some(buf) = value.dyn_ref::<js_sys::ArrayBuffer>() {
            Uint8Array::new(buf).to_vec()
        } else {
            return None;
        };
        if bytes.is_empty() {
            None
        } else {
            Some(bytes)
        }
    }

    fn parse_record(value: &JsValue) -> Option<LocalStoreRecord> {
        if value.is_undefined() || value.is_null() {
            return None;
        }
        let current = opt_bytes(&field(value, "current_snapshot")).unwrap_or_default();
        let previous = opt_bytes(&field(value, "previous_snapshot"));
        let device_label = field(value, "device_label").as_string().unwrap_or_default();
        let schema_version = field(value, "schema_version").as_f64().unwrap_or(0.0) as u32;
        Some(LocalStoreRecord {
            schema_version,
            current_snapshot: current,
            previous_snapshot: previous,
            device_label,
        })
    }

    fn build_record(
        schema_version: u32,
        current: &[u8],
        previous: Option<&[u8]>,
        device_label: &str,
    ) -> js_sys::Object {
        let obj = js_sys::Object::new();
        set_field(&obj, "schema_version", &JsValue::from(f64::from(schema_version)));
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
pub use idb::LocalStore;
