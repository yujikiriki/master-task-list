//! Native tests for `select_recovery` and restored-snapshot peer exchange.

use core::{decide, Bucket, Command, TaskId, TaskText, Timestamp, TopicId, TopicName};
use shell::crdt::{CrdtDoc, Origin};
use shell::store::{select_recovery, RecoveryOutcome};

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
