//! Live reload: watch loaded files and re-read them when they change.
//!
//! Directories are watched rather than the files themselves: editors that
//! save by writing a new file and renaming it over the old one replace the
//! inode, which silently ends a per-file watch. Bursts of events (a
//! spreadsheet writing in chunks) are debounced into one reload.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

const DEBOUNCE: Duration = Duration::from_millis(250);

pub struct FileWatcher {
    watcher: RecommendedWatcher,
    watchedDirs: HashSet<PathBuf>,
    files: std::sync::Arc<std::sync::Mutex<HashSet<PathBuf>>>,
}

impl FileWatcher {
    /// `onChange` receives each debounced batch of changed, watched files.
    pub fn new(onChange: impl Fn(Vec<PathBuf>) + Send + 'static) -> Result<Self, String> {
        let (tx, rx) = channel::<PathBuf>();
        let files: std::sync::Arc<std::sync::Mutex<HashSet<PathBuf>>> = Default::default();
        let filter = files.clone();
        let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            let Ok(event) = res else { return };
            if !matches!(event.kind, EventKind::Create(_) | EventKind::Modify(_)) {
                return;
            }
            let watched = filter.lock().map(|f| f.clone()).unwrap_or_default();
            for p in event.paths {
                if watched.contains(&p) {
                    let _ = tx.send(p);
                }
            }
        })
        .map_err(|e| e.to_string())?;
        std::thread::spawn(move || debounceLoop(rx, onChange));
        Ok(Self { watcher, watchedDirs: HashSet::new(), files })
    }

    /// Watch exactly these files (and their directories).
    pub fn sync(&mut self, paths: &[PathBuf]) {
        let dirs: HashSet<PathBuf> = paths.iter().filter_map(|p| p.parent().map(PathBuf::from)).collect();
        for gone in self.watchedDirs.difference(&dirs).cloned().collect::<Vec<_>>() {
            let _ = self.watcher.unwatch(&gone);
            self.watchedDirs.remove(&gone);
        }
        for new in dirs.difference(&self.watchedDirs.clone()) {
            if self.watcher.watch(new, RecursiveMode::NonRecursive).is_ok() {
                self.watchedDirs.insert(new.clone());
            }
        }
        if let Ok(mut f) = self.files.lock() {
            *f = paths.iter().cloned().collect();
        }
    }
}

fn debounceLoop(rx: std::sync::mpsc::Receiver<PathBuf>, onChange: impl Fn(Vec<PathBuf>)) {
    loop {
        let Ok(first) = rx.recv() else { return };
        let mut batch: HashSet<PathBuf> = HashSet::from([first]);
        loop {
            match rx.recv_timeout(DEBOUNCE) {
                Ok(p) => {
                    batch.insert(p);
                }
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        onChange(batch.into_iter().collect());
    }
}

#[allow(dead_code)]
fn _assertSend(_: Sender<PathBuf>) {}
