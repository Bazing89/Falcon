use std::fs::{OpenOptions, TryLockError};
use std::path::Path;

use serde_json::{Value, json};

const FILE: &str = "kelvin.json";
const LOCK: &str = "kelvin.json.lock";

pub fn read(dir: &Path) -> Value {
    std::fs::read_to_string(dir.join(FILE)).ok().and_then(|text| serde_json::from_str(&text).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}))
}

pub fn update(dir: &Path, change: impl FnOnce(&mut Value)) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let lock_path = dir.join(LOCK);
    let lock = OpenOptions::new().create(true).write(true).open(&lock_path).map_err(|error| format!("{}: {error}", lock_path.display()))?;
    let path = dir.join(FILE);
    lock.try_lock().map_err(|error| match error {
        TryLockError::WouldBlock => format!("{}: another Falcon is writing it, try again", path.display()),
        TryLockError::Error(error) => format!("{}: {error}", lock_path.display()),
    })?;
    let mut settings = match std::fs::read_to_string(&path) {
        Ok(text) if text.trim().is_empty() => json!({}),
        Ok(text) => serde_json::from_str(&text).map_err(|error| format!("{}: not valid JSON; Falcon left it as it is ({error})", path.display()))?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    if !settings.is_object() {
        return Err(format!("{}: not valid JSON; Falcon left it as it is", path.display()));
    }
    change(&mut settings);
    let text = serde_json::to_string_pretty(&settings).expect("a JSON value serializes");
    falcon_engine::atomic_file::write(&path, text.as_bytes()).map_err(|error| format!("{}: {error}", path.display()))?;
    lock.unlock().map_err(|error| format!("{}: {error}", lock_path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_updates_of_falcon_json_keep_every_section() {
        let dir = crate::test_ref::scratch("falcon-json-concurrent");
        let rounds = 100;
        let first = std::thread::spawn({
            let dir = dir.clone();
            move || {
                for round in 0..rounds {
                    while update(&dir, |settings| settings["first"] = json!({ "round": round })).is_err() {}
                }
            }
        });
        let second = std::thread::spawn({
            let dir = dir.clone();
            move || {
                for round in 0..rounds {
                    while update(&dir, |settings| settings["second"] = json!({ "round": round })).is_err() {}
                }
            }
        });
        first.join().unwrap();
        second.join().unwrap();
        let settings = read(&dir);
        assert_eq!(settings["first"]["round"], json!(rounds - 1), "the first section survived the interleaving");
        assert_eq!(settings["second"]["round"], json!(rounds - 1), "the second section survived the interleaving");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_update_fails_at_once_while_another_holds_the_lock() {
        let dir = crate::test_ref::scratch("falcon-json-held");
        std::fs::create_dir_all(&dir).unwrap();
        let lock = OpenOptions::new().create(true).write(true).open(dir.join(LOCK)).unwrap();
        lock.lock().unwrap();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let holder = std::thread::spawn(move || {
            let _ = released.recv_timeout(std::time::Duration::from_millis(500));
            lock.unlock().unwrap();
        });
        let error = update(&dir, |settings| settings["appearance"] = json!({ "theme": "dark" })).unwrap_err();
        assert!(error.contains("another Falcon") && error.contains(FILE), "{error}");
        assert!(!dir.join(FILE).exists(), "nothing was written while the lock was held");
        release.send(()).unwrap();
        holder.join().unwrap();
        update(&dir, |settings| settings["appearance"] = json!({ "theme": "dark" })).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unparseable_falcon_json_is_left_as_it_is() {
        let dir = crate::test_ref::scratch("falcon-json-broken");
        std::fs::create_dir_all(&dir).unwrap();
        for text in ["{ not json", "[1, 2, 3]"] {
            std::fs::write(dir.join(FILE), text).unwrap();
            let error = update(&dir, |settings| settings["appearance"] = json!({ "theme": "dark" })).unwrap_err();
            assert!(error.contains("not valid JSON") && error.contains(FILE), "{error}");
            assert_eq!(std::fs::read_to_string(dir.join(FILE)).unwrap(), text, "the file is not overwritten");
        }
        std::fs::write(dir.join(FILE), "").unwrap();
        update(&dir, |settings| settings["appearance"] = json!({ "theme": "dark" })).unwrap();
        assert_eq!(read(&dir)["appearance"]["theme"], "dark", "an empty file starts from nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
