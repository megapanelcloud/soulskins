//! The only module that touches files: `config.toml` and `data.json`.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::logic::data::Data;

const FILE: &str = "data.json";
const CONFIG: &str = "config.toml";

/// The text of `config.toml`, first written from `defaults` when there is none.
pub fn read_config(folder: &Path, defaults: &str) -> io::Result<String> {
    let path = folder.join(CONFIG);
    match fs::read_to_string(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            fs::create_dir_all(folder)?;
            fs::write(&path, defaults)?;
            Ok(defaults.to_owned())
        }
        read => read,
    }
}

pub struct Store {
    path: PathBuf,
    data: Mutex<Data>,
    /// Held while writing, so an older snapshot never replaces a newer one.
    writer: Mutex<()>,
    dirty: AtomicBool,
    /// The file could not be read or set aside, so it is never written over.
    read_only: bool,
}

impl Store {
    /// Loads the file of `folder`. A damaged one is set aside; one that cannot be read or moved
    /// stays as it is and nothing is saved. Either way the store starts empty and says why.
    pub fn open(folder: &Path, now: u64) -> (Store, Option<String>) {
        let path = folder.join(FILE);
        let (mut data, warning, read_only) = load(&path, now);
        data.prune(now);
        let store = Store {
            path,
            data: Mutex::new(data),
            writer: Mutex::new(()),
            dirty: AtomicBool::new(false),
            read_only,
        };
        (store, warning)
    }

    pub fn read<T>(&self, f: impl FnOnce(&Data) -> T) -> T {
        f(&self.data.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn update(&self, f: impl FnOnce(&mut Data)) {
        f(&mut self.data.lock().unwrap_or_else(PoisonError::into_inner));
        self.dirty.store(true, Ordering::SeqCst);
    }

    /// Writes the file if something changed; blocks, so not for world threads.
    pub fn save(&self) -> io::Result<()> {
        let _writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        if self.read_only || !self.dirty.swap(false, Ordering::SeqCst) {
            return Ok(());
        }
        let written = self.write();
        if written.is_err() {
            self.dirty.store(true, Ordering::SeqCst);
        }
        written
    }

    fn write(&self) -> io::Result<()> {
        // Turned into text outside the lock, which menus and placeholders need too.
        let snapshot = self.read(Data::clone);
        let text = serde_json::to_string(&snapshot)?;
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, text)?;
        fs::rename(&temporary, &self.path)
    }
}

/// The file's data, what to report and whether the file must stay untouched.
fn load(path: &Path, now: u64) -> (Data, Option<String>, bool) {
    let unsaved = "skin choices are not saved until the server restarts";
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return (Data::default(), None, false),
        Err(e) => {
            let why = format!("could not read {FILE}: {e}; {unsaved}");
            return (Data::default(), Some(why), true);
        }
    };
    let error = match serde_json::from_slice(&bytes) {
        Ok(data) => return (data, None, false),
        Err(error) => error,
    };
    let (why, read_only) = match set_aside(path, now) {
        Ok(aside) => (format!("starting empty, the old file is {aside}"), false),
        Err(e) => (format!("it cannot be set aside ({e}), so {unsaved}"), true),
    };
    let why = format!("{FILE} is damaged: {error}; {why}");
    (Data::default(), Some(why), read_only)
}

/// Renames a damaged file without replacing an earlier one.
fn set_aside(path: &Path, now: u64) -> io::Result<String> {
    let mut aside = path.with_extension("json.broken");
    if aside.exists() {
        aside = path.with_extension(format!("json.broken-{now}"));
    }
    fs::rename(path, &aside)?;
    let name = aside.file_name().unwrap_or_default();
    Ok(name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::skin::SkinRef;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("soulskins-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_missing_config_is_written_and_an_existing_one_kept() {
        let folder = folder("config").join("new");
        assert_eq!(read_config(&folder, "a = 1").unwrap(), "a = 1");
        assert_eq!(read_config(&folder, "a = 2").unwrap(), "a = 1");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn choices_survive_a_restart() {
        let folder = folder("restart");
        let (store, warning) = Store::open(&folder, 0);
        assert!(warning.is_none());
        store.update(|d| d.choose(1, &SkinRef::name("bob"), true));
        store.save().unwrap();
        let (again, _) = Store::open(&folder, 0);
        assert_eq!(again.read(|d| d.chosen(1)), Some(SkinRef::name("bob")));
        fs::remove_dir_all(folder).unwrap();
    }

    /// Changes something and saves, as the running plugin would.
    fn choose_and_save(store: &Store) {
        store.update(|d| d.choose(2, &SkinRef::name("new"), true));
        store.save().unwrap();
    }

    #[test]
    fn damaged_files_are_set_aside_and_kept() {
        let folder = folder("damaged");
        for (round, bytes) in [&b"{"[..], b"{\"players\":\"\xff\"}"].iter().enumerate() {
            fs::write(folder.join(FILE), bytes).unwrap();
            let (store, warning) = Store::open(&folder, 7);
            assert!(warning.is_some());
            choose_and_save(&store);
            let aside = ["data.json.broken", "data.json.broken-7"][round];
            assert_eq!(&fs::read(folder.join(aside)).unwrap(), bytes);
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn an_unreadable_file_is_never_written_over() {
        // A folder in place of the file cannot be read, whoever runs the test.
        let folder = folder("unreadable");
        fs::create_dir(folder.join(FILE)).unwrap();
        let (store, warning) = Store::open(&folder, 0);
        assert!(warning.is_some_and(|w| w.contains("not saved")));
        choose_and_save(&store);
        assert!(folder.join(FILE).is_dir());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_moved_stays() {
        let folder = folder("stuck");
        fs::write(folder.join(FILE), "{").unwrap();
        fs::write(folder.join("data.json.broken"), "earlier").unwrap();
        fs::create_dir_all(folder.join("data.json.broken-7/in-the-way")).unwrap();
        let (store, warning) = Store::open(&folder, 7);
        assert!(warning.is_some_and(|w| w.contains("cannot be set aside")));
        choose_and_save(&store);
        assert_eq!(fs::read_to_string(folder.join(FILE)).unwrap(), "{");
        fs::remove_dir_all(folder).unwrap();
    }
}
