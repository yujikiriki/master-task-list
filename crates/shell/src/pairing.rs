//! Manual SDP offer/answer pairing payloads (contracts/peer-sync.md).
//!
//! M1 non-goals: QR pairing UI.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PairingPayload {
    pub role: PairingRole,
    pub sdp: String,
    #[serde(default)]
    pub ice_candidates: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PairingRole {
    Offer,
    Answer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PairingError {
    Empty,
    InvalidJson(String),
    MissingSdp,
}

impl std::fmt::Display for PairingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PairingError::Empty => f.write_str("pairing payload is empty"),
            PairingError::InvalidJson(msg) => write!(f, "invalid pairing payload JSON: {msg}"),
            PairingError::MissingSdp => f.write_str("pairing payload missing sdp"),
        }
    }
}

pub fn encode_payload(payload: &PairingPayload) -> String {
    serde_json::to_string(payload).unwrap_or_default()
}

pub fn decode_payload(raw: &str) -> Result<PairingPayload, PairingError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(PairingError::Empty);
    }
    // Accept raw SDP as offer/answer for resilience, but prefer JSON payload.
    if trimmed.starts_with("v=") {
        let role = if trimmed.contains("a=setup:active") {
            PairingRole::Answer
        } else {
            PairingRole::Offer
        };
        return Ok(PairingPayload {
            role,
            sdp: trimmed.to_owned(),
            ice_candidates: Vec::new(),
        });
    }
    let payload: PairingPayload =
        serde_json::from_str(trimmed).map_err(|e| PairingError::InvalidJson(e.to_string()))?;
    if payload.sdp.trim().is_empty() {
        return Err(PairingError::MissingSdp);
    }
    Ok(payload)
}

pub fn offer_payload(sdp: String, ice_candidates: Vec<String>) -> PairingPayload {
    PairingPayload {
        role: PairingRole::Offer,
        sdp,
        ice_candidates,
    }
}

pub fn answer_payload(sdp: String, ice_candidates: Vec<String>) -> PairingPayload {
    PairingPayload {
        role: PairingRole::Answer,
        sdp,
        ice_candidates,
    }
}
