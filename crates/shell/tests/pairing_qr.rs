//! Native QR encode tests (quickstart Scenario B).

use shell::pairing::{encode_payload, offer_payload, qr_svg};

#[test]
fn qr_svg_on_fixture_payload_returns_svg() {
    let payload = encode_payload(&offer_payload("v=0\r\n".into(), vec![]));
    let svg = qr_svg(&payload).expect("fixture payload should fit in one QR");
    assert!(svg.contains("<svg"), "expected SVG root: {svg}");
}

#[test]
fn qr_svg_oversized_payload_returns_err() {
    let huge = "x".repeat(4000);
    assert!(qr_svg(&huge).is_err());
}
