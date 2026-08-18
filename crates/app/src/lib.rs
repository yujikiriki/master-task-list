#![cfg(target_arch = "wasm32")]

//! WASM entry: LocalStore recovery → event loop → decide → apply → project → render.

use std::cell::RefCell;
use std::rc::Rc;

use core::interchange::Portfolio;
use core::{decide, project, Command, TaskId, TopicId, ViewParams};
use shell::crdt::{CrdtDoc, Origin};
use shell::peer::{PeerSession, PeerStatus};
use shell::{parse_frame, FRAME_SNAPSHOT, FRAME_UPDATE};
use shell::store::{
    select_recovery, LocalStore, RecoveryOutcome, StorageStatus, StoreError, DEFAULT_DEVICE_LABEL,
};
use shell::ui::{bind_delegated, ImportMode, Ui, UiEvent};
use shell::{mint_task_id, now_millis};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

const SEED_SNAPSHOT: &[u8] = include_bytes!("../seed/portfolio.loro");

struct AppState {
    crdt: CrdtDoc,
    ui: Ui,
    params: ViewParams,
    peer: Option<PeerSession>,
    store: Option<LocalStore>,
    device_label: String,
    needs_seed_persist: bool,
}

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    spawn_local(async {
        if let Err(err) = boot().await {
            web_sys::console::error_1(&err);
        }
    });
}

async fn boot() -> Result<(), JsValue> {
    let store = match LocalStore::open().await {
        Ok(store) => Some(store),
        Err(err) => {
            web_sys::console::warn_1(&JsValue::from_str(&format!("LocalStore::open: {err}")));
            None
        }
    };

    let record = if let Some(store) = store.as_ref() {
        store.load().await.map_err(|e| JsValue::from_str(&e.to_string()))?
    } else {
        None
    };

    let current = record.as_ref().and_then(|r| {
        if r.current_snapshot.is_empty() {
            None
        } else {
            Some(r.current_snapshot.as_slice())
        }
    });
    let previous = record
        .as_ref()
        .and_then(|r| r.previous_snapshot.as_deref());
    let outcome = select_recovery(current, previous);

    let needs_seed_persist = matches!(
        outcome,
        RecoveryOutcome::NoLocalState | RecoveryOutcome::Unrecoverable
    );

    let crdt = match outcome {
        RecoveryOutcome::Loaded => CrdtDoc::from_snapshot(
            &record
                .as_ref()
                .expect("Loaded requires a current snapshot")
                .current_snapshot,
        )
        .map_err(|e| JsValue::from_str(&e.to_string()))?,
        RecoveryOutcome::RecoveredFromPrevious => CrdtDoc::from_snapshot(
            record
                .as_ref()
                .and_then(|r| r.previous_snapshot.as_deref())
                .expect("RecoveredFromPrevious requires previous_snapshot"),
        )
        .map_err(|e| JsValue::from_str(&e.to_string()))?,
        RecoveryOutcome::NoLocalState | RecoveryOutcome::Unrecoverable => {
            CrdtDoc::from_embedded_snapshot(SEED_SNAPSHOT)
                .map_err(|e| JsValue::from_str(&e.to_string()))?
        }
    };

    let had_label = record
        .as_ref()
        .map(|r| !r.device_label.is_empty())
        .unwrap_or(false);
    let device_label = record
        .as_ref()
        .map(|r| r.device_label.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_DEVICE_LABEL.to_owned());

    let app = Rc::new(RefCell::new(None::<AppState>));
    let app_ui = app.clone();

    let mut ui = Ui::mount()?;
    ui.set_peer_label(&device_label);
    ui.set_peer_status(PeerStatus::Disconnected.as_label());
    if let Some(store) = store.as_ref() {
        set_storage_ui(&mut ui, store, StorageStatus::Saved);
    } else {
        ui.set_storage_status(StorageStatus::Unavailable(
            "local storage is unavailable in this browser profile".into(),
        ));
    }
    match outcome {
        RecoveryOutcome::RecoveredFromPrevious => {
            ui.set_recovery_notice(
                "Recovered from an earlier snapshot — very recent changes may be missing.",
            );
        }
        RecoveryOutcome::Unrecoverable => {
            ui.set_recovery_notice("No local state could be recovered.");
        }
        RecoveryOutcome::NoLocalState | RecoveryOutcome::Loaded => {
            ui.clear_recovery_notice();
        }
    }

    {
        let mut slot = app_ui.borrow_mut();
        *slot = Some(AppState {
            crdt,
            ui,
            params: ViewParams::default(),
            peer: None,
            store,
            device_label,
            needs_seed_persist,
        });
    }

    rerender(&app);

    if app.borrow().as_ref().is_some_and(|s| s.needs_seed_persist) {
        write_through_persist(&app);
        if let Some(state) = app.borrow_mut().as_mut() {
            state.needs_seed_persist = false;
        }
    }

    if let Some(state) = app.borrow().as_ref() {
        if !had_label {
            if let Some(store) = state.store.as_ref() {
                persist_device_label(store, &state.device_label);
            }
        }
    }

    let app_ev = app.clone();
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    bind_delegated(&document, move |ev| {
        handle_event(&app_ev, ev);
    });
    wire_beforeunload(&app, &window)?;
    Ok(())
}

fn handle_event(app: &Rc<RefCell<Option<AppState>>>, ev: UiEvent) {
    match ev {
        UiEvent::ViewParams(params) => {
            if let Some(state) = app.borrow_mut().as_mut() {
                state.params = params;
            }
            rerender(app);
        }
        UiEvent::Command(cmd) => apply_command(app, cmd),
        UiEvent::ReclassifyRequest {
            id,
            bucket,
            year,
            topic,
        } => apply_command(
            app,
            Command::Reclassify {
                id,
                bucket,
                year,
                topic,
            },
        ),
        UiEvent::MoveBefore { id, before_id } => {
            let to_index = {
                let state = app.borrow();
                let Some(state) = state.as_ref() else {
                    return;
                };
                let order = state.crdt.read_state().order;
                let Some(before) = before_id else {
                    return;
                };
                let Some(idx) = order.iter().position(|x| x == &before) else {
                    return;
                };
                idx
            };
            apply_command(app, Command::MoveTask { id, to_index });
        }
        UiEvent::CreateOffer => {
            let app2 = app.clone();
            spawn_local(async move {
                if let Err(e) = create_offer(&app2).await {
                    set_error(&app2, e);
                }
            });
        }
        UiEvent::AcceptOffer => {
            let app2 = app.clone();
            spawn_local(async move {
                if let Err(e) = accept_offer(&app2).await {
                    set_error(&app2, e);
                }
            });
        }
        UiEvent::AcceptAnswer => {
            let app2 = app.clone();
            spawn_local(async move {
                if let Err(e) = accept_answer(&app2).await {
                    set_error(&app2, e);
                }
            });
        }
        UiEvent::Disconnect => {
            if let Some(state) = app.borrow_mut().as_mut() {
                if let Some(peer) = state.peer.take() {
                    peer.disconnect();
                }
                apply_peer_status(&mut state.ui, PeerStatus::Disconnected);
                state.ui.clear_error();
            }
            rerender(app);
        }
        UiEvent::ValidationFailed(msg) => {
            if let Some(state) = app.borrow_mut().as_mut() {
                state.ui.set_error(msg);
            }
            rerender(app);
        }
        UiEvent::DeviceLabelChanged(label) => {
            let (store, label) = {
                let mut slot = app.borrow_mut();
                let Some(state) = slot.as_mut() else {
                    return;
                };
                state.device_label = label.clone();
                state.ui.set_peer_label(&label);
                (state.store.clone(), label)
            };
            if let Some(store) = store {
                persist_device_label(&store, &label);
            }
        }
        UiEvent::ScanNote(msg) => {
            if let Some(state) = app.borrow_mut().as_mut() {
                state.ui.set_scan_note(Some(msg));
            }
            rerender(app);
        }
        UiEvent::ScannedOffer(payload) => {
            if let Some(state) = app.borrow_mut().as_mut() {
                state.ui.set_offer_input(&payload);
                state.ui.set_scan_note(None);
            }
            let app2 = app.clone();
            spawn_local(async move {
                if let Err(e) = accept_offer(&app2).await {
                    set_error(&app2, e);
                }
            });
        }
        UiEvent::ScannedAnswer(payload) => {
            if let Some(state) = app.borrow_mut().as_mut() {
                state.ui.set_answer_input(&payload);
                state.ui.set_scan_note(None);
            }
            let app2 = app.clone();
            spawn_local(async move {
                if let Err(e) = accept_answer(&app2).await {
                    set_error(&app2, e);
                }
            });
        }
        UiEvent::ExportJson => export_json(app),
        UiEvent::ExportSnapshot => export_snapshot(app),
        UiEvent::ImportJson { text, mode } => import_json(app, &text, mode),
        UiEvent::RestoreSnapshot { bytes } => restore_snapshot(app, bytes),
    }
}

/// Read-only: does not apply ops, send to a peer, or persist (FR-004).
fn export_json(app: &Rc<RefCell<Option<AppState>>>) {
    let result = {
        let slot = app.borrow();
        let Some(state) = slot.as_ref() else {
            return;
        };
        let json = core::interchange::export_json(&state.crdt.read_state());
        state
            .ui
            .download_text("portfolio.json", "application/json", &json)
    };
    if let Err(e) = result {
        set_error(app, format!("export failed: {e:?}"));
    }
}

/// Read-only; also the backup artifact offered before Replace/Restore (FR-004, FR-010).
fn export_snapshot(app: &Rc<RefCell<Option<AppState>>>) {
    let result = {
        let slot = app.borrow();
        let Some(state) = slot.as_ref() else {
            return;
        };
        let bytes = state.crdt.export_snapshot();
        state
            .ui
            .download_bytes("snapshot.loro", "application/octet-stream", &bytes)
    };
    if let Err(e) = result {
        set_error(app, format!("export failed: {e:?}"));
    }
}

/// Validate before mutating live state (FR-011): a rejected import applies no
/// ops, sends nothing, and persists nothing.
fn import_json(app: &Rc<RefCell<Option<AppState>>>, text: &str, mode: ImportMode) {
    let portfolio = match core::interchange::validate_json(text) {
        Ok(p) => p,
        Err(e) => {
            set_error(app, e.to_string());
            return;
        }
    };
    match mode {
        ImportMode::Merge => merge_portfolio(app, &portfolio),
        ImportMode::Replace => replace_with_portfolio(app, &portfolio),
    }
}

/// Merge: one `apply` commit through the existing Op pipeline, so imported
/// tasks sync to a connected peer like any other lasting mutation (FR-006,
/// FR-015). Existing tasks are never discarded.
fn merge_portfolio(app: &Rc<RefCell<Option<AppState>>>, portfolio: &Portfolio) {
    let mut slot = app.borrow_mut();
    let Some(state) = slot.as_mut() else {
        return;
    };
    let now = now_millis();
    let ids: Vec<TaskId> = (0..portfolio.tasks.len()).map(|_| mint_task_id()).collect();
    let current = state.crdt.read_state();
    let ops = core::interchange::merge_ops(&current, portfolio, &ids, now);
    match state.crdt.apply(&ops) {
        Ok(update) => {
            state.ui.clear_error();
            if !update.is_empty() {
                if let Some(peer) = state.peer.as_ref() {
                    if peer.status().can_send_update() {
                        let _ = peer.send_update(&update);
                    }
                }
            }
            drop(slot);
            rerender(app);
            write_through_persist(app);
        }
        Err(e) => {
            state.ui.set_error(e.to_string());
            drop(slot);
            rerender(app);
        }
    }
}

/// Replace: build the candidate document, then swap — the live document is
/// only touched after `to_task_state` succeeds (FR-007). A stale
/// `selected_topic`/year is already treated as unset by `core::project`
/// (Milestone 3), so no extra `ViewParams` reconciliation is needed here.
fn replace_with_portfolio(app: &Rc<RefCell<Option<AppState>>>, portfolio: &Portfolio) {
    let now = now_millis();
    let candidate = CrdtDoc::from_task_state(&portfolio.to_task_state(now));
    let mut slot = app.borrow_mut();
    let Some(state) = slot.as_mut() else {
        return;
    };
    state.crdt = candidate;
    state.ui.clear_error();
    drop(slot);
    rerender(app);
    write_through_persist(app);
}

/// Restore: validate (build the candidate doc) before touching live state
/// (FR-011, FR-016); same whole-document swap as Replace.
fn restore_snapshot(app: &Rc<RefCell<Option<AppState>>>, bytes: Vec<u8>) {
    let candidate = match CrdtDoc::from_snapshot(&bytes) {
        Ok(doc) => doc,
        Err(e) => {
            set_error(app, e.to_string());
            return;
        }
    };
    let mut slot = app.borrow_mut();
    let Some(state) = slot.as_mut() else {
        return;
    };
    state.crdt = candidate;
    state.ui.clear_error();
    drop(slot);
    rerender(app);
    write_through_persist(app);
}

fn apply_command(app: &Rc<RefCell<Option<AppState>>>, cmd: Command) {
    let rename_remap = match &cmd {
        Command::RenameTopic { id, name } => Some((id.clone(), TopicId::from_name(name))),
        _ => None,
    };
    let mut slot = app.borrow_mut();
    let Some(state) = slot.as_mut() else {
        return;
    };
    let snap = state.crdt.read_state();
    let now = now_millis();
    let new_id = mint_task_id();
    let mut mutated = false;
    match decide(&snap, cmd, now, new_id) {
        Ok(ops) => match state.crdt.apply(&ops) {
            Ok(update) => {
                state.ui.clear_error();
                if !update.is_empty() {
                    mutated = true;
                    if let Some(peer) = state.peer.as_ref() {
                        if peer.status().can_send_update() {
                            let _ = peer.send_update(&update);
                        }
                    }
                }
                if let Some((old, new)) = rename_remap {
                    if state.params.selected_topic.as_ref() == Some(&old) {
                        state.params.selected_topic = Some(new);
                    }
                }
            }
            Err(e) => {
                state.ui.set_error(e.to_string());
            }
        },
        Err(rej) => {
            state.ui.set_error(rej.to_string());
        }
    }
    drop(slot);
    rerender(app);
    if mutated {
        write_through_persist(app);
    }
}

fn rerender(app: &Rc<RefCell<Option<AppState>>>) {
    let mut slot = app.borrow_mut();
    let Some(state) = slot.as_mut() else {
        return;
    };
    let task_state = state.crdt.read_state();
    let view = project(&task_state, &state.params);
    let params = state.params.clone();
    state.ui.render(&view, &params);
}

fn apply_peer_status(ui: &mut Ui, status: PeerStatus) {
    ui.set_peer_status(status.as_label());
    ui.set_show_peer_label(status.shows_device_label());
}

fn set_error(app: &Rc<RefCell<Option<AppState>>>, msg: String) {
    if let Some(state) = app.borrow_mut().as_mut() {
        state.ui.set_error(msg);
        apply_peer_status(&mut state.ui, PeerStatus::Error);
        if let Some(peer) = state.peer.as_ref() {
            peer.replace_status(PeerStatus::Error);
        }
    }
    rerender(app);
}

fn wire_peer(app: &Rc<RefCell<Option<AppState>>>, peer: &PeerSession) {
    let app_msg = app.clone();
    peer.set_on_message(move |bytes| {
        on_peer_message(&app_msg, bytes);
    });
    let app_open = app.clone();
    peer.set_on_open(move || {
        on_channel_open(&app_open);
    });
    let app_status = app.clone();
    peer.set_on_status(move |status| {
        if let Some(state) = app_status.borrow_mut().as_mut() {
            apply_peer_status(&mut state.ui, status);
        }
        rerender(&app_status);
    });
    let app_err = app.clone();
    peer.set_on_error(move |msg| {
        set_error(&app_err, msg);
    });
}

fn on_channel_open(app: &Rc<RefCell<Option<AppState>>>) {
    let snapshot = {
        let state = app.borrow();
        let Some(state) = state.as_ref() else {
            return;
        };
        state.crdt.export_snapshot()
    };
    let send_err = {
        let mut slot = app.borrow_mut();
        let Some(state) = slot.as_mut() else {
            return;
        };
        let Some(peer) = state.peer.as_ref() else {
            return;
        };
        peer.replace_status(PeerStatus::Syncing);
        apply_peer_status(&mut state.ui, PeerStatus::Syncing);
        peer.send_snapshot(&snapshot).err()
    };
    rerender(app);
    if let Some(e) = send_err {
        set_error(app, e);
    }
}

fn on_peer_message(app: &Rc<RefCell<Option<AppState>>>, bytes: Vec<u8>) {
    let Some((kind, payload)) = parse_frame(&bytes) else {
        set_error(app, "invalid peer frame".into());
        return;
    };
    let result = {
        let state = app.borrow();
        let Some(state) = state.as_ref() else {
            return;
        };
        match kind {
            FRAME_SNAPSHOT | FRAME_UPDATE => state.crdt.import(payload, Origin::Remote),
            _ => Err(shell::ImportError::Decode("unknown frame".into())),
        }
    };
    match result {
        Ok(()) => {
            if let Some(state) = app.borrow_mut().as_mut() {
                state.ui.clear_error();
                if kind == FRAME_SNAPSHOT {
                    if let Some(peer) = state.peer.as_ref() {
                        peer.replace_status(PeerStatus::Synced);
                        apply_peer_status(&mut state.ui, PeerStatus::Synced);
                    }
                }
            }
            // ViewParams intentionally preserved on remote import.
            rerender(app);
            write_through_persist(app);
        }
        Err(e) => set_error(app, e.to_string()),
    }
}

async fn create_offer(app: &Rc<RefCell<Option<AppState>>>) -> Result<(), String> {
    let peer = PeerSession::new()?;
    wire_peer(app, &peer);
    let payload = peer.create_offer_payload().await?;
    if let Some(state) = app.borrow_mut().as_mut() {
        state.ui.set_offer_payload(payload);
        apply_peer_status(&mut state.ui, peer.status());
        state.peer = Some(peer);
    }
    rerender(app);
    Ok(())
}

async fn accept_offer(app: &Rc<RefCell<Option<AppState>>>) -> Result<(), String> {
    let offer = {
        let state = app.borrow();
        let Some(state) = state.as_ref() else {
            return Err("app not ready".into());
        };
        state.ui.offer_input()
    };
    let peer = PeerSession::new()?;
    wire_peer(app, &peer);
    let answer = peer.accept_offer_create_answer(&offer).await?;
    if let Some(state) = app.borrow_mut().as_mut() {
        state.ui.set_answer_payload(answer);
        apply_peer_status(&mut state.ui, peer.status());
        state.peer = Some(peer);
    }
    rerender(app);
    Ok(())
}

async fn accept_answer(app: &Rc<RefCell<Option<AppState>>>) -> Result<(), String> {
    let answer = {
        let state = app.borrow();
        let Some(state) = state.as_ref() else {
            return Err("app not ready".into());
        };
        state.ui.answer_input()
    };
    // Clone the peer handle (Rc-backed) but leave it in app state: on a
    // zero-latency transport (loopback) the DataChannel can open *during* the
    // await below, and on_channel_open must still find the peer in state to
    // advance to Syncing and send its snapshot. Taking it out would make that
    // callback early-return and the offerer would silently never sync.
    let peer = {
        let state = app.borrow();
        let Some(state) = state.as_ref() else {
            return Err("app not ready".into());
        };
        state
            .peer
            .as_ref()
            .cloned()
            .ok_or_else(|| "create an offer first".to_string())?
    };
    let result = peer.accept_answer(&answer).await;
    if let Some(state) = app.borrow_mut().as_mut() {
        apply_peer_status(&mut state.ui, peer.status());
    }
    result?;
    rerender(app);
    Ok(())
}

fn store_error_message(err: &StoreError) -> String {
    match err {
        StoreError::QuotaExceeded => "storage quota exceeded".into(),
        StoreError::Unavailable(msg) => msg.clone(),
        StoreError::OpenFailed(msg) => msg.clone(),
        StoreError::LoadFailed(msg) => msg.clone(),
        StoreError::SaveFailed(msg) => msg.clone(),
        StoreError::DecodeFailed(msg) => msg.clone(),
        StoreError::ProbeFailed(msg) => msg.clone(),
        StoreError::Io(msg) => msg.clone(),
    }
}

fn set_storage_ui(ui: &mut Ui, store: &LocalStore, status: StorageStatus) {
    let _ = store;
    ui.set_storage_status(status);
}

fn persist_device_label(store: &LocalStore, label: &str) {
    if store.saves_synchronously() {
        match store.persist_device_label_sync(label) {
            Ok(()) => {}
            Err(err) => {
                web_sys::console::error_1(&JsValue::from_str(&format!(
                    "save_device_label: {err}"
                )));
            }
        }
        return;
    }
    let store = store.clone();
    let label = label.to_owned();
    spawn_local(async move {
        if let Err(err) = store.save_device_label(&label).await {
            web_sys::console::error_1(&JsValue::from_str(&format!("save_device_label: {err}")));
        }
    });
}

fn write_through_persist(app: &Rc<RefCell<Option<AppState>>>) {
    let (bytes, schema, store) = {
        let slot = app.borrow();
        let Some(state) = slot.as_ref() else {
            return;
        };
        let Some(store) = state.store.clone() else {
            return;
        };
        (
            state.crdt.export_snapshot(),
            state.crdt.read_state().schema_version,
            store,
        )
    };

    if store.saves_synchronously() {
        let result = store.persist_snapshot_sync(&bytes, schema);
        if let Some(state) = app.borrow_mut().as_mut() {
            match result {
                Ok(()) => set_storage_ui(&mut state.ui, &store, StorageStatus::Saved),
                Err(err) => set_storage_ui(
                    &mut state.ui,
                    &store,
                    StorageStatus::Unavailable(store_error_message(&err)),
                ),
            }
        }
        rerender(app);
        return;
    }

    if let Some(state) = app.borrow_mut().as_mut() {
        set_storage_ui(&mut state.ui, &store, StorageStatus::Saving);
    }
    rerender(app);

    let app2 = app.clone();
    spawn_local(async move {
        let result = store.save_snapshot(&bytes, schema).await;
        if let Some(state) = app2.borrow_mut().as_mut() {
            let store_ref = state.store.as_ref().unwrap_or(&store);
            match result {
                Ok(()) => set_storage_ui(&mut state.ui, store_ref, StorageStatus::Saved),
                Err(err) => set_storage_ui(
                    &mut state.ui,
                    store_ref,
                    StorageStatus::Unavailable(store_error_message(&err)),
                ),
            }
        }
        rerender(&app2);
    });
}

fn wire_beforeunload(
    app: &Rc<RefCell<Option<AppState>>>,
    window: &web_sys::Window,
) -> Result<(), JsValue> {
    let app_unload = app.clone();
    let unload = Closure::wrap(Box::new(move |event: web_sys::BeforeUnloadEvent| {
        let pending = app_unload
            .borrow()
            .as_ref()
            .and_then(|s| s.store.as_ref())
            .is_some_and(|store| store.is_save_pending());
        if pending {
            event.prevent_default();
            event.set_return_value("Changes are still saving.");
        }
    }) as Box<dyn FnMut(_)>);
    window.set_onbeforeunload(Some(unload.as_ref().unchecked_ref()));
    unload.forget();
    Ok(())
}
