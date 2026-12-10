//! Temporary-file scan and delete.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use quadton_core::{self as core, TempCleanResult, TempFolder, TempPlan, TempPlanEntry, TempScan};

const MAX_ENTRIES: usize = 20_000;
const MAX_DEPTH: usize = 4;
/// A file touched this recently may be in use by a running app.
const MIN_AGE_SECS: u64 = 60;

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
    let roots = roots();
    let mut entries: Vec<TempPlanEntry> = Vec::new();
    let mut folders: Vec<TempFolder> = roots
        .iter()
        .map(|root| TempFolder {
            path: root.display().to_string(),
            files: 0,
            bytes: 0,
        })
        .collect();

    for (index, root) in roots.iter().enumerate() {
        walk(root, root, 0, &mut entries, &mut folders[index]);
    }

    let bytes = entries.iter().map(|entry| entry.size).sum();
    let sample_paths = entries
        .iter()
        .take(15)
        .map(|entry| entry.path.clone())
        .collect();

    let plan = TempPlan {
        roots: roots
            .iter()
            .map(|path| path.display().to_string())
            .collect(),
        entries: entries.clone(),
        created_at: now_epoch(),
    };
    let scan = TempScan {
        folders,
        file_count: entries.len(),
        bytes,
        sample_paths,
    };
    (scan, plan)
}

fn walk(
    root: &Path,
    directory: &Path,
    depth: usize,
    entries: &mut Vec<TempPlanEntry>,
    folder: &mut TempFolder,
) {
    if entries.len() >= MAX_ENTRIES {
        return;
    }
    let Ok(listing) = fs::read_dir(directory) else {
        return;
    };
    for item in listing.flatten() {
        if entries.len() >= MAX_ENTRIES {
            return;
        }
        let path = item.path();
        let Ok(file_type) = item.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if depth < MAX_DEPTH {
                walk(root, &path, depth + 1, entries, folder);
            }
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if !core::path_within(root, &path) {
            continue;
        }
        let Ok(metadata) = item.metadata() else {
            continue;
        };
        if !old_enough(&metadata) {
            continue;
        }
        folder.files += 1;
        folder.bytes += metadata.len();
        entries.push(TempPlanEntry {
            path: path.display().to_string(),
            size: metadata.len(),
        });
    }
}

fn old_enough(metadata: &fs::Metadata) -> bool {
    let Ok(modified) = metadata.modified() else {
        return true;
    };
    let age = SystemTime::now()
        .duration_since(modified)
        .map(|duration| duration.as_secs())
        .unwrap_or(MIN_AGE_SECS);
    age >= MIN_AGE_SECS
}

pub fn delete(plan: &TempPlan, roots: &[PathBuf]) -> Result<TempCleanResult, String> {
    core::plan_is_safe(plan, roots)?;
    let mut result = TempCleanResult::default();
    for entry in &plan.entries {
        let path = Path::new(&entry.path);
        let inside = plan
            .roots
            .iter()
            .any(|root| core::path_within(Path::new(root), path));
        if !inside {
            result.skipped += 1;
            continue;
        }
        match fs::remove_file(path) {
            Ok(()) => {
                result.deleted += 1;
                result.bytes_freed = result.bytes_freed.saturating_add(entry.size);
            }
            Err(_) => result.skipped += 1,
        }
    }
    Ok(result)
}

pub fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}
