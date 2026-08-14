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
}
