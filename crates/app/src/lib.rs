#![cfg(target_arch = "wasm32")]

//! WASM entry: LocalStore recovery → event loop → decide → apply → project → render.

use std::cell::RefCell;
use std::rc::Rc;

use core::{decide, project, Command, ViewParams};
use shell::crdt::{CrdtDoc, Origin};
use shell::peer::{PeerSession, PeerStatus};
use shell::{parse_frame, FRAME_SNAPSHOT, FRAME_UPDATE};
use shell::store::{
    select_recovery, LocalStore, RecoveryOutcome, DEFAULT_DEVICE_LABEL, SAVE_DEBOUNCE_MS,
};
use shell::ui::{bind_delegated, Ui, UiEvent};
use shell::{mint_task_id, now_millis};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::VisibilityState;

const SEED_SNAPSHOT: &[u8] = include_bytes!("../seed/portfolio.loro");

struct AppState {
    crdt: CrdtDoc,
    ui: Ui,
    params: ViewParams,
    peer: Option<PeerSession>,
    store: Option<LocalStore>,
    save_timer: Option<i32>,
    save_closure: Option<Closure<dyn FnMut()>>,
    device_label: String,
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
    let (store, record) = match LocalStore::open().await {
        Ok(store) => {
            let record = store.load().await.ok().flatten();
            (Some(store), record)
        }
        Err(_) => (None, None),
    };

    let current = record.as_ref().and_then(|r| {
        if r.current_snapshot.is_empty() {
            None
        } else {
            Some(r.current_snapshot.as_slice())
        }
    });
    let previous = record.as_ref().and_then(|r| r.previous_snapshot.as_deref());
    let outcome = select_recovery(current, previous);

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

    if let Some(store) = store.as_ref() {
        if !had_label {
            let store = store.clone();
            let label = device_label.clone();
            spawn_local(async move {
                let _ = store.save_device_label(&label).await;
            });
        }
    }

    let app = Rc::new(RefCell::new(None::<AppState>));
    let app_ui = app.clone();

    let mut ui = Ui::mount()?;
    ui.set_peer_label(&device_label);
    ui.set_peer_status(PeerStatus::Disconnected.as_label());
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
            save_timer: None,
            save_closure: None,
            device_label,
        });
    }

    rerender(&app);

    let app_ev = app.clone();
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    bind_delegated(&document, move |ev| {
        handle_event(&app_ev, ev);
    });
    wire_flush_on_hide(&app, &window, &document)?;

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
                spawn_local(async move {
                    let _ = store.save_device_label(&label).await;
                });
            }
        }
    }
}

fn apply_command(app: &Rc<RefCell<Option<AppState>>>, cmd: Command) {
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
        schedule_save(app);
    }
}

fn rerender(app: &Rc<RefCell<Option<AppState>>>) {
    let mut slot = app.borrow_mut();
    let Some(state) = slot.as_mut() else {
        return;
    };
    let task_state = state.crdt.read_state();
    let view = project(&task_state, &state.params);
    let topics: Vec<(core::TopicId, String)> = task_state
        .topics
        .iter()
        .map(|(id, name)| (id.clone(), name.as_str().to_owned()))
        .collect();
    let mut years: Vec<String> = task_state
        .tasks
        .values()
        .filter_map(|t| t.year.as_ref().map(|y| y.as_str().to_owned()))
        .collect();
    years.sort();
    years.dedup();
    let params = state.params.clone();
    state.ui.render(&view, &params, &topics, &years);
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
            schedule_save(app);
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

fn schedule_save(app: &Rc<RefCell<Option<AppState>>>) {
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Some(state) = app.borrow_mut().as_mut() {
        if let Some(id) = state.save_timer.take() {
            window.clear_timeout_with_handle(id);
        }
        state.save_closure.take();
    }
    let app2 = app.clone();
    let closure = Closure::once(move || {
        flush_save(&app2);
    });
    match window.set_timeout_with_callback_and_timeout_and_arguments_0(
        closure.as_ref().unchecked_ref(),
        SAVE_DEBOUNCE_MS,
    ) {
        Ok(id) => {
            if let Some(state) = app.borrow_mut().as_mut() {
                state.save_timer = Some(id);
                state.save_closure = Some(closure);
            }
        }
        Err(_) => {
            flush_save(app);
        }
    }
}

fn flush_save(app: &Rc<RefCell<Option<AppState>>>) {
    let window = web_sys::window();
    let (bytes, schema, store) = {
        let mut slot = app.borrow_mut();
        let Some(state) = slot.as_mut() else {
            return;
        };
        if let (Some(w), Some(id)) = (window.as_ref(), state.save_timer.take()) {
            w.clear_timeout_with_handle(id);
        }
        state.save_closure.take();
        let Some(store) = state.store.clone() else {
            return;
        };
        (
            state.crdt.export_snapshot(),
            state.crdt.read_state().schema_version,
            store,
        )
    };
    spawn_local(async move {
        let _ = store.save_snapshot(&bytes, schema).await;
    });
}

fn wire_flush_on_hide(
    app: &Rc<RefCell<Option<AppState>>>,
    window: &web_sys::Window,
    document: &web_sys::Document,
) -> Result<(), JsValue> {
    let app_vis = app.clone();
    let doc = document.clone();
    let vis = Closure::wrap(Box::new(move || {
        if doc.visibility_state() == VisibilityState::Hidden {
            flush_save(&app_vis);
        }
    }) as Box<dyn FnMut()>);
    document.add_event_listener_with_callback("visibilitychange", vis.as_ref().unchecked_ref())?;
    vis.forget();

    let app_hide = app.clone();
    let hide = Closure::wrap(Box::new(move || {
        flush_save(&app_hide);
    }) as Box<dyn FnMut()>);
    window.add_event_listener_with_callback("pagehide", hide.as_ref().unchecked_ref())?;
    hide.forget();
    Ok(())
}
