//! Commands, Ops, and Rejected (contracts/commands.md).

use crate::model::{Bucket, Metadata, Task, TaskId, TaskText, Timestamp, TopicId, TopicName, Year};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    AddTask {
        text: TaskText,
        bucket: Bucket,
        year: Option<Year>,
        topic: Option<TopicId>,
    },
    EditText {
        id: TaskId,
        text: TaskText,
    },
    SetCompleted {
        id: TaskId,
        completed: bool,
    },
    MoveTask {
        id: TaskId,
        to_index: usize,
    },
    Reclassify {
        id: TaskId,
        bucket: Bucket,
        year: Option<Year>,
        topic: Option<TopicId>,
    },
    CreateTopic {
        id: TopicId,
        name: TopicName,
    },
    RenameTopic {
        id: TopicId,
        name: TopicName,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Field {
    Text,
    Completed,
    Bucket,
    Year,
    Topic,
    UpdatedAt,
    Metadata,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(TaskText),
    Bool(bool),
    Bucket(Bucket),
    Year(Option<Year>),
    Topic(Option<TopicId>),
    Timestamp(Timestamp),
    Metadata(Metadata),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    InsertTask { at: usize, task: Task },
    SetField { id: TaskId, field: Field, value: Value },
    Move { id: TaskId, to_index: usize },
    SetTopic { id: TopicId, name: TopicName },
    RemoveTopic { id: TopicId },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejected {
    UnknownTaskId(TaskId),
    IndexOutOfRange { to_index: usize, len: usize },
    UnknownTopic(TopicId),
    EmptyTopicName,
    DuplicateTopicName,
    TopicIdNameMismatch,
}

impl std::fmt::Display for Rejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Rejected::UnknownTaskId(id) => write!(f, "unknown task id: {id}"),
            Rejected::IndexOutOfRange { to_index, len } => {
                write!(f, "move index {to_index} out of range for len {len}")
            }
            Rejected::UnknownTopic(topic) => write!(f, "unknown topic: {}", topic.as_str()),
            Rejected::EmptyTopicName => f.write_str("topic name must be non-empty after trim"),
            Rejected::DuplicateTopicName => f.write_str("topic name already exists"),
            Rejected::TopicIdNameMismatch => {
                f.write_str("create topic id must equal the trimmed name")
            }
        }
    }
}
