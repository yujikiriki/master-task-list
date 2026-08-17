//! Manual SDP offer/answer pairing payloads (contracts/peer-sync.md).
//! QR encoding wraps the same payload string (contracts/qr-pairing.md).

use qrcode::render::svg;
use qrcode::{EcLevel, QrCode};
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QrError {
    Encode(String),
}

impl std::fmt::Display for QrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            QrError::Encode(msg) => write!(f, "QR encode failed: {msg}"),
        }
    }
}

/// Encode a pairing payload string as an SVG QR code.
pub fn qr_svg(payload: &str) -> Result<String, QrError> {
    let code = QrCode::with_error_correction_level(payload.as_bytes(), EcLevel::L)
        .map_err(|e| QrError::Encode(e.to_string()))?;
    Ok(code
        .render()
        .min_dimensions(200, 200)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_offer_round_trip() {
        let payload = offer_payload("v=0\r\n".into(), vec!["c1".into()]);
        let raw = encode_payload(&payload);
        let decoded = decode_payload(&raw).unwrap();
        assert_eq!(decoded.role, PairingRole::Offer);
        assert_eq!(decoded.sdp, "v=0\r\n");
        assert_eq!(decoded.ice_candidates, vec!["c1"]);
    }

    #[test]
    fn empty_payload_is_error() {
        assert_eq!(decode_payload("   "), Err(PairingError::Empty));
    }

    #[test]
    fn missing_sdp_is_error() {
        let raw = r#"{"role":"offer","sdp":"","ice_candidates":[]}"#;
        assert_eq!(decode_payload(raw), Err(PairingError::MissingSdp));
    }
}
