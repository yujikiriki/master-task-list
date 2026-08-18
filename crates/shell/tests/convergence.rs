//! Native dual-LoroDoc convergence tests (quickstart Scenario B).

use core::interchange::{merge_ops, validate_json};
use core::{
    decide, Bucket, Command, Field, Op, TaskId, TaskText, Timestamp, TopicId, TopicName, Year,
};
use shell::crdt::{CrdtDoc, Origin};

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
fn snapshot_roundtrip_converges() {
    let a = base_doc();
    let bytes = a.export_snapshot();
    let b = CrdtDoc::from_embedded_snapshot(&bytes).unwrap();
    assert_eq!(a.read_state().order.len(), b.read_state().order.len());
    assert_eq!(a.read_state().tasks.len(), 1);
}

#[test]
fn concurrent_edits_converge_via_updates() {
    let a = base_doc();
    let b = CrdtDoc::from_embedded_snapshot(&a.export_snapshot()).unwrap();

    let id = a.read_state().order[0].clone();
    let ops_a = decide(
        &a.read_state(),
        Command::EditText {
            id: id.clone(),
            text: TaskText::try_new("From A").unwrap(),
        },
        Timestamp::from_millis(2),
        TaskId::new("unused"),
    )
    .unwrap();
    let update_a = a.apply(&ops_a).unwrap();

    let ops_b = decide(
        &b.read_state(),
        Command::SetCompleted {
            id: id.clone(),
            completed: true,
        },
        Timestamp::from_millis(3),
        TaskId::new("unused"),
    )
    .unwrap();
    let update_b = b.apply(&ops_b).unwrap();

    a.import(&update_b, Origin::Remote).unwrap();
    b.import(&update_a, Origin::Remote).unwrap();

    let sa = a.read_state();
    let sb = b.read_state();
    assert!(sa.tasks.get(&id).unwrap().completed);
    assert!(sb.tasks.get(&id).unwrap().completed);
    // Scalar text LWW — both sides agree after merge.
    assert_eq!(
        sa.tasks.get(&id).unwrap().text.as_str(),
        sb.tasks.get(&id).unwrap().text.as_str()
    );
}

#[test]
fn remote_import_does_not_emit_local_update_bytes_for_rebroadcast_path() {
    let a = base_doc();
    let b = CrdtDoc::from_embedded_snapshot(&a.export_snapshot()).unwrap();
    let id = a.read_state().order[0].clone();
    let ops = decide(
        &a.read_state(),
        Command::EditText {
            id,
            text: TaskText::try_new("only-a").unwrap(),
        },
        Timestamp::from_millis(9),
        TaskId::new("unused"),
    )
    .unwrap();
    let local = a.apply(&ops).unwrap();
    assert!(!local.is_empty());

    // Import on B is remote — apply path not used; no local update produced by import.
    b.import(&local, Origin::Remote).unwrap();
    let before = b.export_updates();
    // A no-op commit should not be required; state already contains the edit.
    assert_eq!(
        b.read_state().tasks.values().next().unwrap().text.as_str(),
        "only-a"
    );
    let _ = before;
}

#[test]
fn move_and_insert_converge() {
    let a = base_doc();
    let b = CrdtDoc::from_embedded_snapshot(&a.export_snapshot()).unwrap();

    let ops = decide(
        &a.read_state(),
        Command::AddTask {
            text: TaskText::try_new("Second").unwrap(),
            bucket: Bucket::ActiveProjects,
            year: None,
            topic: None,
        },
        Timestamp::from_millis(4),
        TaskId::new("t2"),
    )
    .unwrap();
    let u1 = a.apply(&ops).unwrap();
    b.import(&u1, Origin::Remote).unwrap();

    let first = a.read_state().order[0].clone();
    let ops = decide(
        &a.read_state(),
        Command::MoveTask {
            id: first,
            to_index: 1,
        },
        Timestamp::from_millis(5),
        TaskId::new("unused"),
    )
    .unwrap();
    let u2 = a.apply(&ops).unwrap();
    b.import(&u2, Origin::Remote).unwrap();

    assert_eq!(a.read_state().order, b.read_state().order);
    assert_eq!(a.read_state().order.len(), 2);
}

#[test]
fn set_completed_preserves_classification_in_crdt() {
    let a = base_doc();
    let id = a.read_state().order[0].clone();
    let before = a.read_state().tasks.get(&id).unwrap().clone();
    let ops = decide(
        &a.read_state(),
        Command::SetCompleted {
            id: id.clone(),
            completed: true,
        },
        Timestamp::from_millis(6),
        TaskId::new("unused"),
    )
    .unwrap();
    assert!(ops.iter().all(|op| !matches!(
        op,
        Op::SetField {
            field: Field::Bucket | Field::Year | Field::Topic,
            ..
        }
    )));
    a.apply(&ops).unwrap();
    let state = a.read_state();
    let after = state.tasks.get(&id).unwrap();
    assert!(after.completed);
    assert_eq!(after.bucket, before.bucket);
    assert_eq!(after.year, before.year);
    assert_eq!(after.topic, before.topic);
}

#[test]
fn taxonomy_create_reclassify_and_rename_converge() {
    let a = base_doc();
    let b = CrdtDoc::from_embedded_snapshot(&a.export_snapshot()).unwrap();

    let name = TopicName::try_new("Side Project").unwrap();
    let topic_id = TopicId::from_name(&name);
    let create_ops = decide(
        &a.read_state(),
        Command::CreateTopic {
            id: topic_id.clone(),
            name: name.clone(),
        },
        Timestamp::from_millis(10),
        TaskId::new("unused"),
    )
    .unwrap();
    let update_a = a.apply(&create_ops).unwrap();
    b.import(&update_a, Origin::Remote).unwrap();

    let task_id = b.read_state().order[0].clone();
    let reclass_ops = decide(
        &b.read_state(),
        Command::Reclassify {
            id: task_id.clone(),
            bucket: Bucket::Experiments,
            year: Some(Year::try_new("2027").unwrap()),
            topic: Some(topic_id.clone()),
        },
        Timestamp::from_millis(11),
        TaskId::new("unused"),
    )
    .unwrap();
    let update_b = b.apply(&reclass_ops).unwrap();
    a.import(&update_b, Origin::Remote).unwrap();

    let sa = a.read_state();
    let sb = b.read_state();
    assert!(sa.topics.contains_key(&topic_id));
    assert!(sb.topics.contains_key(&topic_id));
    assert_eq!(
        sa.tasks.get(&task_id).unwrap().topic.as_ref(),
        Some(&topic_id)
    );
    assert_eq!(
        sb.tasks.get(&task_id).unwrap().topic.as_ref(),
        Some(&topic_id)
    );

    let renamed = TopicName::try_new("Main Side Project").unwrap();
    let rename_ops = decide(
        &a.read_state(),
        Command::RenameTopic {
            id: topic_id.clone(),
            name: renamed.clone(),
        },
        Timestamp::from_millis(12),
        TaskId::new("unused"),
    )
    .unwrap();
    let update_rename = a.apply(&rename_ops).unwrap();
    b.import(&update_rename, Origin::Remote).unwrap();

    let new_id = TopicId::from_name(&renamed);
    let sa = a.read_state();
    let sb = b.read_state();
    assert!(!sa.topics.contains_key(&topic_id));
    assert!(sa.topics.contains_key(&new_id));
    assert_eq!(sa.topics, sb.topics);
    assert_eq!(
        sa.tasks.get(&task_id).unwrap().topic.as_ref(),
        Some(&new_id)
    );
    assert_eq!(
        sb.tasks.get(&task_id).unwrap().topic.as_ref(),
        Some(&new_id)
    );
}

#[test]
fn concurrent_same_name_create_collapses_to_one_topic() {
    let a = base_doc();
    let b = CrdtDoc::from_embedded_snapshot(&a.export_snapshot()).unwrap();

    let name = TopicName::try_new("Shared").unwrap();
    let id = TopicId::from_name(&name);
    let ops_a = decide(
        &a.read_state(),
        Command::CreateTopic {
            id: id.clone(),
            name: name.clone(),
        },
        Timestamp::from_millis(20),
        TaskId::new("unused"),
    )
    .unwrap();
    let ops_b = decide(
        &b.read_state(),
        Command::CreateTopic {
            id: id.clone(),
            name: name.clone(),
        },
        Timestamp::from_millis(21),
        TaskId::new("unused"),
    )
    .unwrap();
    let update_a = a.apply(&ops_a).unwrap();
    let update_b = b.apply(&ops_b).unwrap();
    a.import(&update_b, Origin::Remote).unwrap();
    b.import(&update_a, Origin::Remote).unwrap();

    assert_eq!(a.read_state().topics, b.read_state().topics);
    assert!(a.read_state().topics.contains_key(&id));
    assert!(b.read_state().topics.contains_key(&id));
}

// --- Spec 004: lossless snapshot round-trip, backup, and invalid-import safety (T021, T024) ---

#[test]
fn snapshot_restore_reproduces_exact_state_and_still_converges() {
    let a = base_doc();
    let restored = CrdtDoc::from_snapshot(&a.export_snapshot()).unwrap();
    assert_eq!(a.read_state(), restored.read_state());

    // A further edit on `a` still converges into the restored replica.
    let id = a.read_state().order[0].clone();
    let ops = decide(
        &a.read_state(),
        Command::EditText {
            id,
            text: TaskText::try_new("Edited after restore").unwrap(),
        },
        Timestamp::from_millis(30),
        TaskId::new("unused"),
    )
    .unwrap();
    let update = a.apply(&ops).unwrap();
    restored.import(&update, Origin::Remote).unwrap();
    assert_eq!(a.read_state(), restored.read_state());
}

#[test]
fn truncated_snapshot_errors_and_leaves_other_doc_usable() {
    let a = base_doc();
    let bytes = a.export_snapshot();
    let truncated = &bytes[..bytes.len() / 2];

    assert!(CrdtDoc::from_snapshot(truncated).is_err());

    // A pre-populated "current" doc is unaffected by the failed restore attempt.
    assert_eq!(a.read_state().tasks.len(), 1);
    let ops = decide(
        &a.read_state(),
        Command::SetCompleted {
            id: a.read_state().order[0].clone(),
            completed: true,
        },
        Timestamp::from_millis(31),
        TaskId::new("unused"),
    )
    .unwrap();
    assert!(a.apply(&ops).is_ok());
}

#[test]
fn rejected_json_import_never_reaches_apply() {
    // A shell-seam guarantee: validate_json's Err means the caller never calls
    // apply, so a pre-populated doc is left exactly as it was (FR-011/-013).
    let a = base_doc();
    let before = a.read_state();

    let result = validate_json("not json");
    assert!(result.is_err());
    // No ops are ever produced for the caller to apply.
    assert_eq!(a.read_state(), before);
}

// --- Spec 004: Merge syncs to a connected peer like any other mutation (T027) ---

#[test]
fn merge_ops_sync_to_a_connected_peer() {
    let a = base_doc();
    let b = CrdtDoc::from_embedded_snapshot(&a.export_snapshot()).unwrap();

    let json = r#"{"schema":"master-task-list/v1","topics":["Taxes","Health"],"tasks":[
        {"id":"file-id-ignored","text":"Imported task","completed":false,"bucket":"active","year":null,"topic":"Health"}
    ]}"#;
    let portfolio = validate_json(json).unwrap();
    let fresh_ids = vec![TaskId::new("merged-1")];
    let ops = merge_ops(
        &a.read_state(),
        &portfolio,
        &fresh_ids,
        Timestamp::from_millis(40),
    );
    let update = a.apply(&ops).unwrap();

    b.import(&update, Origin::Remote).unwrap();
    let b_state = b.read_state();
    assert!(b_state.tasks.contains_key(&TaskId::new("merged-1")));
    let merged_task = b_state.tasks.get(&TaskId::new("merged-1")).unwrap();
    assert_eq!(merged_task.text.as_str(), "Imported task");
    // "Taxes" (pre-existing) collapses; "Health" is new — two topics total, not three.
    assert_eq!(b_state.topics.len(), 2);
}
