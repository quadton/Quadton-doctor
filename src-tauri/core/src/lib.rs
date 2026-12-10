//! Pure logic for Quadton Doctor.
//!
//! Nothing in this crate touches Windows, the network or the UI. The tip engine,
//! the temp-file scan and delete rules and the process guards live here so they
//! can be tested on their own.

pub mod clean;
pub mod format;
pub mod model;
pub mod proc;
pub mod temp;
pub mod tips;

pub use model::*;
pub use temp::{path_within, plan_is_safe, TempPlan, TempPlanEntry};
pub use tips::{evaluate, Thresholds};
