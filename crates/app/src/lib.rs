//! WASM entry: seed → event loop → decide → apply → project → render.

use std::cell::RefCell;
use std::rc::Rc;

use core::{decide, project, Command, ViewParams};
use shell::crdt::{CrdtDoc, Origin};
use shell::peer::{parse_frame, PeerSession, PeerStatus, FRAME_SNAPSHOT, FRAME_UPDATE};
use shell::ui::{bind_delegated, Ui, UiEvent};
use shell::{mint_task_id, now_millis};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;

const SEED_SNAPSHOT: &[u8] = include_bytes!("../seed/portfolio.loro");

struct AppState {
    crdt: CrdtDoc,
    ui: Ui,
    params: ViewParams,
    peer: Option<PeerSession>,
}

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    if let Err(err) = boot() {
        web_sys::console::error_1(&err);
    }
}

fn boot() -> Result<(), JsValue> {
    let crdt = CrdtDoc::from_embedded_snapshot(SEED_SNAPSHOT)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;

    let app = Rc::new(RefCell::new(None::<AppState>));
    let app_ui = app.clone();

    let ui = Ui::mount(move |_ev| {
        // Real handler attached via bind_delegated below.
    })?;

    {
        let mut slot = app_ui.borrow_mut();
        *slot = Some(AppState {
            crdt,
            ui,
            params: ViewParams::default(),
            peer: None,
        });
    }

    rerender(&app);

    let app_ev = app.clone();
    let document = web_sys::window()
        .ok_or("no window")?
        .document()
        .ok_or("no document")?;
    bind_delegated(&document, move |ev| {
        handle_event(&app_ev, ev);
    });

    Ok(())
}

fn handle_event(app: &Rc<RefCell<Option<AppState>>>, ev: UiEvent) {
    match ev {
        UiEvent::ViewParams(_partial) => {
            if let Some(state) = app.borrow_mut().as_mut() {
                let doc = web_sys::window().and_then(|w| w.document());
                if let Some(doc) = doc {
                    if let Some(search) = doc
                        .get_element_by_id("search")
                        .and_then(|e| e.dyn_into::<web_sys::HtmlInputElement>().ok())
                    {
                        state.params.search_text = search.value();
                    }
                    if let Some(bucket) = doc
                        .get_element_by_id("bucketFilter")
                        .and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok())
                    {
                        state.params.selected_bucket = core::Bucket::parse(&bucket.value());
                    }
                    if let Some(year) = doc
                        .get_element_by_id("yearFilter")
                        .and_then(|e| e.dyn_into::<web_sys::HtmlSelectElement>().ok())
                    {
                        state.params.selected_year = if year.value() == "all" {
                            None
                        } else {
                            core::Year::try_new(year.value()).ok()
                        };
                    }
                }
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
                order.iter().position(|x| x == &before).unwrap_or(0)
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
                state.ui.set_peer_status("Disconnected");
                state.ui.clear_error();
            }
            rerender(app);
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
    match decide(&snap, cmd, now, new_id) {
        Ok(ops) => {
            let update = state.crdt.apply(&ops);
            state.ui.clear_error();
            if !update.is_empty() {
                if let Some(peer) = state.peer.as_ref() {
                    if peer.status() == PeerStatus::Connected {
                        let _ = peer.send_update(&update);
                    }
                }
            }
        }
        Err(rej) => {
            state.ui.set_error(rej.to_string());
        }
    }
    drop(slot);
    rerender(app);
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

fn set_error(app: &Rc<RefCell<Option<AppState>>>, msg: String) {
    if let Some(state) = app.borrow_mut().as_mut() {
        state.ui.set_error(msg);
        state.ui.set_peer_status("Failed");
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
            state.ui.set_peer_status(format!("{status:?}"));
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
    if let Some(state) = app.borrow().as_ref() {
        if let Some(peer) = state.peer.as_ref() {
            if let Err(e) = peer.send_snapshot(&snapshot) {
                set_error(app, e);
            }
        }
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
            }
            // ViewParams intentionally preserved on remote import.
            rerender(app);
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
        state.ui.set_peer_status("Connecting");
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
        state.ui.set_peer_status("Connecting");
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
    let peer = {
        let mut state = app.borrow_mut();
        let Some(state) = state.as_mut() else {
            return Err("app not ready".into());
        };
        state
            .peer
            .take()
            .ok_or_else(|| "create an offer first".to_string())?
    };
    let result = peer.accept_answer(&answer).await;
    if let Some(state) = app.borrow_mut().as_mut() {
        state.peer = Some(peer);
    }
    result?;
    rerender(app);
    Ok(())
}