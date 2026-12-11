//! Temporary-file scan and delete with the filesystem rules in one testable place.
//!
//! The scanner never follows a link or a junction out of a root, the delete step
//! re-checks every path against the allowed roots, and the freed byte count comes
//! from the file that was actually removed, not from the earlier scan.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::{TempCleanResult, TempFolder, TempScan};
use crate::temp::{path_within, plan_is_safe, TempPlan, TempPlanEntry};

/// A plan older than this is refused: the disk may have changed a lot since then.
pub const PLAN_TTL_SECS: u64 = 900;

#[derive(Debug, Clone, PartialEq)]
pub struct ScanLimits {
    pub max_entries: usize,
    pub max_depth: usize,
    /// Files modified this recently may be in use, so the scan leaves them out.
    pub min_age_secs: u64,
}

impl Default for ScanLimits {
    fn default() -> Self {
        Self {
            max_entries: 20_000,
            max_depth: 4,
            min_age_secs: 60,
        }
    }
}

pub fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Scan `roots` and return what to show the user plus the exact deletion plan.
pub fn scan(roots: &[PathBuf], limits: &ScanLimits) -> (TempScan, TempPlan) {
    let mut entries: Vec<TempPlanEntry> = Vec::new();
    let mut folders: Vec<TempFolder> = Vec::new();

    for root in roots {
        let mut folder = TempFolder {
            path: root.display().to_string(),
            files: 0,
            bytes: 0,
        };
        let canonical_root = canonical(root).unwrap_or_else(|| normalize(root.clone()));
        walk(&canonical_root, root, 0, limits, &mut entries, &mut folder);
        folders.push(folder);
    }

    let bytes = entries
        .iter()
        .fold(0u64, |total, entry| total.saturating_add(entry.size));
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
        entries,
        created_at: now_epoch(),
    };
    let scan = TempScan {
        folders,
        file_count: plan.entries.len(),
        bytes,
        sample_paths,
    };
    (scan, plan)
}

fn walk(
    canonical_root: &Path,
    directory: &Path,
    depth: usize,
    limits: &ScanLimits,
    entries: &mut Vec<TempPlanEntry>,
    folder: &mut TempFolder,
) {
    if entries.len() >= limits.max_entries {
        return;
    }
    let Ok(listing) = fs::read_dir(directory) else {
        return;
    };
    for item in listing.flatten() {
        if entries.len() >= limits.max_entries {
            return;
        }
        let path = item.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            continue;
        };
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            continue;
        }
        // Canonicalising resolves junctions and links, so a folder that points
        // outside the root is skipped before anything below it is read.
        let Some(real) = canonical(&path) else {
            continue;
        };
        if !path_within(canonical_root, &real) {
            continue;
        }
        if file_type.is_dir() {
            if depth < limits.max_depth {
                walk(canonical_root, &path, depth + 1, limits, entries, folder);
            }
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        if !old_enough(&metadata, limits.min_age_secs) {
            continue;
        }
        folder.files += 1;
        folder.bytes = folder.bytes.saturating_add(metadata.len());
        entries.push(TempPlanEntry {
            path: path.display().to_string(),
            size: metadata.len(),
        });
    }
}

fn old_enough(metadata: &fs::Metadata, min_age_secs: u64) -> bool {
    let Ok(modified) = metadata.modified() else {
        // Unknown age: treat it as old, the delete step still checks the file.
        return true;
    };
    let age = SystemTime::now()
        .duration_since(modified)
        .map(|duration| duration.as_secs())
        .unwrap_or(min_age_secs);
    age >= min_age_secs
}

/// Delete exactly the files in `plan`, never anything else.
pub fn delete(
    plan: &TempPlan,
    allowed_roots: &[PathBuf],
    now: u64,
) -> Result<TempCleanResult, String> {
    plan_is_safe(plan, allowed_roots)?;
    if now.saturating_sub(plan.created_at) > PLAN_TTL_SECS {
        return Err(
            "That scan is more than 15 minutes old. Scan again before deleting.".to_string(),
        );
    }

    // The roots as the filesystem sees them. A link at a root itself is fine;
    // every folder below it must resolve inside this real path.
    let real_roots: Vec<PathBuf> = allowed_roots
        .iter()
        .filter_map(|root| canonical(root))
        .collect();

    let mut result = TempCleanResult::default();
    for entry in &plan.entries {
        let path = Path::new(&entry.path);
        if !allowed_roots.iter().any(|root| path_within(root, path)) {
            result.skipped += 1;
            continue;
        }
        // Check the folders, not only the last name: after the scan a folder in
        // the path can be replaced by a link or junction that leads elsewhere.
        if !parent_is_safe(path, &real_roots) {
            result.skipped += 1;
            continue;
        }
        // Read the file again: the plan may be minutes old, and a path inside a
        // root can have been replaced by a link to somewhere else.
        let Ok(metadata) = fs::symlink_metadata(path) else {
            result.skipped += 1;
            continue;
        };
        if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
            result.skipped += 1;
            continue;
        }
        let size = metadata.len();
        match fs::remove_file(path) {
            Ok(()) => {
                result.deleted += 1;
                result.bytes_freed = result.bytes_freed.saturating_add(size);
            }
            // In use, locked, or already gone: report it as skipped, never as freed.
            Err(_) => result.skipped += 1,
        }
    }
    Ok(result)
}

/// True when the file's folder still resolves inside a real root and no folder
/// between the root and the file is a link or junction.
fn parent_is_safe(path: &Path, real_roots: &[PathBuf]) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    let Some(real_parent) = canonical(parent) else {
        return false;
    };
    real_roots
        .iter()
        .any(|root| within_or_equal(root, &real_parent) && !has_reparse_point(root, &real_parent))
}

fn comparable(path: &Path) -> String {
    let text = path
        .to_string_lossy()
        .replace('/', r"\")
        .trim_end_matches('\\')
        .to_string();
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text
    }
}

/// True when `candidate` is `root` itself or a path strictly inside it.
fn within_or_equal(root: &Path, candidate: &Path) -> bool {
    let root = comparable(root);
    let candidate = comparable(candidate);
    candidate == root
        || (candidate.len() > root.len()
            && candidate.starts_with(&root)
            && candidate.as_bytes().get(root.len()) == Some(&b'\\'))
}

/// Walk from `deep` up to `root`; any link, junction or unreadable folder is a
/// reason to leave the file alone.
fn has_reparse_point(root: &Path, deep: &Path) -> bool {
    let root_text = comparable(root);
    for ancestor in deep.ancestors() {
        if comparable(ancestor) == root_text {
            return false;
        }
        if !within_or_equal(root, ancestor) {
            return true;
        }
        match fs::symlink_metadata(ancestor) {
            Ok(metadata) if is_reparse_point(&metadata) => return true,
            Ok(_) => {}
            Err(_) => return true,
        }
    }
    true
}

fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn canonical(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path).ok().map(strip_verbatim)
}

/// Windows canonical paths start with `\\?\`; drop it so the plain form matches.
fn strip_verbatim(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path
}

fn normalize(path: PathBuf) -> PathBuf {
    PathBuf::from(path.to_string_lossy().replace('/', r"\"))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch {
        root: PathBuf,
    }

    impl Scratch {
        fn new(tag: &str) -> Self {
            let unique = format!(
                "quadton-test-{tag}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            );
            let root = std::env::temp_dir().join(unique);
            fs::create_dir_all(&root).expect("create scratch root");
            Self { root }
        }

        fn file(&self, name: &str, bytes: usize) -> PathBuf {
            let path = self.root.join(name);
            fs::write(&path, vec![b'x'; bytes]).expect("write test file");
            path
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn limits() -> ScanLimits {
        ScanLimits {
            max_entries: 100,
            max_depth: 4,
            min_age_secs: 0,
        }
    }

    fn plan_for(root: &Path) -> TempPlan {
        let (_, plan) = scan(std::slice::from_ref(&root.to_path_buf()), &limits());
        plan
    }

    #[test]
    fn scan_counts_files_and_delete_frees_the_same_bytes() {
        let scratch = Scratch::new("roundtrip");
        fs::create_dir_all(scratch.root.join("sub")).expect("subdir");
        scratch.file("a.tmp", 10);
        scratch.file("sub/b.tmp", 20);
        scratch.file("sub/c.tmp", 30);

        let (scan, plan) = scan(std::slice::from_ref(&scratch.root), &limits());
        assert_eq!(scan.file_count, 3);
        assert_eq!(scan.bytes, 60);
        assert_eq!(plan.total_bytes(), 60);

        let result = delete(&plan, std::slice::from_ref(&scratch.root), plan.created_at)
            .expect("delete works");
        assert_eq!(result.deleted, 3);
        assert_eq!(result.skipped, 0);
        assert_eq!(result.bytes_freed, 60);
        assert_eq!(result.bytes_freed, scan.bytes);
        assert!(!scratch.root.join("a.tmp").exists());
        assert!(!scratch.root.join("sub/b.tmp").exists());
    }

    #[test]
    fn reported_size_uses_the_file_at_delete_time() {
        let scratch = Scratch::new("grown");
        let path = scratch.file("grow.tmp", 10);
        let plan = plan_for(&scratch.root);
        fs::write(&path, vec![b'x'; 25]).expect("grow file");

        let result = delete(&plan, std::slice::from_ref(&scratch.root), plan.created_at)
            .expect("delete works");
        assert_eq!(result.deleted, 1);
        assert_eq!(result.bytes_freed, 25);
        assert!(!path.exists());
    }

    #[test]
    fn a_file_missing_at_delete_time_is_skipped_not_freed() {
        let scratch = Scratch::new("gone");
        let path = scratch.file("gone.tmp", 40);
        let plan = plan_for(&scratch.root);
        fs::remove_file(&path).expect("remove before delete");

        let result = delete(&plan, std::slice::from_ref(&scratch.root), plan.created_at)
            .expect("delete works");
        assert_eq!(result.deleted, 0);
        assert_eq!(result.skipped, 1);
        assert_eq!(result.bytes_freed, 0);
    }

    #[test]
    fn a_file_added_after_the_scan_is_not_deleted() {
        let scratch = Scratch::new("later");
        scratch.file("scanned.tmp", 5);
        let plan = plan_for(&scratch.root);
        let later = scratch.file("later.tmp", 5);

        let result = delete(&plan, std::slice::from_ref(&scratch.root), plan.created_at)
            .expect("delete works");
        assert_eq!(result.deleted, 1);
        assert_eq!(result.bytes_freed, 5);
        assert!(later.exists());
    }

    #[test]
    fn files_touched_just_now_are_left_out_of_the_scan() {
        let scratch = Scratch::new("fresh");
        scratch.file("fresh.tmp", 8);
        let strict = ScanLimits {
            min_age_secs: 60,
            ..limits()
        };
        let (scan, _) = scan(std::slice::from_ref(&scratch.root), &strict);
        assert_eq!(scan.file_count, 0);
    }

    #[test]
    fn delete_refuses_a_plan_with_an_outside_path() {
        let scratch = Scratch::new("outside");
        let inside = scratch.file("inside.tmp", 3);
        let outside =
            std::env::temp_dir().join(format!("quadton-outside-{}.tmp", std::process::id()));
        fs::write(&outside, b"secret").expect("write outside file");

        let plan = TempPlan {
            roots: vec![scratch.root.display().to_string()],
            entries: vec![
                TempPlanEntry {
                    path: inside.display().to_string(),
                    size: 3,
                },
                TempPlanEntry {
                    path: outside.display().to_string(),
                    size: 6,
                },
            ],
            created_at: now_epoch(),
        };
        let result = delete(&plan, std::slice::from_ref(&scratch.root), now_epoch());
        assert!(result.is_err());
        assert!(outside.exists(), "outside file must survive");
        assert!(inside.exists(), "nothing may be deleted by a rejected plan");
        let _ = fs::remove_file(&outside);
    }

    #[test]
    fn adversarial_paths_are_rejected() {
        let root = Path::new(r"C:\Users\Ann\AppData\Local\Temp");
        let roots = vec![root.to_path_buf()];
        let cases = [
            r"C:\Users\Ann\AppData\Local\Temp\..\..\Windows\System32\a.dll",
            r"C:\Windows\System32\a.dll",
            r"D:\Temp\a.tmp",
            "",
            r"C:\Users\Ann\AppData\Local\TempEvil\a.tmp",
        ];
        for case in cases {
            let plan = TempPlan {
                roots: vec![root.display().to_string()],
                entries: vec![TempPlanEntry {
                    path: case.to_string(),
                    size: 1,
                }],
                created_at: 10,
            };
            assert!(
                super::plan_is_safe(&plan, &roots).is_err(),
                "path was accepted: {case}"
            );
            assert!(
                delete(&plan, &roots, 10).is_err(),
                "delete accepted: {case}"
            );
        }
    }

    #[test]
    fn unicode_names_inside_a_root_are_accepted() {
        let scratch = Scratch::new("unicode");
        let path = scratch.file("файл-Ω-🙂.tmp", 7);
        let plan = plan_for(&scratch.root);
        assert_eq!(plan.entries.len(), 1);
        assert_eq!(plan.entries[0].path, path.display().to_string());
        let result = delete(&plan, std::slice::from_ref(&scratch.root), plan.created_at)
            .expect("delete works");
        assert_eq!(result.bytes_freed, 7);
        assert!(!path.exists());
    }

    #[test]
    fn a_directory_listed_as_a_file_is_skipped() {
        let scratch = Scratch::new("dir-entry");
        let folder = scratch.root.join("pretend.tmp");
        fs::create_dir_all(&folder).expect("directory");
        let plan = TempPlan {
            roots: vec![scratch.root.display().to_string()],
            entries: vec![TempPlanEntry {
                path: folder.display().to_string(),
                size: 0,
            }],
            created_at: now_epoch(),
        };
        let result =
            delete(&plan, std::slice::from_ref(&scratch.root), now_epoch()).expect("delete works");
        assert_eq!(result.deleted, 0);
        assert_eq!(result.skipped, 1);
        assert!(folder.is_dir());
    }

    #[test]
    fn an_expired_plan_is_refused() {
        let scratch = Scratch::new("expired");
        scratch.file("old.tmp", 4);
        let plan = plan_for(&scratch.root);
        let result = delete(
            &plan,
            std::slice::from_ref(&scratch.root),
            plan.created_at + PLAN_TTL_SECS + 1,
        );
        assert!(result.is_err());
        assert!(scratch.root.join("old.tmp").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_folder_out_of_the_root_is_not_scanned() {
        use std::os::unix::fs::symlink;
        let scratch = Scratch::new("link-dir");
        let outside = scratch
            .root
            .join("..")
            .join(format!("quadton-outside-{}-dir", std::process::id()));
        fs::create_dir_all(&outside).expect("outside dir");
        fs::write(outside.join("secret.tmp"), b"secret").expect("secret");
        symlink(&outside, scratch.root.join("link")).expect("symlink");

        let (scan, plan) = scan(std::slice::from_ref(&scratch.root), &limits());
        assert_eq!(scan.file_count, 0);
        assert!(plan.entries.is_empty());
        let _ = fs::remove_dir_all(&outside);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_file_out_of_the_root_is_not_deleted() {
        use std::os::unix::fs::symlink;
        let scratch = Scratch::new("link-file");
        let outside = scratch
            .root
            .join("..")
            .join(format!("quadton-outside-{}-file.tmp", std::process::id()));
        fs::write(&outside, b"secret").expect("secret");
        let link = scratch.root.join("link.tmp");
        symlink(&outside, &link).expect("symlink");

        let plan = TempPlan {
            roots: vec![scratch.root.display().to_string()],
            entries: vec![TempPlanEntry {
                path: link.display().to_string(),
                size: 6,
            }],
            created_at: now_epoch(),
        };
        let result =
            delete(&plan, std::slice::from_ref(&scratch.root), now_epoch()).expect("delete works");
        assert_eq!(result.deleted, 0);
        assert_eq!(result.bytes_freed, 0);
        assert!(outside.exists());
        assert!(link.exists(), "the link itself is left alone");
        let _ = fs::remove_file(&outside);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_swapped_for_a_symlink_after_the_scan_deletes_nothing() {
        use std::os::unix::fs::symlink;
        let scratch = Scratch::new("swap-link");
        let inside = scratch.root.join("sub");
        fs::create_dir_all(&inside).expect("subdir");
        scratch.file("sub/victim.tmp", 6);

        let outside = scratch
            .root
            .join("..")
            .join(format!("quadton-outside-{}-swap", std::process::id()));
        fs::create_dir_all(&outside).expect("outside dir");
        fs::write(outside.join("victim.tmp"), b"secret").expect("outside file");

        let plan = plan_for(&scratch.root);
        assert_eq!(plan.entries.len(), 1);

        // The scan is done. Now replace the scanned folder with a link out.
        fs::remove_dir_all(&inside).expect("remove scanned folder");
        symlink(&outside, &inside).expect("symlink");

        let result = delete(&plan, std::slice::from_ref(&scratch.root), plan.created_at)
            .expect("delete returns a result");
        assert_eq!(result.deleted, 0, "a swapped folder must delete nothing");
        assert_eq!(result.bytes_freed, 0);
        assert_eq!(result.skipped, 1);
        assert!(
            outside.join("victim.tmp").exists(),
            "the file outside the root must survive"
        );
        let _ = fs::remove_dir_all(&outside);
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_swapped_for_a_junction_after_the_scan_deletes_nothing() {
        let scratch = Scratch::new("swap-junction");
        let inside = scratch.root.join("sub");
        fs::create_dir_all(&inside).expect("subdir");
        scratch.file("sub/victim.tmp", 6);

        let outside = scratch.root.join("..").join(format!(
            "quadton-outside-{}-swap-junction",
            std::process::id()
        ));
        fs::create_dir_all(&outside).expect("outside dir");
        fs::write(outside.join("victim.tmp"), b"secret").expect("outside file");

        let plan = plan_for(&scratch.root);
        assert_eq!(plan.entries.len(), 1);

        fs::remove_dir_all(&inside).expect("remove scanned folder");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&inside)
            .arg(&outside)
            .status();
        let made = matches!(status, Ok(code) if code.success());
        if made {
            let result = delete(&plan, std::slice::from_ref(&scratch.root), plan.created_at)
                .expect("delete returns a result");
            assert_eq!(result.deleted, 0, "a swapped folder must delete nothing");
            assert_eq!(result.bytes_freed, 0);
            assert_eq!(result.skipped, 1);
            assert!(
                outside.join("victim.tmp").exists(),
                "the file outside the root must survive"
            );
            let _ = fs::remove_dir(&inside);
        }
        let _ = fs::remove_dir_all(&outside);
    }

    #[cfg(windows)]
    #[test]
    fn a_junction_out_of_the_root_is_not_scanned() {
        let scratch = Scratch::new("junction");
        let outside = scratch
            .root
            .join("..")
            .join(format!("quadton-outside-{}-junction", std::process::id()));
        fs::create_dir_all(&outside).expect("outside dir");
        fs::write(outside.join("secret.tmp"), b"secret").expect("secret");
        let link = scratch.root.join("junction");
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&outside)
            .status();
        let made = matches!(status, Ok(code) if code.success());
        if made {
            let (scan, plan) = scan(std::slice::from_ref(&scratch.root), &limits());
            assert_eq!(scan.file_count, 0);
            assert!(plan.entries.is_empty());
            assert!(outside.join("secret.tmp").exists());
        }
        let _ = fs::remove_dir_all(&outside);
    }
}
