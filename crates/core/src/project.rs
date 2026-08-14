//! Pure view projection (contracts/view.md).

use crate::model::{Bucket, Task, TaskId, TaskState, TopicId, Year};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViewParams {
    pub search_text: String,
    pub selected_bucket: Option<Bucket>,
    pub selected_year: Option<Year>,
    /// Focused nav target: bucket key and optional topic id.
    pub nav_bucket: Option<Bucket>,
    pub nav_topic: Option<TopicId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metrics {
    pub total: usize,
    pub done: usize,
    pub outstanding: usize,
    /// Completion percent 0..=100 (rounded).
    pub completion_percent: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewTask {
    pub id: TaskId,
    pub text: String,
    pub completed: bool,
    pub bucket: Bucket,
    pub bucket_label: String,
    pub year: Option<String>,
    pub topic: Option<TopicId>,
    pub topic_label: Option<String>,
    pub meta_label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewTopic {
    pub id: TopicId,
    pub label: String,
    pub tasks: Vec<ViewTask>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewYear {
    pub year: Option<String>,
    pub topics: Vec<ViewTopic>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewSection {
    pub bucket: Bucket,
    pub label: String,
    pub years: Vec<ViewYear>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub metrics: Metrics,
    pub sections: Vec<ViewSection>,
    pub done_tasks: Vec<ViewTask>,
}

pub fn project(state: &TaskState, params: &ViewParams) -> View {
    let metrics = compute_metrics(state);
    let search = params.search_text.trim().to_lowercase();

    let mut sections: Vec<ViewSection> = Bucket::ALL
        .into_iter()
        .map(|bucket| ViewSection {
            bucket,
            label: bucket.label().to_owned(),
            years: Vec::new(),
        })
        .collect();

    let mut done_tasks = Vec::new();

    for id in &state.order {
        let Some(task) = state.tasks.get(id) else {
            continue;
        };
        if !visible(task, params, &search) {
            continue;
        }
        let row = to_view_task(state, task);
        if task.completed {
            done_tasks.push(row);
            continue;
        }
        let section = sections
            .iter_mut()
            .find(|s| s.bucket == task.bucket)
            .expect("closed bucket set");
        insert_into_section(section, state, task, row);
    }

    // Drop empty topics/years for cleaner DOM; keep empty sections for nav anchors.
    for section in &mut sections {
        section.years.retain(|y| !y.topics.is_empty());
        for year in &mut section.years {
            year.topics.retain(|t| !t.tasks.is_empty());
        }
    }

    View {
        metrics,
        sections,
        done_tasks,
    }
}

fn compute_metrics(state: &TaskState) -> Metrics {
    let total = state.tasks.len();
    let done = state.tasks.values().filter(|t| t.completed).count();
    let outstanding = total.saturating_sub(done);
    let completion_percent = if total == 0 {
        0
    } else {
        ((done as f64) * 100.0 / (total as f64)).round() as u32
    };
    Metrics {
        total,
        done,
        outstanding,
        completion_percent,
    }
}

fn visible(task: &Task, params: &ViewParams, search: &str) -> bool {
    if let Some(bucket) = params.selected_bucket {
        if task.completed {
            // Done filter: only when selected_bucket is None we show completed in done list;
            // when filtering a commitment bucket, hide completed.
            return false;
        }
        if task.bucket != bucket {
            return false;
        }
    }
    if let Some(ref year) = params.selected_year {
        match &task.year {
            Some(y) if y == year => {}
            _ => return false,
        }
    }
    if let Some(nav_bucket) = params.nav_bucket {
        if !task.completed && task.bucket != nav_bucket {
            return false;
        }
        if task.completed {
            // Nav focus on a commitment bucket hides Done rows.
            return false;
        }
    }
    if let Some(ref nav_topic) = params.nav_topic {
        match &task.topic {
            Some(t) if t == nav_topic => {}
            _ => return false,
        }
    }
    if !search.is_empty() {
        let hay = format!(
            "{} {} {}",
            task.text.as_str(),
            task.topic.as_ref().map(|t| t.as_str()).unwrap_or(""),
            task.year.as_ref().map(|y| y.as_str()).unwrap_or("")
        )
        .to_lowercase();
        if !hay.contains(search) {
            return false;
        }
    }
    true
}

fn to_view_task(state: &TaskState, task: &Task) -> ViewTask {
    let topic_label = task.topic.as_ref().and_then(|id| {
        state
            .topics
            .get(id)
            .map(|n| n.as_str().to_owned())
            .or_else(|| Some(id.as_str().to_owned()))
    });
    let meta_label = task
        .metadata
        .entries()
        .get("meta")
        .cloned()
        .or_else(|| task.year.as_ref().map(|y| y.as_str().to_owned()));
    ViewTask {
        id: task.id.clone(),
        text: task.text.as_str().to_owned(),
        completed: task.completed,
        bucket: task.bucket,
        bucket_label: task.bucket.short_label().to_owned(),
        year: task.year.as_ref().map(|y| y.as_str().to_owned()),
        topic: task.topic.clone(),
        topic_label,
        meta_label,
    }
}

fn insert_into_section(section: &mut ViewSection, state: &TaskState, task: &Task, row: ViewTask) {
    let year_key = task.year.as_ref().map(|y| y.as_str().to_owned());
    let year = if let Some(existing) = section
        .years
        .iter_mut()
        .find(|y| y.year == year_key)
    {
        existing
    } else {
        section.years.push(ViewYear {
            year: year_key,
            topics: Vec::new(),
        });
        section.years.last_mut().unwrap()
    };

    let topic_id = task
        .topic
        .clone()
        .unwrap_or_else(|| TopicId::new("_untopic"));
    let label = task
        .topic
        .as_ref()
        .and_then(|id| state.topics.get(id).map(|n| n.as_str().to_owned()))
        .unwrap_or_else(|| {
            if task.topic.is_none() {
                "General".to_owned()
            } else {
                topic_id.as_str().to_owned()
            }
        });

    let topic = if let Some(existing) = year.topics.iter_mut().find(|t| t.id == topic_id) {
        existing
    } else {
        year.topics.push(ViewTopic {
            id: topic_id,
            label,
            tasks: Vec::new(),
        });
        year.topics.last_mut().unwrap()
    };
    topic.tasks.push(row);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Metadata, TaskText, Timestamp, TopicName};

    fn state_two() -> TaskState {
        let mut state = TaskState::empty();
        let topic = TopicId::new("Taxes");
        state
            .topics
            .insert(topic.clone(), TopicName::new("Taxes"));
        for (i, (id, completed, bucket)) in [
            ("a", false, Bucket::ImmediateFinancial),
            ("b", true, Bucket::ImmediateFinancial),
            ("c", false, Bucket::ActiveProjects),
        ]
        .into_iter()
        .enumerate()
        {
            let tid = TaskId::new(id);
            state.order.push(tid.clone());
            state.tasks.insert(
                tid.clone(),
                Task {
                    id: tid,
                    text: TaskText::try_new(format!("task {id}")).unwrap(),
                    completed,
                    bucket,
                    year: Some(Year::try_new("2026").unwrap()),
                    topic: Some(topic.clone()),
                    created_at: Timestamp::from_millis(i as u64),
                    updated_at: Timestamp::from_millis(i as u64),
                    metadata: Metadata::new(),
                },
            );
        }
        state
    }

    #[test]
    fn metrics_and_order() {
        let state = state_two();
        let view = project(&state, &ViewParams::default());
        assert_eq!(view.metrics.total, 3);
        assert_eq!(view.metrics.done, 1);
        assert_eq!(view.metrics.outstanding, 2);
        assert_eq!(view.metrics.completion_percent, 33);
        assert_eq!(view.done_tasks.len(), 1);
        assert_eq!(view.done_tasks[0].id.as_str(), "b");
        let financial = view
            .sections
            .iter()
            .find(|s| s.bucket == Bucket::ImmediateFinancial)
            .unwrap();
        assert_eq!(financial.years[0].topics[0].tasks[0].id.as_str(), "a");
    }
}
