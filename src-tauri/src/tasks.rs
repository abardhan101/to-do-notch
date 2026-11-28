use std::{
    fs::{self, OpenOptions},
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    id: String,
    title: String,
    completed: bool,
    created_at: u64,
}

#[derive(Deserialize, Serialize)]
struct TaskFile {
    version: u32,
    tasks: Vec<Task>,
}

impl TaskFile {
    fn read(path: &Path) -> Result<Self, String> {
        let json = match fs::read(path) {
            Ok(json) => json,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Self {
                    version: 1,
                    tasks: Vec::new(),
                });
            }
            Err(error) => return Err(error.to_string()),
        };
        let data: Self = serde_json::from_slice(&json).map_err(|error| error.to_string())?;
        if data.version != 1 {
            return Err(format!("Unsupported task file version {}", data.version));
        }
        Ok(data)
    }

    fn write(&self, path: &Path) -> Result<(), String> {
        let parent = path.parent().ok_or("Missing task data directory")?;
        let mut temp =
            tempfile::NamedTempFile::new_in(parent).map_err(|error| error.to_string())?;
        serde_json::to_writer(temp.as_file_mut(), self).map_err(|error| error.to_string())?;
        temp.as_file()
            .sync_all()
            .map_err(|error| error.to_string())?;
        temp.persist(path)
            .map_err(|error| error.error.to_string())?;
        Ok(())
    }
}

pub struct TaskStore {
    path: PathBuf,
}

impl TaskStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn change(&self, action: TaskAction) -> Result<Vec<Task>, String> {
        let parent = self.path.parent().ok_or("Missing task data directory")?;
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        // Lock the separate file so a second app instance reads the latest
        // snapshot even when the JSON file is replaced during the write.
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.path.with_extension("lock"))
            .map_err(|error| error.to_string())?;
        lock.lock().map_err(|error| error.to_string())?;
        let mut next = TaskFile::read(&self.path)?;
        match action {
            TaskAction::Add { title } => {
                let created_at = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_err(|error| error.to_string())?
                    .as_millis() as u64;
                next.tasks.push(Task {
                    id: Uuid::new_v4().to_string(),
                    title: clean_title(&title)?,
                    completed: false,
                    created_at,
                });
            }
            TaskAction::Delete { id } => {
                let index = next
                    .tasks
                    .iter()
                    .position(|task| task.id == id)
                    .ok_or("Task no longer exists")?;
                next.tasks.remove(index);
            }
            TaskAction::Toggle { id } => {
                let task = task_by_id(&mut next.tasks, &id)?;
                task.completed = !task.completed;
            }
            TaskAction::Rename { id, title } => {
                task_by_id(&mut next.tasks, &id)?.title = clean_title(&title)?;
            }
        }
        next.write(&self.path)?;
        Ok(next.tasks)
    }
}

fn clean_title(title: &str) -> Result<String, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("A task title is required".into());
    }
    Ok(title.to_owned())
}

fn task_by_id<'a>(tasks: &'a mut [Task], id: &str) -> Result<&'a mut Task, String> {
    tasks
        .iter_mut()
        .find(|task| task.id == id)
        .ok_or_else(|| "Task no longer exists".into())
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TaskAction {
    Add { title: String },
    Delete { id: String },
    Toggle { id: String },
    Rename { id: String, title: String },
}

#[tauri::command]
pub fn load_tasks(store: State<'_, TaskStore>) -> Result<Vec<Task>, String> {
    TaskFile::read(&store.path).map(|data| data.tasks)
}

#[tauri::command]
pub async fn change_task(
    store: State<'_, TaskStore>,
    action: TaskAction,
) -> Result<Vec<Task>, String> {
    let store = TaskStore::new(store.path.clone());
    tauri::async_runtime::spawn_blocking(move || store.change(action))
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tasks_round_trip_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tasks.json");
        let store = TaskStore::new(path.clone());
        assert!(store
            .change(TaskAction::Add { title: "  ".into() })
            .is_err());
        let first = store
            .change(TaskAction::Add {
                title: " First ".into(),
            })
            .unwrap();
        let id = first[0].id.clone();
        assert_eq!(first[0].title, "First");
        store
            .change(TaskAction::Add {
                title: "Second".into(),
            })
            .unwrap();
        store.change(TaskAction::Toggle { id: id.clone() }).unwrap();
        store
            .change(TaskAction::Rename {
                id: id.clone(),
                title: "Renamed".into(),
            })
            .unwrap();
        let saved = TaskFile::read(&path).unwrap();
        assert_eq!(saved.tasks.len(), 2);
        assert_eq!(saved.tasks[0].id, id);
        assert_eq!(saved.tasks[0].title, "Renamed");
        assert!(saved.tasks[0].completed);
        assert_eq!(saved.tasks[0].created_at, first[0].created_at);
        assert_eq!(saved.tasks[1].title, "Second");
        TaskStore::new(path.clone())
            .change(TaskAction::Delete { id })
            .unwrap();
        assert_eq!(TaskFile::read(&path).unwrap().tasks.len(), 1);
    }

    #[test]
    fn damaged_file_is_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tasks.json");
        fs::write(&path, b"bad json").unwrap();
        let store = TaskStore::new(path.clone());
        assert!(store
            .change(TaskAction::Add {
                title: "New task".into()
            })
            .is_err());
        assert_eq!(fs::read(&path).unwrap(), b"bad json");
    }

    #[test]
    fn inaccessible_destination_is_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tasks.json");
        let store = TaskStore::new(path.clone());
        fs::create_dir(&path).unwrap();
        assert!(store
            .change(TaskAction::Add {
                title: "Unsaved".into()
            })
            .is_err());
        assert!(TaskFile {
            version: 1,
            tasks: Vec::new()
        }
        .write(&path)
        .is_err());
        assert!(path.is_dir());
    }

    #[test]
    fn concurrent_instances_preserve_both_additions() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tasks.json");
        std::thread::scope(|scope| {
            for title in ["First", "Second"] {
                let store = TaskStore::new(path.clone());
                scope.spawn(move || {
                    store
                        .change(TaskAction::Add {
                            title: title.into(),
                        })
                        .unwrap()
                });
            }
        });
        assert_eq!(TaskFile::read(&path).unwrap().tasks.len(), 2);
    }
}
