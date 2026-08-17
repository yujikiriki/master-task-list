//! Native tests for `select_recovery`, fallback encoding, and record rotation.

use core::{decide, Bucket, Command, TaskId, TaskText, Timestamp, TopicId, TopicName};
use shell::crdt::{CrdtDoc, Origin};
use shell::store::{
    decode_fallback_record, encode_fallback_record, fallback_storage_key, fnv1a_hash,
    rotate_record, select_recovery, LocalStoreRecord, RecoveryOutcome, StoreError,
    DEFAULT_DEVICE_LABEL,
};

fn good_snapshot() -> Vec<u8> {
    CrdtDoc::new_empty().export_snapshot()
}

fn base_doc() -> CrdtDoc {
    let mut state = core::TaskState::empty();
    let topic = TopicId::new("Taxes");
    state
        .topics
        .insert(topic.clone(), TopicName::new("Taxes"));
    let doc = CrdtDoc::from_task_state(&state);
    let ops = decide(
        &doc.read_state(),
        Command::AddTask {
            text: TaskText::try_new("Seed task").unwrap(),
            bucket: Bucket::ImmediateFinancial,
            year: None,
            topic: Some(topic),
        },
        Timestamp::from_millis(1),
        TaskId::new("seed"),
    )
    .unwrap();
    doc.apply(&ops).unwrap();
    doc
}

#[test]
fn good_current_is_loaded() {
    let bytes = good_snapshot();
    assert_eq!(
        select_recovery(Some(&bytes), None),
        RecoveryOutcome::Loaded
    );
}

#[test]
fn corrupt_current_good_previous_recovers() {
    let prev = good_snapshot();
    assert_eq!(
        select_recovery(Some(b"not-a-loro-snapshot"), Some(&prev)),
        RecoveryOutcome::RecoveredFromPrevious
    );
}

#[test]
fn both_corrupt_is_unrecoverable() {
    assert_eq!(
        select_recovery(Some(b"bad"), Some(b"also-bad")),
        RecoveryOutcome::Unrecoverable
    );
}

#[test]
fn both_absent_is_no_local_state() {
    assert_eq!(select_recovery(None, None), RecoveryOutcome::NoLocalState);
}

#[test]
fn rotate_record_moves_current_to_previous() {
    let first = good_snapshot();
    let second = base_doc().export_snapshot();
    let rec1 = rotate_record(None, first.clone(), 1, None);
    assert_eq!(rec1.current_snapshot, first);
    assert!(rec1.previous_snapshot.is_none());
    assert_eq!(rec1.device_label, DEFAULT_DEVICE_LABEL);

    let rec2 = rotate_record(Some(&rec1), second.clone(), 1, None);
    assert_eq!(rec2.current_snapshot, second);
    assert_eq!(rec2.previous_snapshot, Some(first));
}

#[test]
fn rotate_record_skips_empty_current_for_previous() {
    let nonempty = good_snapshot();
    let existing = LocalStoreRecord {
        schema_version: 1,
        current_snapshot: Vec::new(),
        previous_snapshot: Some(nonempty.clone()),
        device_label: DEFAULT_DEVICE_LABEL.to_owned(),
    };
    let next = rotate_record(Some(&existing), vec![1, 2, 3], 1, None);
    assert_eq!(next.previous_snapshot, Some(nonempty));
    assert_eq!(next.current_snapshot, vec![1, 2, 3]);
}

#[test]
fn fallback_encode_decode_roundtrip() {
    let record = LocalStoreRecord {
        schema_version: 2,
        current_snapshot: good_snapshot(),
        previous_snapshot: Some(vec![9, 8, 7]),
        device_label: "Kitchen tablet".into(),
    };
    let json = encode_fallback_record(&record).expect("encode");
    let decoded = decode_fallback_record(&json).expect("decode");
    assert_eq!(decoded, record);
}

#[test]
fn decode_corrupt_fallback_payload_fails() {
    let err = decode_fallback_record("not-json").unwrap_err();
    assert!(matches!(err, StoreError::DecodeFailed(_)));
}

#[test]
fn fallback_storage_key_scopes_by_pathname() {
    let a = fallback_storage_key("/tmp/copy-a.html");
    let b = fallback_storage_key("/tmp/copy-b.html");
    assert_ne!(a, b);
    assert_eq!(a, fallback_storage_key("/tmp/copy-a.html"));
    assert!(a.starts_with("master-task-list:v1:"));
    assert_ne!(fnv1a_hash("/a"), fnv1a_hash("/b"));
}

/// A `CrdtDoc` restored via the LocalStore import path still participates in
/// Milestone 1's full-snapshot-exchange-on-open flow (contracts/peer-sync.md).
#[test]
fn restored_snapshot_exchanges_and_converges() {
    let a = base_doc();
    let persisted = a.export_snapshot();
    assert_eq!(
        select_recovery(Some(&persisted), None),
        RecoveryOutcome::Loaded
    );

    let restored = CrdtDoc::from_snapshot(&persisted).unwrap();
    let other = CrdtDoc::from_snapshot(&restored.export_snapshot()).unwrap();

    let id = restored.read_state().order[0].clone();
    let ops = decide(
        &restored.read_state(),
        Command::EditText {
            id: id.clone(),
            text: TaskText::try_new("offline-restored").unwrap(),
        },
        Timestamp::from_millis(2),
        TaskId::new("unused"),
    )
    .unwrap();
    restored.apply(&ops).unwrap();

    let ops = decide(
        &other.read_state(),
        Command::SetCompleted {
            id: id.clone(),
            completed: true,
        },
        Timestamp::from_millis(3),
        TaskId::new("unused"),
    )
    .unwrap();
    other.apply(&ops).unwrap();

    // Full snapshot exchange on reconnect, same as on_channel_open.
    other
        .import(&restored.export_snapshot(), Origin::Remote)
        .unwrap();
    restored
        .import(&other.export_snapshot(), Origin::Remote)
        .unwrap();

    let sa = restored.read_state();
    let sb = other.read_state();
    assert_eq!(sa.tasks.get(&id).unwrap().text.as_str(), "offline-restored");
    assert_eq!(sb.tasks.get(&id).unwrap().text.as_str(), "offline-restored");
    assert!(sa.tasks.get(&id).unwrap().completed);
    assert!(sb.tasks.get(&id).unwrap().completed);
}
