//! `victory preload` with nothing to do: skipped.
//!
//! A preload that changes nothing still took about 35 s of every start (2026-12-05, Ryzen 5 3600,
//! NVMe): 16 s going over the 25,984 translated shaders, 3 s naming the 2,710 pipelines earlier runs
//! used to find each made already, and 13 s putting the 3,509 loading and slow ones into the
//! pipeline library, which held them. After a whole preload this writes down what it depended on
//! (`preload-stamp.txt` beside the pipeline lists); the next preload that finds the same skips its
//! work. Anything that could give it work makes the stamp another: this program, the switches, the
//! title's files, the translated shaders, the card and its driver, the pipelines earlier runs used
//! (as a set: a run rewrites the list in its own order), the slow ones, the known pipelines and
//! the host pipeline library. `VICTORY_PRELOAD_ALWAYS=1`: never skipped; `--all` is never skipped.

use std::path::{Path, PathBuf};

const STAMP_FILE: &str = "preload-stamp.txt";

/// Switches that do not change what a preload makes (they name a run's diagnostics or the
/// preload's own threads).
const NOT_COUNTED: &[&str] = &["VICTORY_TIMELINE", "VICTORY_AB", "VICTORY_PRELOAD", "VICTORY_LOG", "VICTORY_BENCH"];

/// Whether a preload stamp may skip this preload.
pub(crate) fn may_skip(all: bool) -> bool {
    !all && std::env::var_os("VICTORY_PRELOAD_ALWAYS").is_none_or(|v| v != "1")
}

/// The stamp of what a preload over `paths` depends on now, as 32 hex digits.
pub(crate) fn now(paths: &[PathBuf], pipelines: &Path) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"preload stamp 1\n");
    if let Ok(exe) = std::env::current_exe() {
        h.update(exe.to_string_lossy().to_lowercase().as_bytes());
        file_line(&mut h, &exe);
    }
    let mut vars: Vec<(String, String)> = std::env::vars()
        .filter(|(k, _)| k.starts_with("VICTORY_") && !NOT_COUNTED.iter().any(|n| k.starts_with(n)))
        .collect();
    vars.sort();
    for (k, v) in vars {
        h.update(format!("{k}={v}\n").as_bytes());
    }
    for path in paths {
        tree(&mut h, path);
    }
    tree(&mut h, &pipelines.with_file_name("shaders"));
    h.update(victory_hle::known_pipelines::adapters_and_drivers().as_bytes());
    for name in ["known-pipelines.bin", "known-shaders.bin", "warm-bad.txt", "warm-done.txt", "static-samplers.txt"] {
        file_line(&mut h, &pipelines.join(name));
    }
    set_of_first_words(&mut h, &pipelines.join("early-pipelines.txt"));
    set_of_first_words(&mut h, &pipelines.join("slow-pipelines.txt"));
    tree(&mut h, &pipelines.join("adapters"));
    if let Some(shared) = std::env::var_os("VICTORY_LIBRARY_DIR") {
        tree(&mut h, Path::new(&shared));
    }
    h.finalize().to_hex()[..32].to_owned()
}

/// The stamp the last whole preload left, if any.
pub(crate) fn last(pipelines: &Path) -> Option<String> {
    let text = std::fs::read_to_string(pipelines.join(STAMP_FILE)).ok()?;
    let stamp = text.lines().next()?.trim().to_owned();
    (stamp.len() == 32).then_some(stamp)
}

/// Writes `stamp` down after a whole preload.
pub(crate) fn keep(pipelines: &Path, stamp: &str) {
    let text = format!("{stamp}\nwritten by a whole `victory preload`; the next one with the same stamp is skipped\n");
    if let Err(error) = std::fs::write(pipelines.join(STAMP_FILE), text) {
        println!("preload stamp not written ({error}): the next preload runs whole");
    }
}

/// Forgets the stamp (before a preload runs, so one stopped half way is not taken as whole).
pub(crate) fn forget(pipelines: &Path) {
    let _ = std::fs::remove_file(pipelines.join(STAMP_FILE));
}

fn file_line(h: &mut blake3::Hasher, path: &Path) {
    h.update(path.to_string_lossy().as_bytes());
    match std::fs::metadata(path) {
        Ok(m) => {
            let modified = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            h.update(format!(" {} {modified}\n", m.len()).as_bytes());
        }
        Err(_) => {
            h.update(b" missing\n");
        }
    }
}

/// Every file under `root` (or `root` itself): its path, size and time, in name order.
fn tree(h: &mut blake3::Hasher, root: &Path) {
    if root.is_file() {
        file_line(h, root);
        return;
    }
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(root)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        // A lock file is touched by every run that writes the library, and says nothing.
        .filter(|e| e.path().extension().is_none_or(|x| x != "lock"))
        .map(walkdir::DirEntry::into_path)
        .collect();
    files.sort();
    h.update(format!("{} files under {}\n", files.len(), root.display()).as_bytes());
    for file in files {
        file_line(h, &file);
    }
}

/// The set of first words of `path`'s lines (pipeline keys; the slow list adds milliseconds).
fn set_of_first_words(h: &mut blake3::Hasher, path: &Path) {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut keys: Vec<&str> = text.lines().filter_map(|l| l.split_whitespace().next()).collect();
    keys.sort_unstable();
    keys.dedup();
    h.update(format!("{} keys in {}\n", keys.len(), path.display()).as_bytes());
    for key in keys {
        h.update(key.as_bytes());
        h.update(b"\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_set_of_keys_in_another_order_is_the_same_and_one_more_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let list = dir.path().join("early-pipelines.txt");
        let stamp = |text: &str| {
            std::fs::write(&list, text).unwrap();
            let mut h = blake3::Hasher::new();
            set_of_first_words(&mut h, &list);
            h.finalize()
        };
        let a = stamp("aa\nbb\ncc");
        assert_eq!(a, stamp("cc\naa\nbb\n"));
        assert_eq!(a, stamp("aa 120\nbb 4000\ncc 7\naa 99"));
        assert_ne!(a, stamp("aa\nbb\ncc\ndd"));
    }

    #[test]
    fn a_file_changed_under_a_folder_changes_the_stamp() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("one.bin"), b"1").unwrap();
        let take = || {
            let mut h = blake3::Hasher::new();
            tree(&mut h, dir.path());
            h.finalize()
        };
        let first = take();
        assert_eq!(first, take());
        std::fs::write(dir.path().join("host-pipelines.lock"), b"").unwrap();
        assert_eq!(first, take(), "a lock file says nothing");
        std::fs::write(dir.path().join("one.bin"), b"12").unwrap();
        assert_ne!(first, take());
    }

    #[test]
    fn a_stamp_kept_is_read_back_and_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(last(dir.path()), None);
        keep(dir.path(), "0123456789abcdef0123456789abcdef");
        assert_eq!(last(dir.path()).as_deref(), Some("0123456789abcdef0123456789abcdef"));
        forget(dir.path());
        assert_eq!(last(dir.path()), None);
    }
}
