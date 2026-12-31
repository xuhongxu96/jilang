//! Files that can be made or downloaded again. They are kept for as long as
//! they are used now and then, which their modification time records.

use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// Files that nothing used for this long are deleted.
const LIFETIME: Duration = DAY.saturating_mul(30);
/// When a folder is larger, what was not used for the longest time goes first.
const MOST_BYTES: u64 = 10 << 30;

/// Records that a file is in use.
pub fn touch(path: &Path) {
    let outdated = |file: &File| Some(file.metadata().ok()?.modified().ok()?.elapsed().ok()? > DAY);
    if let Ok(file) = File::options().append(true).open(path)
        && outdated(&file) == Some(true)
    {
        // Without the record the file is only made again sooner.
        let _ = file.set_modified(SystemTime::now());
    }
}

/// Deletes the files in `dir` that are not worth keeping.
pub fn tidy(dir: &Path) {
    tidy_to(dir, LIFETIME, MOST_BYTES);
}

fn tidy_to(dir: &Path, lifetime: Duration, most: u64) {
    // There is nothing to tidy before the first use.
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let data = entry.metadata().ok().filter(|data| data.is_file())?;
            Some((data.modified().ok()?, data.len(), entry.path()))
        })
        .collect();
    files.sort_by_key(|(used, ..)| std::cmp::Reverse(*used));
    let mut total = 0;
    for (used, bytes, path) in files {
        total += bytes;
        if total > most || used.elapsed().is_ok_and(|age| age > lifetime) {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deletes_what_is_old_or_too_much() {
        let dir = std::env::temp_dir().join(format!("jilang-cache-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for (name, days) in [("new", 0), ("recent", 2), ("older", 5), ("old", 40)] {
            fs::write(dir.join(name), [0; 10]).unwrap();
            let file = File::options().append(true).open(dir.join(name)).unwrap();
            file.set_modified(SystemTime::now() - DAY * days).unwrap();
        }
        let left = || {
            let names = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
            let mut names: Vec<String> = names.collect();
            names.sort();
            names
        };
        tidy_to(&dir, LIFETIME, 1000);
        assert_eq!(left(), ["new", "older", "recent"]);
        tidy_to(&dir, LIFETIME, 20);
        assert_eq!(left(), ["new", "recent"]);
        touch(&dir.join("recent"));
        let age = dir.join("recent").metadata().unwrap().modified().unwrap().elapsed().unwrap();
        assert!(age < DAY);
        fs::remove_dir_all(dir).unwrap();
    }
}
