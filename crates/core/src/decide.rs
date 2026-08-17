//! Pure decide: Command → Ops (or Rejected).

use crate::command::{Command, Field, Op, Rejected, Value};
use crate::model::{Metadata, Task, TaskId, TaskState, Timestamp, TopicId};

/// Time and new task ids are supplied by the shell (FCIS).
pub fn decide(
    state: &TaskState,
    cmd: Command,
    now: Timestamp,
    new_task_id: TaskId,
) -> Result<Vec<Op>, Rejected> {
    match cmd {
        Command::AddTask {
            text,
            bucket,
            year,
            topic,
        } => {
            require_known_topic(state, topic.as_ref())?;
            let at = state.order.len();
            let task = Task {
                id: new_task_id,
                text,
                completed: false,
                bucket,
                year,
                topic,
                created_at: now,
                updated_at: now,
                metadata: Metadata::new(),
            };
            Ok(vec![Op::InsertTask { at, task }])
        }
        Command::EditText { id, text } => {
            require_task(state, &id)?;
            Ok(vec![
                Op::SetField {
                    id: id.clone(),
                    field: Field::Text,
                    value: Value::Text(text),
                },
                bump_updated(id, now),
            ])
        }
        Command::SetCompleted { id, completed } => {
            require_task(state, &id)?;
            Ok(vec![
                Op::SetField {
                    id: id.clone(),
                    field: Field::Completed,
                    value: Value::Bool(completed),
                },
                bump_updated(id, now),
            ])
        }
        Command::MoveTask { id, to_index } => {
            require_task(state, &id)?;
            let len = state.order.len();
            if to_index >= len {
                return Err(Rejected::IndexOutOfRange { to_index, len });
            }
            Ok(vec![Op::Move { id, to_index }])
        }
        Command::Reclassify {
            id,
            bucket,
            year,
            topic,
        } => {
            require_task(state, &id)?;
            require_known_topic(state, topic.as_ref())?;
            Ok(vec![
                Op::SetField {
                    id: id.clone(),
                    field: Field::Bucket,
                    value: Value::Bucket(bucket),
                },
                Op::SetField {
                    id: id.clone(),
                    field: Field::Year,
                    value: Value::Year(year),
                },
                Op::SetField {
                    id: id.clone(),
                    field: Field::Topic,
                    value: Value::Topic(topic),
                },
                bump_updated(id, now),
            ])
        }
        Command::CreateTopic { id, name } => {
            if name.as_str().is_empty() {
                return Err(Rejected::EmptyTopicName);
            }
            let expected = TopicId::from_name(&name);
            if id != expected {
                return Err(Rejected::TopicIdNameMismatch);
            }
            if state.topics.contains_key(&id) {
                return Err(Rejected::DuplicateTopicName);
            }
            if topic_name_taken(state, name.as_str(), None) {
                return Err(Rejected::DuplicateTopicName);
            }
            Ok(vec![Op::SetTopic { id, name }])
        }
        Command::RenameTopic { id, name } => {
            if name.as_str().is_empty() {
                return Err(Rejected::EmptyTopicName);
            }
            if !state.topics.contains_key(&id) {
                return Err(Rejected::UnknownTopic(id));
            }
            let new_id = TopicId::from_name(&name);
            if topic_name_taken(state, name.as_str(), Some(&id)) {
                return Err(Rejected::DuplicateTopicName);
            }
            let mut ops = vec![Op::SetTopic {
                id: new_id.clone(),
                name: name.clone(),
            }];
            if new_id != id {
                ops.push(Op::RemoveTopic { id: id.clone() });
                for task_id in tasks_with_topic(state, &id) {
                    ops.push(Op::SetField {
                        id: task_id,
                        field: Field::Topic,
                        value: Value::Topic(Some(new_id.clone())),
                    });
                }
            }
            Ok(ops)
        }
    }
}

fn bump_updated(id: TaskId, now: Timestamp) -> Op {
    Op::SetField {
        id,
        field: Field::UpdatedAt,
        value: Value::Timestamp(now),
    }
}

fn require_task<'a>(state: &'a TaskState, id: &TaskId) -> Result<&'a Task, Rejected> {
    state
        .tasks
        .get(id)
        .ok_or_else(|| Rejected::UnknownTaskId(id.clone()))
}

fn require_known_topic(state: &TaskState, topic: Option<&TopicId>) -> Result<(), Rejected> {
    if let Some(topic) = topic {
        if !state.topics.contains_key(topic) {
            return Err(Rejected::UnknownTopic(topic.clone()));
        }
    }
    Ok(())
}

fn topic_name_taken(state: &TaskState, name: &str, except: Option<&TopicId>) -> bool {
    state.topics.iter().any(|(id, topic_name)| {
        if except.is_some_and(|e| e == id) {
            return false;
        }
        topic_name.as_str() == name
    })
}

fn tasks_with_topic(state: &TaskState, topic: &TopicId) -> Vec<TaskId> {
    state
        .order
        .iter()
        .filter(|id| {
            state
                .tasks
                .get(*id)
                .and_then(|t| t.topic.as_ref())
                .is_some_and(|t| t == topic)
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::model::{Bucket, TaskText, TopicName, Year};

    fn sample_state() -> TaskState {
        let id = TaskId::new("t1");
        let topic = TopicId::new("Taxes");
        let task = Task {
            id: id.clone(),
            text: TaskText::try_new("Pay taxes").unwrap(),
            completed: false,
            bucket: Bucket::ImmediateFinancial,
            year: Some(Year::try_new("2026").unwrap()),
            topic: Some(topic.clone()),
            created_at: Timestamp::from_millis(1),
            updated_at: Timestamp::from_millis(1),
            metadata: Metadata::new(),
        };
        let mut state = TaskState::empty();
        state.order.push(id);
        state.tasks.insert(task.id.clone(), task);
        state
            .topics
            .insert(topic, TopicName::new("Taxes"));
        state
    }

    #[test]
    fn rejects_unknown_id() {
        let state = sample_state();
        let err = decide(
            &state,
            Command::SetCompleted {
                id: TaskId::new("missing"),
                completed: true,
            },
            Timestamp::from_millis(2),
            TaskId::new("unused"),
        )
        .unwrap_err();
        assert!(matches!(err, Rejected::UnknownTaskId(_)));
    }

    #[test]
    fn set_completed_does_not_clear_classification() {
        let state = sample_state();
        let ops = decide(
            &state,
            Command::SetCompleted {
                id: TaskId::new("t1"),
                completed: true,
            },
            Timestamp::from_millis(2),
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
        assert!(ops.iter().any(|op| matches!(
            op,
            Op::SetField {
                field: Field::Completed,
                value: Value::Bool(true),
                ..
            }
        )));
    }

    #[test]
    fn rejects_unknown_topic_on_reclassify() {
        let state = sample_state();
        let err = decide(
            &state,
            Command::Reclassify {
                id: TaskId::new("t1"),
                bucket: Bucket::ActiveProjects,
                year: Some(Year::try_new("2026").unwrap()),
                topic: Some(TopicId::new("Nope")),
            },
            Timestamp::from_millis(2),
            TaskId::new("unused"),
        )
        .unwrap_err();
        assert!(matches!(err, Rejected::UnknownTopic(_)));
    }

    #[test]
    fn rejects_move_out_of_range() {
        let state = sample_state();
        let err = decide(
            &state,
            Command::MoveTask {
                id: TaskId::new("t1"),
                to_index: 5,
            },
            Timestamp::from_millis(2),
            TaskId::new("unused"),
        )
        .unwrap_err();
        assert!(matches!(
            err,
            Rejected::IndexOutOfRange {
                to_index: 5,
                len: 1
            }
        ));
    }

    #[test]
    fn create_topic_succeeds() {
        let state = sample_state();
        let name = TopicName::try_new("New Topic").unwrap();
        let id = TopicId::from_name(&name);
        let ops = decide(
            &state,
            Command::CreateTopic {
                id: id.clone(),
                name: name.clone(),
            },
            Timestamp::from_millis(2),
            TaskId::new("unused"),
        )
        .unwrap();
        assert_eq!(
            ops,
            vec![Op::SetTopic {
                id,
                name,
            }]
        );
    }

    #[test]
    fn create_topic_rejects_empty_name() {
        let state = sample_state();
        let err = decide(
            &state,
            Command::CreateTopic {
                id: TopicId::new("x"),
                name: TopicName::new(""),
            },
            Timestamp::from_millis(2),
            TaskId::new("unused"),
        )
        .unwrap_err();
        assert_eq!(err, Rejected::EmptyTopicName);
    }

    #[test]
    fn create_topic_rejects_id_name_mismatch() {
        let state = sample_state();
        let name = TopicName::try_new("Alpha").unwrap();
        let err = decide(
            &state,
            Command::CreateTopic {
                id: TopicId::new("Beta"),
                name,
            },
            Timestamp::from_millis(2),
            TaskId::new("unused"),
        )
        .unwrap_err();
        assert_eq!(err, Rejected::TopicIdNameMismatch);
    }

    #[test]
    fn create_topic_rejects_duplicate_name() {
        let state = sample_state();
        let name = TopicName::try_new("Taxes").unwrap();
        let err = decide(
            &state,
            Command::CreateTopic {
                id: TopicId::from_name(&name),
                name,
            },
            Timestamp::from_millis(2),
            TaskId::new("unused"),
        )
        .unwrap_err();
        assert_eq!(err, Rejected::DuplicateTopicName);
    }

    #[test]
    fn rename_topic_retargets_tasks() {
        let state = sample_state();
        let new_name = TopicName::try_new("Tax Filing").unwrap();
        let new_id = TopicId::from_name(&new_name);
        let ops = decide(
            &state,
            Command::RenameTopic {
                id: TopicId::new("Taxes"),
                name: new_name.clone(),
            },
            Timestamp::from_millis(2),
            TaskId::new("unused"),
        )
        .unwrap();
        assert!(ops.iter().any(|op| matches!(
            op,
            Op::SetTopic { id, name } if *id == new_id && *name == new_name
        )));
        assert!(ops.iter().any(|op| matches!(
            op,
            Op::RemoveTopic { id } if *id == TopicId::new("Taxes")
        )));
        assert!(ops.iter().any(|op| matches!(
            op,
            Op::SetField {
                field: Field::Topic,
                value: Value::Topic(Some(t)),
                ..
            } if *t == new_id
        )));
    }

    #[test]
    fn reclassify_onto_renamed_topic_succeeds_after_apply() {
        let mut state = sample_state();
        let new_name = TopicName::try_new("Tax Filing").unwrap();
        let new_id = TopicId::from_name(&new_name);
        let rename_ops = decide(
            &state,
            Command::RenameTopic {
                id: TopicId::new("Taxes"),
                name: new_name,
            },
            Timestamp::from_millis(2),
            TaskId::new("unused"),
        )
        .unwrap();
        for op in rename_ops {
            apply_op(&mut state, &op);
        }
        let ops = decide(
            &state,
            Command::Reclassify {
                id: TaskId::new("t1"),
                bucket: Bucket::ActiveProjects,
                year: Some(Year::try_new("2026").unwrap()),
                topic: Some(new_id),
            },
            Timestamp::from_millis(3),
            TaskId::new("unused"),
        );
        assert!(ops.is_ok());
    }

    fn apply_op(state: &mut TaskState, op: &Op) {
        match op {
            Op::InsertTask { at, task } => {
                state.order.insert(*at, task.id.clone());
                state.tasks.insert(task.id.clone(), task.clone());
            }
            Op::SetField { id, field, value } => {
                let Some(task) = state.tasks.get_mut(id) else {
                    return;
                };
                match (field, value) {
                    (Field::Text, Value::Text(t)) => task.text = t.clone(),
                    (Field::Completed, Value::Bool(b)) => task.completed = *b,
                    (Field::Bucket, Value::Bucket(b)) => task.bucket = *b,
                    (Field::Year, Value::Year(y)) => task.year = y.clone(),
                    (Field::Topic, Value::Topic(t)) => task.topic = t.clone(),
                    (Field::UpdatedAt, Value::Timestamp(ts)) => task.updated_at = *ts,
                    _ => {}
                }
            }
            Op::Move { id, to_index } => {
                if let Some(from) = state.order.iter().position(|x| x == id) {
                    let task_id = state.order.remove(from);
                    state.order.insert(*to_index, task_id);
                }
            }
            Op::SetTopic { id, name } => {
                state.topics.insert(id.clone(), name.clone());
            }
            Op::RemoveTopic { id } => {
                state.topics.remove(id);
            }
        }
    }
}
