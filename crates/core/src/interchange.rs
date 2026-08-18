//! Human-readable `master-task-list/v1` JSON interchange (spec 004).
//!
//! JSON is a projection of `TaskState`, not canonical storage: this DTO is
//! hand-written and deliberately decoupled from internal storage so that
//! `TaskState` can evolve without breaking existing export files.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::command::Op;
use crate::model::{
    Bucket, Metadata, Task, TaskId, TaskState, TaskText, Timestamp, TopicId, TopicName, Year,
};

pub const SCHEMA_V1: &str = "master-task-list/v1";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PortfolioV1 {
    schema: String,
    topics: Vec<String>,
    tasks: Vec<TaskV1>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TaskV1 {
    id: String,
    text: String,
    completed: bool,
    bucket: String,
    #[serde(default)]
    year: Option<String>,
    #[serde(default)]
    topic: Option<String>,
}

/// Rejection returned by [`validate_json`]. No variant carries a partial [`Portfolio`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    NotJson,
    UnsupportedSchema { found: String },
    Malformed { detail: String },
    InvalidField { detail: String },
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportError::NotJson => f.write_str("this file isn't valid JSON"),
            ImportError::UnsupportedSchema { found } => {
                write!(f, "unsupported or unrecognized file version: {found}")
            }
            ImportError::Malformed { detail } => {
                write!(f, "this file isn't a Master Task List export: {detail}")
            }
            ImportError::InvalidField { detail } => {
                write!(f, "the file contains an invalid value: {detail}")
            }
        }
    }
}

/// A fully validated import: can only hold data that already passed every
/// model constructor and referential-integrity check (parse-don't-validate).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Portfolio {
    pub topics: Vec<TopicName>,
    pub tasks: Vec<PortfolioTask>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortfolioTask {
    pub id: TaskId,
    pub text: TaskText,
    pub completed: bool,
    pub bucket: Bucket,
    pub year: Option<Year>,
    pub topic: Option<TopicId>,
}

/// Project the current document to readable `v1` JSON. Read-only.
pub fn export_json(state: &TaskState) -> String {
    let topics: Vec<String> = state
        .topics
        .values()
        .map(|name| name.as_str().to_owned())
        .collect();

    let tasks: Vec<TaskV1> = state
        .order
        .iter()
        .filter_map(|id| state.tasks.get(id))
        .map(|task| TaskV1 {
            id: task.id.as_str().to_owned(),
            text: task.text.as_str().to_owned(),
            completed: task.completed,
            bucket: task.bucket.as_key().to_owned(),
            year: task.year.as_ref().map(|y| y.as_str().to_owned()),
            topic: task
                .topic
                .as_ref()
                .and_then(|topic_id| state.topics.get(topic_id))
                .map(|name| name.as_str().to_owned()),
        })
        .collect();

    let dto = PortfolioV1 {
        schema: SCHEMA_V1.to_owned(),
        topics,
        tasks,
    };
    serde_json::to_string_pretty(&dto).expect("serialize portfolio")
}

/// Parse and fully validate untrusted JSON text. No partial value on error.
pub fn validate_json(input: &str) -> Result<Portfolio, ImportError> {
    let value: serde_json::Value = serde_json::from_str(input).map_err(|_| ImportError::NotJson)?;

    match value.get("schema").and_then(|v| v.as_str()) {
        Some(SCHEMA_V1) => {}
        Some(other) => {
            return Err(ImportError::UnsupportedSchema {
                found: other.to_owned(),
            })
        }
        None => {
            return Err(ImportError::UnsupportedSchema {
                found: "<missing>".to_owned(),
            })
        }
    }

    let dto: PortfolioV1 = serde_json::from_value(value).map_err(|e| ImportError::Malformed {
        detail: e.to_string(),
    })?;

    let mut topics: Vec<TopicName> = Vec::with_capacity(dto.topics.len());
    let mut seen_topic_names: BTreeSet<String> = BTreeSet::new();
    for raw in &dto.topics {
        let name = TopicName::try_new(raw).map_err(|_| ImportError::InvalidField {
            detail: format!("topic name '{raw}' must be non-empty after trim"),
        })?;
        if !seen_topic_names.insert(name.as_str().to_owned()) {
            return Err(ImportError::InvalidField {
                detail: format!("duplicate topic name '{}'", name.as_str()),
            });
        }
        topics.push(name);
    }

    let mut tasks: Vec<PortfolioTask> = Vec::with_capacity(dto.tasks.len());
    let mut seen_task_ids: BTreeSet<String> = BTreeSet::new();
    for raw_task in &dto.tasks {
        if !seen_task_ids.insert(raw_task.id.clone()) {
            return Err(ImportError::InvalidField {
                detail: format!("duplicate task id '{}'", raw_task.id),
            });
        }
        let text = TaskText::try_new(&raw_task.text).map_err(|_| ImportError::InvalidField {
            detail: format!("task '{}' has empty text", raw_task.id),
        })?;
        let bucket = Bucket::parse(&raw_task.bucket).ok_or_else(|| ImportError::InvalidField {
            detail: format!(
                "task '{}' has unknown bucket '{}'",
                raw_task.id, raw_task.bucket
            ),
        })?;
        let year = match &raw_task.year {
            Some(y) => Some(Year::try_new(y).map_err(|_| ImportError::InvalidField {
                detail: format!("task '{}' has invalid year '{}'", raw_task.id, y),
            })?),
            None => None,
        };
        let topic = match &raw_task.topic {
            Some(raw) => {
                let trimmed = raw.trim();
                if !seen_topic_names.contains(trimmed) {
                    return Err(ImportError::InvalidField {
                        detail: format!(
                            "task '{}' references unknown topic '{}'",
                            raw_task.id, raw
                        ),
                    });
                }
                Some(TopicId::new(trimmed))
            }
            None => None,
        };
        tasks.push(PortfolioTask {
            id: TaskId::new(raw_task.id.clone()),
            text,
            completed: raw_task.completed,
            bucket,
            year,
            topic,
        });
    }

    Ok(Portfolio { topics, tasks })
}

impl Portfolio {
    /// Build a full `TaskState` for Replace. Task ids come from the file;
    /// timestamps and default metadata come from the shell.
    pub fn to_task_state(&self, now: Timestamp) -> TaskState {
        let mut order = Vec::with_capacity(self.tasks.len());
        let mut tasks = BTreeMap::new();
        for t in &self.tasks {
            let task = Task {
                id: t.id.clone(),
                text: t.text.clone(),
                completed: t.completed,
                bucket: t.bucket,
                year: t.year.clone(),
                topic: t.topic.clone(),
                created_at: now,
                updated_at: now,
                metadata: Metadata::new(),
            };
            order.push(task.id.clone());
            tasks.insert(task.id.clone(), task);
        }

        let mut topics = BTreeMap::new();
        for name in &self.topics {
            topics.insert(TopicId::from_name(name), name.clone());
        }

        TaskState {
            order,
            tasks,
            topics,
            schema_version: 1,
        }
    }
}

/// Ops that add `imported`'s topics and tasks (fresh `ids`) to `current`,
/// appending at the tail. `SetTopic` precedes `InsertTask` so a task's topic
/// reference exists when applied. Total: callers guarantee `ids.len() ==
/// imported.tasks.len()`.
pub fn merge_ops(
    current: &TaskState,
    imported: &Portfolio,
    ids: &[TaskId],
    now: Timestamp,
) -> Vec<Op> {
    debug_assert_eq!(ids.len(), imported.tasks.len());

    let mut ops = Vec::with_capacity(imported.topics.len() + imported.tasks.len());
    for name in &imported.topics {
        ops.push(Op::SetTopic {
            id: TopicId::from_name(name),
            name: name.clone(),
        });
    }

    let base = current.order.len();
    for (i, (t, id)) in imported.tasks.iter().zip(ids.iter()).enumerate() {
        let task = Task {
            id: id.clone(),
            text: t.text.clone(),
            completed: t.completed,
            bucket: t.bucket,
            year: t.year.clone(),
            topic: t.topic.clone(),
            created_at: now,
            updated_at: now,
            metadata: Metadata::new(),
        };
        ops.push(Op::InsertTask { at: base + i, task });
    }
    ops
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_state() -> TaskState {
        let mut state = TaskState::empty();
        let topic_name = TopicName::try_new("Finance").unwrap();
        let topic_id = TopicId::from_name(&topic_name);
        state.topics.insert(topic_id.clone(), topic_name);

        let task = Task {
            id: TaskId::new("t-1"),
            text: TaskText::try_new("Renew passport").unwrap(),
            completed: false,
            bucket: Bucket::ImmediateFinancial,
            year: Some(Year::try_new("2026").unwrap()),
            topic: Some(topic_id),
            created_at: Timestamp::from_millis(1),
            updated_at: Timestamp::from_millis(1),
            metadata: Metadata::new(),
        };
        state.order.push(task.id.clone());
        state.tasks.insert(task.id.clone(), task);

        let task2 = Task {
            id: TaskId::new("t-2"),
            text: TaskText::try_new("Book dentist").unwrap(),
            completed: true,
            bucket: Bucket::SomedayMaybe,
            year: None,
            topic: None,
            created_at: Timestamp::from_millis(2),
            updated_at: Timestamp::from_millis(2),
            metadata: Metadata::new(),
        };
        state.order.push(task2.id.clone());
        state.tasks.insert(task2.id.clone(), task2);

        state
    }

    fn visible_eq(a: &TaskState, b: &TaskState) -> bool {
        if a.order != b.order || a.topics != b.topics {
            return false;
        }
        a.order.iter().all(|id| {
            let ta = a.tasks.get(id).unwrap();
            let tb = b.tasks.get(id).unwrap();
            ta.id == tb.id
                && ta.text == tb.text
                && ta.completed == tb.completed
                && ta.bucket == tb.bucket
                && ta.year == tb.year
                && ta.topic == tb.topic
        })
    }

    #[test]
    fn export_json_contains_schema_and_visible_fields() {
        let json = export_json(&fixture_state());
        assert!(json.contains("\"schema\": \"master-task-list/v1\""));
        assert!(json.contains("Renew passport"));
        assert!(json.contains("Finance"));
        assert!(json.contains("\"bucket\": \"financial\""));
    }

    #[test]
    fn export_is_read_only() {
        let state = fixture_state();
        let before = state.clone();
        let _ = export_json(&state);
        assert_eq!(state, before);
    }

    #[test]
    fn round_trip_preserves_visible_fields() {
        let state = fixture_state();
        let json = export_json(&state);
        let portfolio = validate_json(&json).expect("valid export round-trips");
        let restored = portfolio.to_task_state(Timestamp::from_millis(99));
        assert!(visible_eq(&state, &restored));
    }

    #[test]
    fn empty_portfolio_round_trips() {
        let state = TaskState::empty();
        let json = export_json(&state);
        let portfolio = validate_json(&json).expect("empty portfolio is valid");
        let restored = portfolio.to_task_state(Timestamp::from_millis(1));
        assert!(visible_eq(&state, &restored));
    }

    #[test]
    fn rejects_non_json() {
        assert_eq!(validate_json("not json"), Err(ImportError::NotJson));
    }

    #[test]
    fn rejects_missing_schema() {
        let err = validate_json(r#"{"topics": [], "tasks": []}"#).unwrap_err();
        assert_eq!(
            err,
            ImportError::UnsupportedSchema {
                found: "<missing>".to_owned()
            }
        );
    }

    #[test]
    fn rejects_unsupported_schema() {
        let err =
            validate_json(r#"{"schema": "other/v2", "topics": [], "tasks": []}"#).unwrap_err();
        assert_eq!(
            err,
            ImportError::UnsupportedSchema {
                found: "other/v2".to_owned()
            }
        );
    }

    #[test]
    fn rejects_missing_required_key() {
        let err = validate_json(r#"{"schema": "master-task-list/v1", "topics": []}"#).unwrap_err();
        assert!(matches!(err, ImportError::Malformed { .. }));
    }

    #[test]
    fn rejects_wrong_type() {
        let err =
            validate_json(r#"{"schema": "master-task-list/v1", "topics": [], "tasks": "nope"}"#)
                .unwrap_err();
        assert!(matches!(err, ImportError::Malformed { .. }));
    }

    #[test]
    fn rejects_unknown_key() {
        let err = validate_json(
            r#"{"schema": "master-task-list/v1", "topics": [], "tasks": [], "extra": 1}"#,
        )
        .unwrap_err();
        assert!(matches!(err, ImportError::Malformed { .. }));
    }

    #[test]
    fn rejects_empty_text() {
        let json = r#"{"schema":"master-task-list/v1","topics":[],"tasks":[
            {"id":"t-1","text":"   ","completed":false,"bucket":"financial","year":null,"topic":null}
        ]}"#;
        let err = validate_json(json).unwrap_err();
        assert!(matches!(err, ImportError::InvalidField { .. }));
    }

    #[test]
    fn rejects_unknown_bucket() {
        let json = r#"{"schema":"master-task-list/v1","topics":[],"tasks":[
            {"id":"t-1","text":"x","completed":false,"bucket":"nope","year":null,"topic":null}
        ]}"#;
        let err = validate_json(json).unwrap_err();
        assert!(matches!(err, ImportError::InvalidField { .. }));
    }

    #[test]
    fn rejects_bad_year() {
        let json = r#"{"schema":"master-task-list/v1","topics":[],"tasks":[
            {"id":"t-1","text":"x","completed":false,"bucket":"financial","year":"done","topic":null}
        ]}"#;
        let err = validate_json(json).unwrap_err();
        assert!(matches!(err, ImportError::InvalidField { .. }));
    }

    #[test]
    fn rejects_duplicate_topic_name() {
        let json = r#"{"schema":"master-task-list/v1","topics":["Home"," Home "],"tasks":[]}"#;
        let err = validate_json(json).unwrap_err();
        assert!(matches!(err, ImportError::InvalidField { .. }));
    }

    #[test]
    fn rejects_dangling_task_topic() {
        let json = r#"{"schema":"master-task-list/v1","topics":["Home"],"tasks":[
            {"id":"t-1","text":"x","completed":false,"bucket":"financial","year":null,"topic":"Ghost"}
        ]}"#;
        let err = validate_json(json).unwrap_err();
        assert!(matches!(err, ImportError::InvalidField { .. }));
    }

    #[test]
    fn rejects_duplicate_task_id() {
        let json = r#"{"schema":"master-task-list/v1","topics":[],"tasks":[
            {"id":"t-1","text":"a","completed":false,"bucket":"financial","year":null,"topic":null},
            {"id":"t-1","text":"b","completed":false,"bucket":"financial","year":null,"topic":null}
        ]}"#;
        let err = validate_json(json).unwrap_err();
        assert!(matches!(err, ImportError::InvalidField { .. }));
    }

    #[test]
    fn merge_ops_appends_and_collapses_same_name_topic() {
        let current = fixture_state();
        let json = r#"{"schema":"master-task-list/v1","topics":["Finance","Health"],"tasks":[
            {"id":"file-id-ignored","text":"New task","completed":false,"bucket":"active","year":null,"topic":"Health"}
        ]}"#;
        let portfolio = validate_json(json).unwrap();
        let fresh_ids = vec![TaskId::new("fresh-1")];
        let ops = merge_ops(&current, &portfolio, &fresh_ids, Timestamp::from_millis(5));

        // Two SetTopic ops (Finance re-set is a no-op upsert, Health is new), then one InsertTask.
        assert_eq!(ops.len(), 3);
        match &ops[2] {
            Op::InsertTask { at, task } => {
                assert_eq!(*at, current.order.len());
                assert_eq!(task.id, TaskId::new("fresh-1"));
                assert_eq!(task.text.as_str(), "New task");
            }
            other => panic!("expected InsertTask, got {other:?}"),
        }
    }
}
