//! Domain model: illegal states unrepresentable after boundary parse (FA-11).

use std::collections::BTreeMap;
use std::fmt;

/// Stable task identity (UUID string minted in the shell).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct TaskId(String);

impl TaskId {
    pub fn new(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TaskId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Non-empty trimmed task text.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TaskText(String);

impl TaskText {
    pub fn try_new(raw: impl AsRef<str>) -> Result<Self, EmptyText> {
        let trimmed = raw.as_ref().trim();
        if trimmed.is_empty() {
            Err(EmptyText)
        } else {
            Ok(Self(trimmed.to_owned()))
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmptyText;

impl fmt::Display for EmptyText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("task text must be non-empty after trim")
    }
}

/// Closed commitment set. Done is not a bucket.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub enum Bucket {
    ImmediateFinancial,
    ActiveProjects,
    CommittedNext,
    Experiments,
    SomedayMaybe,
}

impl Bucket {
    pub const ALL: [Bucket; 5] = [
        Bucket::ImmediateFinancial,
        Bucket::ActiveProjects,
        Bucket::CommittedNext,
        Bucket::Experiments,
        Bucket::SomedayMaybe,
    ];

    pub fn as_key(self) -> &'static str {
        match self {
            Bucket::ImmediateFinancial => "financial",
            Bucket::ActiveProjects => "active",
            Bucket::CommittedNext => "next",
            Bucket::Experiments => "experiment",
            Bucket::SomedayMaybe => "someday",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Bucket::ImmediateFinancial => "Immediate Financial Movements & Decisions",
            Bucket::ActiveProjects => "Active Projects",
            Bucket::CommittedNext => "Committed Next Projects",
            Bucket::Experiments => "Experiments",
            Bucket::SomedayMaybe => "Someday / Maybe",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Bucket::ImmediateFinancial => "Immediate Financial",
            Bucket::ActiveProjects => "Active Projects",
            Bucket::CommittedNext => "Committed Next",
            Bucket::Experiments => "Experiments",
            Bucket::SomedayMaybe => "Someday / Maybe",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim() {
            "financial" | "Immediate Financial" | "Immediate Financial Movements & Decisions" => {
                Some(Bucket::ImmediateFinancial)
            }
            "active" | "Active Projects" => Some(Bucket::ActiveProjects),
            "next" | "Committed Next" | "Committed Next Projects" => Some(Bucket::CommittedNext),
            "experiment" | "Experiments" => Some(Bucket::Experiments),
            "someday" | "Someday / Maybe" => Some(Bucket::SomedayMaybe),
            _ => None,
        }
    }
}

/// Optional year label (e.g. "2026", "2028+").
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct Year(String);

impl Year {
    pub fn try_new(raw: impl AsRef<str>) -> Result<Self, InvalidYear> {
        let trimmed = raw.as_ref().trim();
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("done") {
            return Err(InvalidYear);
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidYear;

impl fmt::Display for InvalidYear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("year must be a non-empty non-done label")
    }
}

/// Topic identity (M1: seed topic name / id string; M3: id is the trimmed name).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct TopicId(String);

impl TopicId {
    pub fn new(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    /// Topic id is the trimmed display name (not a UUID).
    pub fn from_name(name: &TopicName) -> Self {
        Self(name.as_str().to_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TopicName(String);

impl TopicName {
    pub fn try_new(raw: impl AsRef<str>) -> Result<Self, EmptyTopicName> {
        let trimmed = raw.as_ref().trim();
        if trimmed.is_empty() {
            Err(EmptyTopicName)
        } else {
            Ok(Self(trimmed.to_owned()))
        }
    }

    /// Used when reading trusted seed/catalog strings that are already validated.
    pub fn new(raw: impl Into<String>) -> Self {
        Self(raw.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmptyTopicName;

impl fmt::Display for EmptyTopicName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("topic name must be non-empty after trim")
    }
}

/// Milliseconds since Unix epoch (supplied by shell).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub struct Timestamp(u64);

impl Timestamp {
    pub fn from_millis(ms: u64) -> Self {
        Self(ms)
    }

    pub fn as_millis(self) -> u64 {
        self.0
    }
}

/// Opaque per-task bag; round-tripped by shell, not freely edited in M1 UI.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Metadata {
    entries: BTreeMap<String, String>,
}

impl Metadata {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_entries(entries: BTreeMap<String, String>) -> Self {
        Self { entries }
    }

    pub fn entries(&self) -> &BTreeMap<String, String> {
        &self.entries
    }

    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries.insert(key.into(), value.into());
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub text: TaskText,
    pub completed: bool,
    pub bucket: Bucket,
    pub year: Option<Year>,
    pub topic: Option<TopicId>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    pub metadata: Metadata,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TaskState {
    pub order: Vec<TaskId>,
    pub tasks: BTreeMap<TaskId, Task>,
    pub topics: BTreeMap<TopicId, TopicName>,
    pub schema_version: u32,
}

impl TaskState {
    pub fn empty() -> Self {
        Self {
            order: Vec::new(),
            tasks: BTreeMap::new(),
            topics: BTreeMap::new(),
            schema_version: 1,
        }
    }

    pub fn get(&self, id: &TaskId) -> Option<&Task> {
        self.tasks.get(id)
    }
}
