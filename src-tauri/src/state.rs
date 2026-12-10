use std::sync::Mutex;

use quadton_core::TempPlan;

use crate::monitoring::collector::Collector;

pub struct AppState {
    pub collector: Mutex<Collector>,
    /// The exact list of files the user was shown. Cleaning uses only this.
    pub temp_plan: Mutex<Option<TempPlan>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            collector: Mutex::new(Collector::new()),
            temp_plan: Mutex::new(None),
        }
    }
}
