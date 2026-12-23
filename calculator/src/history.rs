//! Finished calculations, kept between starts in `~/.local/share/zohara-calculator/history.json`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use zohara_calc_engine::{Calculation, Value};

const MAX_ITEMS: usize = 500;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub expression: String,
    pub result: String,
    /// The full value behind `result` (see [`Value::to_storage`]).
    pub value: String,
}

/// Oldest first, as in the file.
#[derive(Debug, Default)]
pub struct History {
    path: PathBuf,
    items: Vec<Item>,
}

impl History {
    pub fn load(path: PathBuf) -> Self {
        let items = match std::fs::read_to_string(&path) {
            Err(_) => Vec::new(), // no history yet
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                // Keep what can't be read, rather than writing over it at the next calculation.
                eprintln!("zohara-calculator: the history can't be read and starts empty: {e}");
                let _ = std::fs::rename(&path, path.with_extension("json.unreadable"));
                Vec::new()
            }),
        };
        Self { path, items }
    }

    pub fn oldest_first(&self) -> impl Iterator<Item = &Item> {
        self.items.iter()
    }

    /// Counted from the newest, as the list on screen is.
    pub fn nth_newest(&self, index: usize) -> Option<&Item> {
        self.items.iter().rev().nth(index)
    }

    /// Adds a calculation. Returns true when the oldest one had to go.
    pub fn add(&mut self, done: &Calculation) -> bool {
        self.items.push(Item {
            expression: done.expression.clone(),
            result: done.result.clone(),
            value: done.value.to_storage(),
        });
        let full = self.items.len() > MAX_ITEMS;
        if full {
            self.items.remove(0);
        }
        self.save();
        full
    }

    pub fn remove_nth_newest(&mut self, index: usize) {
        if index < self.items.len() {
            self.items.remove(self.items.len() - 1 - index);
            self.save();
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.save();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    fn save(&self) {
        if let Err(e) = self.write() {
            eprintln!("zohara-calculator: the history was not saved: {e}");
        }
    }

    /// Through a second file, so a crash half way can't leave a broken one.
    fn write(&self) -> std::io::Result<()> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = self.path.with_extension("json.new");
        std::fs::write(&new, serde_json::to_string(&self.items)?)?;
        std::fs::rename(new, &self.path)
    }
}

impl Item {
    pub fn full_value(&self) -> Option<Value> {
        Value::from_storage(&self.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("zohara-calculator-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder.join("history.json")
    }

    fn done(n: i64) -> Calculation {
        Calculation { expression: format!("{n}+0"), result: n.to_string(), value: Value::from_int(n) }
    }

    #[test]
    fn survives_a_restart() {
        let path = temp("restart");
        let mut h = History::load(path.clone());
        for n in 1..=3 {
            h.add(&done(n));
        }
        h.remove_nth_newest(1);
        let h = History::load(path.clone());
        assert_eq!(h.oldest_first().map(|i| i.result.as_str()).collect::<Vec<_>>(), ["1", "3"]);
        assert_eq!(h.nth_newest(0).unwrap().full_value(), Some(Value::from_int(3)));
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn has_a_limit() {
        let path = temp("limit");
        let mut h = History::load(path.clone());
        h.items = (0..MAX_ITEMS as i64).map(|n| Item { expression: String::new(), result: n.to_string(), value: String::new() }).collect();
        assert!(h.add(&done(7)));
        assert_eq!((h.len(), h.items[0].result.as_str()), (MAX_ITEMS, "1"));
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_broken_file_is_kept_aside() {
        let path = temp("broken");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "[{").unwrap();
        assert_eq!(History::load(path.clone()).len(), 0);
        assert_eq!(std::fs::read_to_string(path.with_extension("json.unreadable")).unwrap(), "[{");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
