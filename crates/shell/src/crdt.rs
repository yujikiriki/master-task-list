//! LoroDoc façade: apply Ops, read TaskState, export/import with Origin.

use std::collections::BTreeMap;

use core::{
    Bucket, Field, Metadata, Op, Task, TaskId, TaskState, TaskText, Timestamp, TopicId, TopicName,
    Value, Year,
};
use loro::{ExportMode, LoroDoc, LoroMap, LoroMovableList, LoroValue, ToJson};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Local,
    Remote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    Decode(String),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Decode(msg) => write!(f, "import failed: {msg}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApplyError {
    InsertFailed(String),
    MoveFailed(String),
    FieldWriteFailed(String),
    MetadataFailed(String),
    MismatchedFieldValue(String),
}

impl std::fmt::Display for ApplyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApplyError::InsertFailed(msg) => write!(f, "insert task failed: {msg}"),
            ApplyError::MoveFailed(msg) => write!(f, "move task failed: {msg}"),
            ApplyError::FieldWriteFailed(msg) => write!(f, "field write failed: {msg}"),
            ApplyError::MetadataFailed(msg) => write!(f, "metadata write failed: {msg}"),
            ApplyError::MismatchedFieldValue(msg) => write!(f, "invalid field/value pair: {msg}"),
        }
    }
}

/// Owns the only `LoroDoc` in the process.
pub struct CrdtDoc {
    doc: LoroDoc,
}

impl CrdtDoc {
    /// Import snapshot bytes into a freshly constructed `LoroDoc` (Loro assigns
    /// a new random PeerID). Shared by the embedded-seed path and LocalStore
    /// recovery. Never calls `set_peer_id`.
    pub fn from_snapshot(bytes: &[u8]) -> Result<Self, ImportError> {
        let doc = LoroDoc::new();
        doc.import(bytes)
            .map_err(|e| ImportError::Decode(e.to_string()))?;
        Ok(Self::wrap(doc))
    }

    pub fn from_embedded_snapshot(bytes: &[u8]) -> Result<Self, ImportError> {
        Self::from_snapshot(bytes)
    }

    pub fn new_empty() -> Self {
        let doc = LoroDoc::new();
        ensure_roots(&doc);
        doc.commit();
        Self::wrap(doc)
    }

    fn wrap(doc: LoroDoc) -> Self {
        Self { doc }
    }

    pub fn apply(&self, ops: &[Op]) -> Result<Vec<u8>, ApplyError> {
        ensure_roots(&self.doc);
        let from_vv = self.doc.oplog_vv();
        let list = self.doc.get_movable_list("tasks");
        for op in ops {
            match op {
                Op::InsertTask { at, task } => {
                    let map = list
                        .insert_container(*at, LoroMap::new())
                        .map_err(|e| ApplyError::InsertFailed(e.to_string()))?;
                    write_task_map(&map, task)?;
                }
                Op::SetField { id, field, value } => {
                    if let Some(map) = find_task_map(&list, id) {
                        apply_field(&map, field, value)?;
                    }
                }
                Op::Move { id, to_index } => {
                    if let Some(from) = find_task_index(&list, id) {
                        if from != *to_index {
                            list.mov(from, *to_index)
                                .map_err(|e| ApplyError::MoveFailed(e.to_string()))?;
                        }
                    }
                }
                Op::SetTopic { id, name } => {
                    let meta = self.doc.get_map("meta");
                    let topics = meta
                        .get("topics")
                        .and_then(|v| match v {
                            loro::ValueOrContainer::Container(c) => c.into_map().ok(),
                            _ => None,
                        })
                        .unwrap_or_else(|| {
                            meta.insert_container("topics", LoroMap::new())
                                .expect("topics map")
                        });
                    topics
                        .insert(id.as_str(), name.as_str().to_owned())
                        .map_err(|e| ApplyError::FieldWriteFailed(format!("topic: {e}")))?;
                }
                Op::RemoveTopic { id } => {
                    let meta = self.doc.get_map("meta");
                    if let Some(loro::ValueOrContainer::Container(c)) = meta.get("topics") {
                        if let Ok(topics) = c.into_map() {
                            topics
                                .delete(id.as_str())
                                .map_err(|e| ApplyError::FieldWriteFailed(format!("topic: {e}")))?;
                        }
                    }
                }
            }
        }
        self.doc.commit();
        Ok(self
            .doc
            .export(ExportMode::updates(&from_vv))
            .unwrap_or_default())
    }

    pub fn read_state(&self) -> TaskState {
        let meta = self.doc.get_map("meta");
        let schema_version = meta
            .get("schema_version")
            .and_then(|v| match v {
                loro::ValueOrContainer::Value(LoroValue::I64(n)) => Some(n as u32),
                loro::ValueOrContainer::Value(LoroValue::Double(n)) => Some(n as u32),
                _ => None,
            })
            .unwrap_or(1);

        let mut topics = BTreeMap::new();
        if let Some(loro::ValueOrContainer::Container(container)) = meta.get("topics") {
            if let Ok(topics_map) = container.into_map() {
                for key in topics_map.keys() {
                    let key_str = key.to_string();
                    let name = match topics_map.get(&key_str) {
                        Some(loro::ValueOrContainer::Value(LoroValue::String(s))) => s.to_string(),
                        Some(loro::ValueOrContainer::Value(other)) => {
                            other.to_json_value().to_string()
                        }
                        _ => key_str.clone(),
                    };
                    let Ok(name) = TopicName::try_new(&name) else {
                        continue;
                    };
                    let id = TopicId::from_name(&name);
                    topics.insert(id, name);
                }
            }
        }

        let list = self.doc.get_movable_list("tasks");
        let mut order = Vec::new();
        let mut tasks = BTreeMap::new();
        for i in 0..list.len() {
            let Some(loro::ValueOrContainer::Container(c)) = list.get(i) else {
                continue;
            };
            let Ok(map) = c.into_map() else {
                continue;
            };
            if let Some(task) = read_task_map(&map) {
                order.push(task.id.clone());
                tasks.insert(task.id.clone(), task);
            }
        }

        TaskState {
            order,
            tasks,
            topics,
            schema_version,
        }
    }

    pub fn export_snapshot(&self) -> Vec<u8> {
        self.doc
            .export(ExportMode::snapshot())
            .expect("snapshot export")
    }

    pub fn export_updates(&self) -> Vec<u8> {
        self.doc
            .export(ExportMode::all_updates())
            .expect("updates export")
    }

    pub fn import(&self, bytes: &[u8], _origin: Origin) -> Result<(), ImportError> {
        self.doc
            .import(bytes)
            .map_err(|e| ImportError::Decode(e.to_string()))?;
        Ok(())
    }

    /// Seed helper used by xtask: write full TaskState into a fresh doc and export snapshot.
    pub fn from_task_state(state: &TaskState) -> Self {
        let doc = Self::new_empty();
        let meta = doc.doc.get_map("meta");
        meta.insert("schema_version", state.schema_version as i64)
            .expect("schema_version");
        let topics = meta
            .insert_container("topics", LoroMap::new())
            .expect("topics map");
        for (id, name) in &state.topics {
            topics
                .insert(id.as_str(), name.as_str().to_owned())
                .expect("topic entry");
        }
        let list = doc.doc.get_movable_list("tasks");
        for (idx, id) in state.order.iter().enumerate() {
            let Some(task) = state.tasks.get(id) else {
                continue;
            };
            let map = list
                .insert_container(idx, LoroMap::new())
                .expect("seed insert");
            write_task_map(&map, task).expect("seed write");
        }
        doc.doc.commit();
        doc
    }
}

fn ensure_roots(doc: &LoroDoc) {
    let _meta = doc.get_map("meta");
    let _tasks = doc.get_movable_list("tasks");
}

fn write_task_map(map: &LoroMap, task: &Task) -> Result<(), ApplyError> {
    map.insert("id", task.id.as_str().to_owned())
        .map_err(|e| ApplyError::FieldWriteFailed(format!("id: {e}")))?;
    map.insert("text", task.text.as_str().to_owned())
        .map_err(|e| ApplyError::FieldWriteFailed(format!("text: {e}")))?;
    map.insert("completed", task.completed)
        .map_err(|e| ApplyError::FieldWriteFailed(format!("completed: {e}")))?;
    map.insert("bucket", task.bucket.as_key().to_owned())
        .map_err(|e| ApplyError::FieldWriteFailed(format!("bucket: {e}")))?;
    match &task.year {
        Some(y) => {
            map.insert("year", y.as_str().to_owned())
                .map_err(|e| ApplyError::FieldWriteFailed(format!("year: {e}")))?;
        }
        None => {
            map.insert("year", LoroValue::Null)
                .map_err(|e| ApplyError::FieldWriteFailed(format!("year: {e}")))?;
        }
    }
    match &task.topic {
        Some(t) => {
            map.insert("topic", t.as_str().to_owned())
                .map_err(|e| ApplyError::FieldWriteFailed(format!("topic: {e}")))?;
        }
        None => {
            map.insert("topic", LoroValue::Null)
                .map_err(|e| ApplyError::FieldWriteFailed(format!("topic: {e}")))?;
        }
    }
    map.insert("created_at", task.created_at.as_millis() as i64)
        .map_err(|e| ApplyError::FieldWriteFailed(format!("created_at: {e}")))?;
    map.insert("updated_at", task.updated_at.as_millis() as i64)
        .map_err(|e| ApplyError::FieldWriteFailed(format!("updated_at: {e}")))?;
    let meta = map
        .insert_container("metadata", LoroMap::new())
        .map_err(|e| ApplyError::MetadataFailed(e.to_string()))?;
    for (k, v) in task.metadata.entries() {
        meta.insert(k.as_str(), v.clone())
            .map_err(|e| ApplyError::MetadataFailed(format!("{k}: {e}")))?;
    }
    Ok(())
}

fn apply_field(map: &LoroMap, field: &Field, value: &Value) -> Result<(), ApplyError> {
    match (field, value) {
        (Field::Text, Value::Text(t)) => {
            map.insert("text", t.as_str().to_owned())
                .map_err(|e| ApplyError::FieldWriteFailed(format!("text: {e}")))?;
        }
        (Field::Completed, Value::Bool(b)) => {
            map.insert("completed", *b)
                .map_err(|e| ApplyError::FieldWriteFailed(format!("completed: {e}")))?;
        }
        (Field::Bucket, Value::Bucket(b)) => {
            map.insert("bucket", b.as_key().to_owned())
                .map_err(|e| ApplyError::FieldWriteFailed(format!("bucket: {e}")))?;
        }
        (Field::Year, Value::Year(y)) => match y {
            Some(y) => {
                map.insert("year", y.as_str().to_owned())
                    .map_err(|e| ApplyError::FieldWriteFailed(format!("year: {e}")))?;
            }
            None => {
                map.insert("year", LoroValue::Null)
                    .map_err(|e| ApplyError::FieldWriteFailed(format!("year: {e}")))?;
            }
        },
        (Field::Topic, Value::Topic(t)) => match t {
            Some(t) => {
                map.insert("topic", t.as_str().to_owned())
                    .map_err(|e| ApplyError::FieldWriteFailed(format!("topic: {e}")))?;
            }
            None => {
                map.insert("topic", LoroValue::Null)
                    .map_err(|e| ApplyError::FieldWriteFailed(format!("topic: {e}")))?;
            }
        },
        (Field::UpdatedAt, Value::Timestamp(ts)) => {
            map.insert("updated_at", ts.as_millis() as i64)
                .map_err(|e| ApplyError::FieldWriteFailed(format!("updated_at: {e}")))?;
        }
        (Field::Metadata, Value::Metadata(m)) => {
            let meta = map
                .get("metadata")
                .and_then(|v| match v {
                    loro::ValueOrContainer::Container(c) => c.into_map().ok(),
                    _ => None,
                })
                .unwrap_or_else(|| {
                    map.insert_container("metadata", LoroMap::new())
                        .expect("metadata container")
                });
            for (k, v) in m.entries() {
                meta.insert(k.as_str(), v.clone())
                    .map_err(|e| ApplyError::MetadataFailed(format!("{k}: {e}")))?;
            }
        }
        (field, value) => {
            return Err(ApplyError::MismatchedFieldValue(format!(
                "{field:?} with {value:?}"
            )));
        }
    }
    Ok(())
}

fn find_task_index(list: &LoroMovableList, id: &TaskId) -> Option<usize> {
    for i in 0..list.len() {
        let Some(loro::ValueOrContainer::Container(c)) = list.get(i) else {
            continue;
        };
        let Ok(map) = c.into_map() else {
            continue;
        };
        if map_string(&map, "id").as_deref() == Some(id.as_str()) {
            return Some(i);
        }
    }
    None
}

fn find_task_map(list: &LoroMovableList, id: &TaskId) -> Option<LoroMap> {
    let idx = find_task_index(list, id)?;
    match list.get(idx) {
        Some(loro::ValueOrContainer::Container(c)) => c.into_map().ok(),
        _ => None,
    }
}

fn read_task_map(map: &LoroMap) -> Option<Task> {
    let id = TaskId::new(map_string(map, "id")?);
    let text = TaskText::try_new(map_string(map, "text")?).ok()?;
    let completed = map_bool(map, "completed").unwrap_or(false);
    let bucket = Bucket::parse(&map_string(map, "bucket")?)?;
    let year = map_string(map, "year").and_then(|y| Year::try_new(y).ok());
    let topic = map_string(map, "topic").map(TopicId::new);
    let created_at = Timestamp::from_millis(map_u64(map, "created_at").unwrap_or(0));
    let updated_at = Timestamp::from_millis(map_u64(map, "updated_at").unwrap_or(0));
    let mut metadata = Metadata::new();
    if let Some(loro::ValueOrContainer::Container(c)) = map.get("metadata") {
        if let Ok(meta) = c.into_map() {
            if let LoroValue::Map(entries) = meta.get_value() {
                for (k, v) in entries.iter() {
                    let s = match v {
                        LoroValue::String(s) => s.to_string(),
                        other => other.to_json_value().to_string(),
                    };
                    metadata.insert(k.to_string(), s);
                }
            }
        }
    }
    Some(Task {
        id,
        text,
        completed,
        bucket,
        year,
        topic,
        created_at,
        updated_at,
        metadata,
    })
}

fn map_string(map: &LoroMap, key: &str) -> Option<String> {
    match map.get(key)? {
        loro::ValueOrContainer::Value(LoroValue::String(s)) => Some(s.to_string()),
        loro::ValueOrContainer::Value(LoroValue::Null) => None,
        _ => None,
    }
}

fn map_bool(map: &LoroMap, key: &str) -> Option<bool> {
    match map.get(key)? {
        loro::ValueOrContainer::Value(LoroValue::Bool(b)) => Some(b),
        _ => None,
    }
}

fn map_u64(map: &LoroMap, key: &str) -> Option<u64> {
    match map.get(key)? {
        loro::ValueOrContainer::Value(LoroValue::I64(n)) => Some(n as u64),
        loro::ValueOrContainer::Value(LoroValue::Double(n)) => Some(n as u64),
        _ => None,
    }
}
