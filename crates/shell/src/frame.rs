//! Peer DataChannel frame prefix helpers (contracts/peer-sync.md).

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_slice_returns_none() {
        assert!(parse_frame(&[]).is_none());
    }

    #[test]
    fn snapshot_round_trip() {
        let payload = b"hello snapshot".to_vec();
        let framed = wrap_snapshot_frame(payload.clone());
        let (kind, rest) = parse_frame(&framed).unwrap();
        assert_eq!(kind, FRAME_SNAPSHOT);
        assert_eq!(rest, payload.as_slice());
    }

    #[test]
    fn update_round_trip() {
        let payload = b"delta bytes".to_vec();
        let framed = wrap_update_frame(payload.clone());
        let (kind, rest) = parse_frame(&framed).unwrap();
        assert_eq!(kind, FRAME_UPDATE);
        assert_eq!(rest, payload.as_slice());
    }
}
