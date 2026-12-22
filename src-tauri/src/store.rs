//! To-dos and the quick note, in one SQLite file. It is opened for each call and closed again.

use rusqlite::{Connection, params};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Todo {
    pub id: i64,
    pub text: String,
    pub done: bool,
}

fn file() -> PathBuf {
    let base = std::env::var_os("APPDATA").unwrap_or_default();
    PathBuf::from(base).join("stip-ple").join("stip-ple.db")
}

fn open(path: &Path) -> rusqlite::Result<Connection> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let c = Connection::open(path)?;
    c.busy_timeout(Duration::from_secs(2))?;
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS todos(id INTEGER PRIMARY KEY, text TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS kv(key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )?;
    Ok(c)
}

fn list(c: &Connection) -> rusqlite::Result<Vec<Todo>> {
    let mut q = c.prepare("SELECT id, text, done FROM todos ORDER BY done, id")?;
    let rows = q.query_map([], |r| {
        Ok(Todo {
            id: r.get(0)?,
            text: r.get(1)?,
            done: r.get(2)?,
        })
    })?;
    rows.collect()
}

fn add(c: &Connection, text: &str) -> rusqlite::Result<()> {
    let text = text.trim();
    if !text.is_empty() {
        c.execute("INSERT INTO todos(text) VALUES (?1)", [text])?;
    }
    Ok(())
}

fn set(c: &Connection, id: i64, done: bool) -> rusqlite::Result<()> {
    c.execute(
        "UPDATE todos SET done = ?2 WHERE id = ?1",
        params![id, done],
    )?;
    Ok(())
}

fn remove(c: &Connection, id: i64) -> rusqlite::Result<()> {
    c.execute("DELETE FROM todos WHERE id = ?1", [id])?;
    Ok(())
}

fn read(c: &Connection, key: &str) -> rusqlite::Result<String> {
    let found = c.query_row("SELECT value FROM kv WHERE key = ?1", [key], |r| r.get(0));
    match found {
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(String::new()),
        other => other,
    }
}

fn write(c: &Connection, key: &str, text: &str) -> rusqlite::Result<()> {
    c.execute(
        "INSERT INTO kv(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2",
        [key, text],
    )?;
    Ok(())
}

/// A choice made in the bar; empty for none. Only a convenience: failing is not told.
pub fn setting(key: &str) -> String {
    with(|c| read(c, key)).unwrap_or_default()
}

pub fn set_setting(key: &str, value: &str) {
    let _ = with(|c| write(c, key, value));
}

/// The chosen theme; the pages know which ones there are.
#[tauri::command]
pub async fn ink() -> String {
    setting("ink")
}

#[tauri::command]
pub async fn ink_set(app: AppHandle, name: String) {
    set_setting("ink", &name);
    let _ = app.emit("ink", name);
}

/// Runs `work` on the file. The page only learns that it failed: the text stays out of errors.
fn with<T>(work: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T, String> {
    open(&file())
        .and_then(|c| work(&c))
        .map_err(|_| "Can't open your notes".to_string())
}

#[tauri::command]
pub async fn todos() -> Result<Vec<Todo>, String> {
    with(list)
}

#[tauri::command]
pub async fn todo_add(text: String) -> Result<Vec<Todo>, String> {
    with(|c| add(c, &text).and_then(|_| list(c)))
}

#[tauri::command]
pub async fn todo_set(id: i64, done: bool) -> Result<Vec<Todo>, String> {
    with(|c| set(c, id, done).and_then(|_| list(c)))
}

#[tauri::command]
pub async fn todo_remove(id: i64) -> Result<Vec<Todo>, String> {
    with(|c| remove(c, id).and_then(|_| list(c)))
}

#[tauri::command]
pub async fn note() -> Result<String, String> {
    with(|c| read(c, "note"))
}

#[tauri::command]
pub async fn note_save(text: String) -> Result<(), String> {
    with(|c| write(c, "note", &text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let p =
            std::env::temp_dir().join(format!("stip-ple-store-{name}-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }
    fn texts(c: &Connection) -> Vec<String> {
        list(c).unwrap().into_iter().map(|t| t.text).collect()
    }

    #[test]
    fn todos_survive_reopening() {
        let p = temp("reopen");
        add(&open(&p).unwrap(), "milk").unwrap();
        assert_eq!(texts(&open(&p).unwrap()), ["milk"]);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn open_todos_come_first() {
        let p = temp("order");
        let c = open(&p).unwrap();
        for t in ["a", "b", "c"] {
            add(&c, t).unwrap();
        }
        let a = list(&c).unwrap()[0].id;
        set(&c, a, true).unwrap();
        assert_eq!(texts(&c), ["b", "c", "a"]);
        assert!(list(&c).unwrap()[2].done);
        remove(&c, a).unwrap();
        assert_eq!(texts(&c), ["b", "c"]);
        drop(c);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn empty_todos_are_ignored() {
        let p = temp("empty");
        let c = open(&p).unwrap();
        add(&c, "  ").unwrap();
        add(&c, " a ").unwrap();
        assert_eq!(texts(&c), ["a"]);
        drop(c);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn the_note_is_replaced_not_added() {
        let p = temp("note");
        let c = open(&p).unwrap();
        assert_eq!(read(&c, "note").unwrap(), "");
        write(&c, "note", "one").unwrap();
        write(&c, "note", "two").unwrap();
        assert_eq!(read(&c, "note").unwrap(), "two");
        write(&c, "claude-session", "abc").unwrap();
        assert_eq!(read(&c, "note").unwrap(), "two");
        let rows: i64 = c
            .query_row("SELECT count(*) FROM kv", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 2);
        drop(c);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn settings_are_kept_apart() {
        let p = temp("settings");
        let c = open(&p).unwrap();
        write(&c, "ink", "sage").unwrap();
        write(&c, "claude-session", "abc").unwrap();
        assert_eq!(read(&c, "ink").unwrap(), "sage");
        assert_eq!(read(&c, "note").unwrap(), "");
        drop(c);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn text_is_never_run_as_sql() {
        let p = temp("sql");
        let c = open(&p).unwrap();
        let evil = "'); DROP TABLE todos;--";
        add(&c, evil).unwrap();
        write(&c, "note", evil).unwrap();
        assert_eq!(texts(&c), [evil]);
        assert_eq!(read(&c, "note").unwrap(), evil);
        drop(c);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn a_damaged_file_is_left_alone() {
        let p = temp("damaged");
        let junk = vec![b'x'; 4096];
        std::fs::write(&p, &junk).unwrap();
        let failed = open(&p).and_then(|c| list(&c)).is_err();
        assert!(failed);
        assert!(std::fs::read(&p).unwrap() == junk);
        let _ = std::fs::remove_file(&p);
    }
}
