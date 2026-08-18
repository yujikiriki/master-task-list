//! Pure functional core for Master Task List.
#![deny(unsafe_code)]

pub mod command;
pub mod decide;
pub mod interchange;
pub mod model;
pub mod project;

pub use command::{Command, Field, Op, Rejected, Value};
pub use decide::decide;
pub use model::*;
pub use project::{
    project, Metrics, View, ViewParams, ViewSection, ViewTask, ViewTopic, ViewYear,
};
