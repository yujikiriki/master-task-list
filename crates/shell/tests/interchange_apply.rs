//! Native test: core::interchange applied through the real CrdtDoc (spec 004, T016).

use core::interchange::{merge_ops, validate_json};
use core::{decide, Bucket, Command, TaskId, TaskText, Timestamp, TopicId, TopicName};
use shell::crdt::CrdtDoc;

fn seeded_doc() -> CrdtDoc {
    let mut state = core::TaskState::empty();
    let topic = TopicId::new("Finance");
    state
        .topics
        .insert(topic.clone(), TopicName::new("Finance"));
    let doc = CrdtDoc::from_task_state(&state);
    let ops = decide(
        &doc.read_state(),
        Command::AddTask {
            text: TaskText::try_new("Existing task").unwrap(),
            bucket: Bucket::ImmediateFinancial,
            year: None,
            topic: Some(topic),
        },
        Timestamp::from_millis(1),
        TaskId::new("existing-1"),
    )
    .unwrap();
    doc.apply(&ops).unwrap();
    doc
}

#[test]
fn merge_appends_existing_tasks_remain_and_topic_collapses() {
    let doc = seeded_doc();
    let json = r#"{"schema":"master-task-list/v1","topics":["Finance","Home"],"tasks":[
        {"id":"file-id-a","text":"Imported one","completed":false,"bucket":"active","year":null,"topic":"Home"},
        {"id":"file-id-b","text":"Imported two","completed":true,"bucket":"someday","year":"2027","topic":"Finance"}
    ]}"#;
    let portfolio = validate_json(json).unwrap();
    let fresh_ids = vec![TaskId::new("fresh-a"), TaskId::new("fresh-b")];
    let ops = merge_ops(
        &doc.read_state(),
        &portfolio,
        &fresh_ids,
        Timestamp::from_millis(5),
    );
    doc.apply(&ops).unwrap();

    let state = doc.read_state();
    assert_eq!(
        state.tasks.len(),
        3,
        "existing task remains plus two imported"
    );
    assert!(state.tasks.contains_key(&TaskId::new("existing-1")));
    assert!(state.tasks.contains_key(&TaskId::new("fresh-a")));
    assert!(state.tasks.contains_key(&TaskId::new("fresh-b")));
    // "Finance" pre-existing + "Home" new = two topics, not three (collapsed by name).
    assert_eq!(state.topics.len(), 2);
    assert_eq!(
        state
            .tasks
            .get(&TaskId::new("fresh-b"))
            .unwrap()
            .text
            .as_str(),
        "Imported two"
    );
}

#[test]
fn replace_from_task_state_reproduces_imported_visible_state() {
    let now = Timestamp::from_millis(9);
    let json = r#"{"schema":"master-task-list/v1","topics":["Health"],"tasks":[
        {"id":"only-task","text":"Only task","completed":false,"bucket":"experiment","year":"2028","topic":"Health"}
    ]}"#;
    let portfolio = validate_json(json).unwrap();
    let task_state = portfolio.to_task_state(now);
    let doc = CrdtDoc::from_task_state(&task_state);

    let state = doc.read_state();
    assert_eq!(state.order, vec![TaskId::new("only-task")]);
    let task = state.tasks.get(&TaskId::new("only-task")).unwrap();
    assert_eq!(task.text.as_str(), "Only task");
    assert!(!task.completed);
    assert_eq!(task.bucket, Bucket::Experiments);
    assert_eq!(task.year.as_ref().unwrap().as_str(), "2028");
    assert_eq!(task.topic.as_ref().unwrap().as_str(), "Health");
    assert_eq!(state.topics.len(), 1);
}
