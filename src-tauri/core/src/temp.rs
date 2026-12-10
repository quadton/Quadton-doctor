//! Safety rules for the temporary-file cleaner.
//!
//! A plan is built once by scanning, shown to the user, then deleted exactly as
//! shown. Every deletion is checked against the plan's roots again, so a bug or
//! a tampered message can never delete a file outside those folders.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TempPlanEntry {
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TempPlan {
    pub roots: Vec<String>,
    pub entries: Vec<TempPlanEntry>,
    pub created_at: u64,
}

impl TempPlan {
    pub fn total_bytes(&self) -> u64 {
        self.entries.iter().map(|entry| entry.size).sum()
    }
}

fn normalize(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

/// True when `candidate` is a path strictly inside `root`.
pub fn path_within(root: &Path, candidate: &Path) -> bool {
    let raw = candidate.to_string_lossy().replace('/', "\\");
    if raw
        .split('\\')
        .any(|segment| segment == ".." || segment == ".")
    {
        return false;
    }
    let root = normalize(root);
    let candidate = normalize(candidate);
    candidate.len() > root.len()
        && candidate.starts_with(&root)
        && candidate.as_bytes().get(root.len()) == Some(&b'\\')
}

/// Validate a plan before it is used for deletion.
pub fn plan_is_safe(plan: &TempPlan, allowed_roots: &[PathBuf]) -> Result<(), String> {
    if plan.entries.is_empty() {
        return Err("There is nothing to delete. Scan again.".to_string());
    }
    if plan.roots.is_empty() {
        return Err("This plan has no folders to delete from.".to_string());
    }
    if plan.roots.len() != allowed_roots.len() {
        return Err("The folders in this plan changed. Scan again.".to_string());
    }
    for root in &plan.roots {
        let root_path = PathBuf::from(root);
        if !allowed_roots
            .iter()
            .any(|allowed| normalize(allowed) == normalize(&root_path))
        {
            return Err("The folders in this plan are not allowed. Scan again.".to_string());
        }
    }
    for entry in &plan.entries {
        let entry_path = PathBuf::from(&entry.path);
        let inside = plan
            .roots
            .iter()
            .any(|root| path_within(Path::new(root), &entry_path));
        if !inside {
            return Err(format!(
                "The plan contains a file outside the allowed folders: {}",
                entry.path
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_children() {
        assert!(path_within(
            Path::new(r"C:\Users\Ann\AppData\Local\Temp"),
            Path::new(r"C:\Users\Ann\AppData\Local\Temp\a\b.tmp")
        ));
    }

    #[test]
    fn rejects_sibling_with_shared_prefix() {
        assert!(!path_within(
            Path::new(r"C:\Temp"),
            Path::new(r"C:\Temp2\a.tmp")
        ));
    }

    #[test]
    fn rejects_the_root_itself() {
        assert!(!path_within(Path::new(r"C:\Temp"), Path::new(r"C:\Temp")));
    }

    #[test]
    fn rejects_traversal() {
        assert!(!path_within(
            Path::new(r"C:\Temp"),
            Path::new(r"C:\Temp\..\Windows\System32\kernel32.dll")
        ));
    }

    #[test]
    fn rejects_prefix_string_without_separator() {
        assert!(!path_within(
            Path::new(r"C:\Temp"),
            Path::new(r"C:\Temporary\x.tmp")
        ));
    }

    fn plan(paths: &[&str]) -> TempPlan {
        TempPlan {
            roots: vec![r"C:\Temp".to_string()],
            entries: paths
                .iter()
                .map(|p| TempPlanEntry {
                    path: p.to_string(),
                    size: 10,
                })
                .collect(),
            created_at: 0,
        }
    }

    #[test]
    fn plan_must_stay_inside_allowed_roots() {
        let roots = vec![PathBuf::from(r"C:\Temp")];
        assert!(plan_is_safe(&plan(&[r"C:\Temp\a.tmp"]), &roots).is_ok());
        assert!(plan_is_safe(&plan(&[r"C:\Windows\System32\a.dll"]), &roots).is_err());
        assert!(plan_is_safe(&plan(&[]), &roots).is_err());
    }

    #[test]
    fn plan_with_other_root_is_rejected() {
        let roots = vec![PathBuf::from(r"C:\Temp")];
        let mut p = plan(&[r"C:\Other\a.tmp"]);
        p.roots = vec![r"C:\Other".to_string()];
        assert!(plan_is_safe(&p, &roots).is_err());
    }
}
