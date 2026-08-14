//! WebRTC peer session: empty iceServers, one reliable ordered DataChannel.
//!
//! M1 non-goals: multi-peer mesh, STUN/TURN, signaling server.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Promise, Reflect, Uint8Array};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    MessageEvent, RtcConfiguration, RtcDataChannel, RtcDataChannelInit, RtcIceGatheringState,
    RtcPeerConnection, RtcSdpType, RtcSessionDescriptionInit,
};

use crate::pairing::{self, PairingRole};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeerStatus {
    Idle,
    Connecting,
    Connected,
    Disconnected,
    Failed,
}

pub const FRAME_SNAPSHOT: u8 = 1;
pub const FRAME_UPDATE: u8 = 2;

pub fn wrap_snapshot_frame(bytes: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 1);
    out.push(FRAME_SNAPSHOT);
    out.extend(bytes);
    out
}

pub fn wrap_update_frame(bytes: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 1);
    out.push(FRAME_UPDATE);
    out.extend(bytes);
    out
}

pub fn parse_frame(bytes: &[u8]) -> Option<(u8, &[u8])> {
    let (kind, rest) = bytes.split_first()?;
    Some((*kind, rest))
}

type Callbacks = Rc<RefCell<PeerCallbacks>>;

struct PeerCallbacks {
    on_message: Option<Box<dyn FnMut(Vec<u8>)>>,
    on_open: Option<Box<dyn FnMut()>>,
    on_status: Option<Box<dyn FnMut(PeerStatus)>>,
    on_error: Option<Box<dyn FnMut(String)>>,
}

pub struct PeerSession {
    pc: RtcPeerConnection,
    channel: Rc<RefCell<Option<RtcDataChannel>>>,
    status: Rc<RefCell<PeerStatus>>,
    pending_ice: Rc<RefCell<Vec<String>>>,
    callbacks: Callbacks,
}

impl PeerSession {
    pub fn new() -> Result<Self, String> {
        let mut config = RtcConfiguration::new();
        config.set_ice_servers(&Array::new());
        let pc = RtcPeerConnection::new_with_configuration(&config)
            .map_err(|e| format!("RTCPeerConnection failed: {e:?}"))?;
        let callbacks = Rc::new(RefCell::new(PeerCallbacks {
            on_message: None,
            on_open: None,
            on_status: None,
            on_error: None,
        }));
        Ok(Self {
            pc,
            channel: Rc::new(RefCell::new(None)),
            status: Rc::new(RefCell::new(PeerStatus::Idle)),
            pending_ice: Rc::new(RefCell::new(Vec::new())),
            callbacks,
        })
    }

    pub fn status(&self) -> PeerStatus {
        *self.status.borrow()
    }

    pub fn set_on_message<F: FnMut(Vec<u8>) + 'static>(&self, cb: F) {
        self.callbacks.borrow_mut().on_message = Some(Box::new(cb));
    }

    pub fn set_on_open<F: FnMut() + 'static>(&self, cb: F) {
        self.callbacks.borrow_mut().on_open = Some(Box::new(cb));
    }

    pub fn set_on_status<F: FnMut(PeerStatus) + 'static>(&self, cb: F) {
        self.callbacks.borrow_mut().on_status = Some(Box::new(cb));
    }

    pub fn set_on_error<F: FnMut(String) + 'static>(&self, cb: F) {
        self.callbacks.borrow_mut().on_error = Some(Box::new(cb));
    }

    fn set_status(&self, status: PeerStatus) {
        *self.status.borrow_mut() = status;
        if let Some(cb) = self.callbacks.borrow_mut().on_status.as_mut() {
            cb(status);
        }
    }

    fn wire_channel(&self, channel: &RtcDataChannel) {
        channel.set_binary_type(web_sys::RtcDataChannelType::Arraybuffer);
        let callbacks = self.callbacks.clone();
        let status = self.status.clone();

        let msg = Closure::wrap(Box::new(move |ev: MessageEvent| {
            let mut cbs = callbacks.borrow_mut();
            if let Ok(buf) = ev.data().dyn_into::<js_sys::ArrayBuffer>() {
                let bytes = Uint8Array::new(&buf).to_vec();
                if let Some(cb) = cbs.on_message.as_mut() {
                    cb(bytes);
                }
            } else if let Some(cb) = cbs.on_error.as_mut() {
                cb("unsupported DataChannel message type".into());
            }
        }) as Box<dyn FnMut(MessageEvent)>);
        channel.set_onmessage(Some(msg.as_ref().unchecked_ref()));
        msg.forget();

        let callbacks = self.callbacks.clone();
        let open = Closure::wrap(Box::new(move || {
            *status.borrow_mut() = PeerStatus::Connected;
            let mut cbs = callbacks.borrow_mut();
            if let Some(cb) = cbs.on_status.as_mut() {
                cb(PeerStatus::Connected);
            }
            if let Some(cb) = cbs.on_open.as_mut() {
                cb();
            }
        }) as Box<dyn FnMut()>);
        channel.set_onopen(Some(open.as_ref().unchecked_ref()));
        open.forget();

        let callbacks = self.callbacks.clone();
        let status = self.status.clone();
        let close = Closure::wrap(Box::new(move || {
            *status.borrow_mut() = PeerStatus::Disconnected;
            if let Some(cb) = callbacks.borrow_mut().on_status.as_mut() {
                cb(PeerStatus::Disconnected);
            }
        }) as Box<dyn FnMut()>);
        channel.set_onclose(Some(close.as_ref().unchecked_ref()));
        close.forget();
    }

    pub async fn create_offer_payload(&self) -> Result<String, String> {
        self.set_status(PeerStatus::Connecting);
        *self.pending_ice.borrow_mut() = Vec::new();
        self.collect_ice();

        let mut init = RtcDataChannelInit::new();
        init.set_ordered(true);
        let channel = self
            .pc
            .create_data_channel_with_data_channel_dict("mtl", &init);
        self.wire_channel(&channel);
        *self.channel.borrow_mut() = Some(channel);

        let offer = JsFuture::from(self.pc.create_offer())
            .await
            .map_err(|e| format!("createOffer: {e:?}"))?;
        let offer_sdp = Reflect::get(&offer, &JsValue::from_str("sdp"))
            .ok()
            .and_then(|v| v.as_string())
            .ok_or_else(|| "offer missing sdp".to_string())?;
        let mut desc = RtcSessionDescriptionInit::new(RtcSdpType::Offer);
        desc.set_sdp(&offer_sdp);
        JsFuture::from(self.pc.set_local_description(&desc))
            .await
            .map_err(|e| format!("setLocalDescription: {e:?}"))?;
        wait_ice_gathering(&self.pc).await?;
        let sdp = self
            .pc
            .local_description()
            .map(|d| d.sdp())
            .unwrap_or(offer_sdp);
        let ice = self.pending_ice.borrow().clone();
        Ok(pairing::encode_payload(&pairing::offer_payload(sdp, ice)))
    }

    pub async fn accept_offer_create_answer(&self, offer_raw: &str) -> Result<String, String> {
        self.set_status(PeerStatus::Connecting);
        *self.pending_ice.borrow_mut() = Vec::new();
        self.collect_ice();

        let offer = pairing::decode_payload(offer_raw).map_err(|e| e.to_string())?;
        if offer.role != PairingRole::Offer {
            return Err("expected an offer pairing payload".into());
        }

        let callbacks = self.callbacks.clone();
        let status = self.status.clone();
        let session_channel = self.channel.clone();

        let on_data = Closure::wrap(Box::new(move |ev: web_sys::RtcDataChannelEvent| {
            let channel = ev.channel();
            channel.set_binary_type(web_sys::RtcDataChannelType::Arraybuffer);
            let callbacks_m = callbacks.clone();
            let msg = Closure::wrap(Box::new(move |ev: MessageEvent| {
                let mut cbs = callbacks_m.borrow_mut();
                if let Ok(buf) = ev.data().dyn_into::<js_sys::ArrayBuffer>() {
                    let bytes = Uint8Array::new(&buf).to_vec();
                    if let Some(cb) = cbs.on_message.as_mut() {
                        cb(bytes);
                    }
                } else if let Some(cb) = cbs.on_error.as_mut() {
                    cb("unsupported DataChannel message type".into());
                }
            }) as Box<dyn FnMut(MessageEvent)>);
            channel.set_onmessage(Some(msg.as_ref().unchecked_ref()));
            msg.forget();

            let callbacks_o = callbacks.clone();
            let status_o = status.clone();
            let open = Closure::wrap(Box::new(move || {
                *status_o.borrow_mut() = PeerStatus::Connected;
                let mut cbs = callbacks_o.borrow_mut();
                if let Some(cb) = cbs.on_status.as_mut() {
                    cb(PeerStatus::Connected);
                }
                if let Some(cb) = cbs.on_open.as_mut() {
                    cb();
                }
            }) as Box<dyn FnMut()>);
            channel.set_onopen(Some(open.as_ref().unchecked_ref()));
            open.forget();

            let callbacks_c = callbacks.clone();
            let status_c = status.clone();
            let close = Closure::wrap(Box::new(move || {
                *status_c.borrow_mut() = PeerStatus::Disconnected;
                if let Some(cb) = callbacks_c.borrow_mut().on_status.as_mut() {
                    cb(PeerStatus::Disconnected);
                }
            }) as Box<dyn FnMut()>);
            channel.set_onclose(Some(close.as_ref().unchecked_ref()));
            close.forget();

            *session_channel.borrow_mut() = Some(channel);
        }) as Box<dyn FnMut(web_sys::RtcDataChannelEvent)>);
        self.pc
            .set_ondatachannel(Some(on_data.as_ref().unchecked_ref()));
        on_data.forget();

        let mut remote = RtcSessionDescriptionInit::new(RtcSdpType::Offer);
        remote.set_sdp(&offer.sdp);
        JsFuture::from(self.pc.set_remote_description(&remote))
            .await
            .map_err(|e| format!("setRemoteDescription(offer): {e:?}"))?;
        for c in &offer.ice_candidates {
            let _ = add_ice_candidate(&self.pc, c).await;
        }

        let answer = JsFuture::from(self.pc.create_answer())
            .await
            .map_err(|e| format!("createAnswer: {e:?}"))?;
        let answer_sdp = Reflect::get(&answer, &JsValue::from_str("sdp"))
            .ok()
            .and_then(|v| v.as_string())
            .ok_or_else(|| "answer missing sdp".to_string())?;
        let mut local = RtcSessionDescriptionInit::new(RtcSdpType::Answer);
        local.set_sdp(&answer_sdp);
        JsFuture::from(self.pc.set_local_description(&local))
            .await
            .map_err(|e| format!("setLocalDescription(answer): {e:?}"))?;
        wait_ice_gathering(&self.pc).await?;
        let sdp = self
            .pc
            .local_description()
            .map(|d| d.sdp())
            .unwrap_or(answer_sdp);
        let ice = self.pending_ice.borrow().clone();
        Ok(pairing::encode_payload(&pairing::answer_payload(sdp, ice)))
    }

    pub async fn accept_answer(&self, answer_raw: &str) -> Result<(), String> {
        let answer = pairing::decode_payload(answer_raw).map_err(|e| e.to_string())?;
        if answer.role != PairingRole::Answer {
            return Err("expected an answer pairing payload".into());
        }
        let mut remote = RtcSessionDescriptionInit::new(RtcSdpType::Answer);
        remote.set_sdp(&answer.sdp);
        JsFuture::from(self.pc.set_remote_description(&remote))
            .await
            .map_err(|e| format!("setRemoteDescription(answer): {e:?}"))?;
        for c in &answer.ice_candidates {
            let _ = add_ice_candidate(&self.pc, c).await;
        }
        Ok(())
    }

    pub fn send_bytes(&self, bytes: &[u8]) -> Result<(), String> {
        let channel = self.channel.borrow();
        let Some(ch) = channel.as_ref() else {
            return Err("data channel not open".into());
        };
        let arr = Uint8Array::new_with_length(bytes.len() as u32);
        arr.copy_from(bytes);
        ch.send_with_array_buffer(&arr.buffer())
            .map_err(|e| format!("send failed: {e:?}"))
    }

    pub fn send_snapshot(&self, bytes: &[u8]) -> Result<(), String> {
        self.send_bytes(&wrap_snapshot_frame(bytes.to_vec()))
    }

    pub fn send_update(&self, bytes: &[u8]) -> Result<(), String> {
        self.send_bytes(&wrap_update_frame(bytes.to_vec()))
    }

    pub fn disconnect(&self) {
        if let Some(ch) = self.channel.borrow_mut().take() {
            ch.close();
        }
        self.pc.close();
        self.set_status(PeerStatus::Disconnected);
    }

    fn collect_ice(&self) {
        let pending = self.pending_ice.clone();
        let closure = Closure::wrap(Box::new(move |ev: web_sys::RtcPeerConnectionIceEvent| {
            if let Some(candidate) = ev.candidate() {
                if let Ok(json) = js_sys::JSON::stringify(&candidate.to_json()) {
                    if let Some(s) = json.as_string() {
                        pending.borrow_mut().push(s);
                    }
                }
            }
        })
            as Box<dyn FnMut(web_sys::RtcPeerConnectionIceEvent)>);
        self.pc
            .set_onicecandidate(Some(closure.as_ref().unchecked_ref()));
        closure.forget();
    }
}

async fn wait_ice_gathering(pc: &RtcPeerConnection) -> Result<(), String> {
    if pc.ice_gathering_state() == RtcIceGatheringState::Complete {
        return Ok(());
    }
    let promise = Promise::new(&mut |resolve, _reject| {
        let resolve_fn = resolve.clone();
        let pc2 = pc.clone();
        let closure = Closure::wrap(Box::new(move || {
            if pc2.ice_gathering_state() == RtcIceGatheringState::Complete {
                let _ = resolve_fn.call0(&JsValue::NULL);
            }
        }) as Box<dyn FnMut()>);
        pc.set_onicegatheringstatechange(Some(closure.as_ref().unchecked_ref()));
        closure.forget();
    });
    JsFuture::from(promise)
        .await
        .map_err(|e| format!("ice gather wait: {e:?}"))?;
    Ok(())
}

async fn add_ice_candidate(pc: &RtcPeerConnection, json: &str) -> Result<(), String> {
    let value = js_sys::JSON::parse(json).map_err(|e| format!("ice json: {e:?}"))?;
    let init: web_sys::RtcIceCandidateInit = value.unchecked_into();
    let candidate =
        web_sys::RtcIceCandidate::new(&init).map_err(|e| format!("ice candidate: {e:?}"))?;
    JsFuture::from(pc.add_ice_candidate_with_opt_rtc_ice_candidate(Some(&candidate)))
        .await
        .map_err(|e| format!("addIceCandidate: {e:?}"))?;
    Ok(())
}
