//! LoroDoc façade: apply Ops, read TaskState, export/import with Origin.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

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

type LocalUpdateSink = Arc<Mutex<Option<Box<dyn FnMut(Vec<u8>) + Send>>>>;

/// Owns the only `LoroDoc` in the process.
pub struct CrdtDoc {
    doc: LoroDoc,
    /// When true, local-update subscription delivers bytes to the sink.
    suppress_local_broadcast: Arc<Mutex<bool>>,
    local_sink: LocalUpdateSink,
    _subscription: Option<loro::Subscription>,
}

impl CrdtDoc {
    pub fn from_embedded_snapshot(bytes: &[u8]) -> Result<Self, ImportError> {
        let doc = LoroDoc::new();
        doc.import(bytes)
            .map_err(|e| ImportError::Decode(e.to_string()))?;
        Ok(Self::wrap(doc))
    }

    pub fn new_empty() -> Self {
        let doc = LoroDoc::new();
        ensure_roots(&doc);
        doc.commit();
        Self::wrap(doc)
    }

    fn wrap(doc: LoroDoc) -> Self {
        let suppress_local_broadcast = Arc::new(Mutex::new(false));
        let local_sink: LocalUpdateSink = Arc::new(Mutex::new(None));
        let suppress = suppress_local_broadcast.clone();
        let sink = local_sink.clone();
        let subscription = doc.subscribe_local_update(Box::new(move |bytes: &Vec<u8>| {
            if *suppress.lock().unwrap_or_else(|e| e.into_inner()) {
                return true;
            }
            if let Some(cb) = sink.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                cb(bytes.clone());
            }
            true
        }));
        Self {
            doc,
            suppress_local_broadcast,
            local_sink,
            _subscription: Some(subscription),
        }
    }

    pub fn apply(&self, ops: &[Op]) -> Vec<u8> {
        ensure_roots(&self.doc);
        let from_vv = self.doc.oplog_vv();
        let list = self.doc.get_movable_list("tasks");
        for op in ops {
            match op {
                Op::InsertTask { at, task } => {
                    let map = list
                        .insert_container(*at, LoroMap::new())
                        .expect("insert task map");
                    write_task_map(&map, task);
                }
                Op::SetField { id, field, value } => {
                    if let Some(map) = find_task_map(&list, id) {
                        apply_field(&map, field, value);
                    }
                }
                Op::Move { id, to_index } => {
                    if let Some(from) = find_task_index(&list, id) {
                        if from != *to_index {
                            list.mov(from, *to_index).expect("movable list move");
                        }
                    }
                }
            }
        }
        self.doc.commit();
        self.doc
            .export(ExportMode::updates(&from_vv))
            .unwrap_or_default()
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
                    let id = TopicId::new(key_str);
                    topics.insert(id, TopicName::new(name));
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

    pub fn import(&self, bytes: &[u8], origin: Origin) -> Result<(), ImportError> {
        let _guard = BroadcastGuard::new(&self.suppress_local_broadcast, origin == Origin::Remote);
        // Remote imports must not fire local-update subscription for peer rebroadcast.
        // Loro's subscribe_local_update only fires for local commits; import is not local.
        // Guard still suppresses any accidental local commits during import handling.
        self.doc
            .import(bytes)
            .map_err(|e| ImportError::Decode(e.to_string()))?;
        Ok(())
    }

    pub fn subscribe_local_updates<F>(&self, sink: F)
    where
        F: FnMut(Vec<u8>) + Send + 'static,
    {
        *self.local_sink.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(sink));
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
            write_task_map(&map, task);
        }
        doc.doc.commit();
        doc
    }
}

struct BroadcastGuard {
    flag: Arc<Mutex<bool>>,
    previous: bool,
}

impl BroadcastGuard {
    fn new(flag: &Arc<Mutex<bool>>, suppress: bool) -> Self {
        let mut g = flag.lock().unwrap_or_else(|e| e.into_inner());
        let previous = *g;
        *g = suppress;
        Self {
            flag: flag.clone(),
            previous,
        }
    }
}

impl Drop for BroadcastGuard {
    fn drop(&mut self) {
        *self.flag.lock().unwrap_or_else(|e| e.into_inner()) = self.previous;
    }
}

fn ensure_roots(doc: &LoroDoc) {
    let _meta = doc.get_map("meta");
    let _tasks = doc.get_movable_list("tasks");
}

fn write_task_map(map: &LoroMap, task: &Task) {
    map.insert("id", task.id.as_str().to_owned()).ok();
    map.insert("text", task.text.as_str().to_owned()).ok();
    map.insert("completed", task.completed).ok();
    map.insert("bucket", task.bucket.as_key().to_owned()).ok();
    match &task.year {
        Some(y) => {
            map.insert("year", y.as_str().to_owned()).ok();
        }
        None => {
            map.insert("year", LoroValue::Null).ok();
        }
    }
    match &task.topic {
        Some(t) => {
            map.insert("topic", t.as_str().to_owned()).ok();
        }
        None => {
            map.insert("topic", LoroValue::Null).ok();
        }
    }
    map.insert("created_at", task.created_at.as_millis() as i64)
        .ok();
    map.insert("updated_at", task.updated_at.as_millis() as i64)
        .ok();
    let meta = map
        .insert_container("metadata", LoroMap::new())
        .expect("metadata");
    for (k, v) in task.metadata.entries() {
        meta.insert(k.as_str(), v.clone()).ok();
    }
}

fn apply_field(map: &LoroMap, field: &Field, value: &Value) {
    match (field, value) {
        (Field::Text, Value::Text(t)) => {
            map.insert("text", t.as_str().to_owned()).ok();
        }
        (Field::Completed, Value::Bool(b)) => {
            map.insert("completed", *b).ok();
        }
        (Field::Bucket, Value::Bucket(b)) => {
            map.insert("bucket", b.as_key().to_owned()).ok();
        }
        (Field::Year, Value::Year(y)) => match y {
            Some(y) => {
                map.insert("year", y.as_str().to_owned()).ok();
            }
            None => {
                map.insert("year", LoroValue::Null).ok();
            }
        },
        (Field::Topic, Value::Topic(t)) => match t {
            Some(t) => {
                map.insert("topic", t.as_str().to_owned()).ok();
            }
            None => {
                map.insert("topic", LoroValue::Null).ok();
            }
        },
        (Field::UpdatedAt, Value::Timestamp(ts)) => {
            map.insert("updated_at", ts.as_millis() as i64).ok();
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
                        .expect("metadata")
                });
            for (k, v) in m.entries() {
                meta.insert(k.as_str(), v.clone()).ok();
            }
        }
        _ => {}
    }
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
