//! Temporary-file scan and delete.
//!
//! The filesystem rules live in `quadton_core::clean` so they can be tested with
//! real folders. This module only picks the folders Windows uses.

use std::path::PathBuf;

use quadton_core::clean::{self as cleaner, ScanLimits};
use quadton_core::{TempCleanResult, TempPlan, TempScan};

/// The only folders this app will ever delete from.
pub fn roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for variable in ["TEMP", "TMP"] {
        if let Some(value) = std::env::var_os(variable) {
            push_unique(&mut roots, PathBuf::from(value));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        push_unique(&mut roots, PathBuf::from(local).join("Temp"));
    }
    roots.into_iter().filter(|path| path.is_dir()).collect()
}

fn push_unique(roots: &mut Vec<PathBuf>, candidate: PathBuf) {
    let normalized = candidate.to_string_lossy().to_lowercase();
    if !roots
        .iter()
        .any(|root| root.to_string_lossy().to_lowercase() == normalized)
    {
        roots.push(candidate);
    }
}

/// Returns what to show the user, plus the exact plan that cleaning will use.
pub fn scan() -> (TempScan, TempPlan) {
    cleaner::scan(&roots(), &ScanLimits::default())
}

pub fn delete(plan: &TempPlan, roots: &[PathBuf]) -> Result<TempCleanResult, String> {
    cleaner::delete(plan, roots, cleaner::now_epoch())
}
