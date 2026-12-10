//! Pure logic for Quadton Doctor.
//!
//! Nothing in this crate touches Windows, the network or the UI. The tip engine
//! and the temp-file safety checks live here so they can be tested on their own.

pub mod format;
pub mod model;
pub mod temp;
pub mod tips;

pub use model::*;
pub use temp::{path_within, plan_is_safe, TempPlan, TempPlanEntry};
pub use tips::{evaluate, Thresholds};
