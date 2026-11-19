#[derive(Debug, Clone)]
/// 启动器实体，表示一条可执行程序配置。
pub struct Launcher {
    pub id: i64,
    pub name: String,
    pub path: String,
}

pub trait LauncherBackend: Send + Sync {
    fn list(&self) -> Result<Vec<Launcher>, String>;
    fn save(&self, id: Option<i64>, name: &str, path: &str) -> Result<(), String>;
    fn delete(&self, id: i64) -> Result<(), String>;
    fn pick_file(&self) -> Option<String>;
    fn launch(&self, path: &str) -> Result<(), String>;
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::sync::Arc;

    use super::{Launcher, LauncherBackend};
    use crate::db::Db;
    use crate::platform;
    use crate::resource::text::{self, StartupText};

    pub struct NativeLauncherBackend {
        db: Arc<Db>,
    }

    impl NativeLauncherBackend {
        pub fn new(db: Arc<Db>) -> Self {
            Self { db }
        }
    }

    impl LauncherBackend for NativeLauncherBackend {
        fn list(&self) -> Result<Vec<Launcher>, String> {
            self.db.get_launchers().map_err(|error| error.to_string())
        }

        fn save(&self, id: Option<i64>, name: &str, path: &str) -> Result<(), String> {
            match id {
                Some(id) => self.db.update_launcher(id, name, path),
                None => self.db.add_launcher(name, path).map(|_| ()),
            }
            .map_err(|error| error.to_string())
        }

        fn delete(&self, id: i64) -> Result<(), String> {
            self.db
                .delete_launcher(id)
                .map_err(|error| error.to_string())
        }

        fn pick_file(&self) -> Option<String> {
            rfd::FileDialog::new()
                .set_title(text::text(StartupText::SelectFile))
                .add_filter(text::text(StartupText::FileFilterExecutable), &["exe"])
                .pick_file()
                .map(|path| path.to_string_lossy().into_owned())
        }

        fn launch(&self, path: &str) -> Result<(), String> {
            platform::new_command(path)
                .spawn()
                .map(|_| ())
                .map_err(|error| error.to_string())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use native::NativeLauncherBackend;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{LauncherBackend, NativeLauncherBackend};
    use crate::db::Db;

    #[test]
    fn native_launcher_backend_edits_sqlite_records() {
        let db = Arc::new(Db::in_memory().unwrap());
        let backend = NativeLauncherBackend::new(db.clone());
        backend.save(None, "记事本", "C:\\notepad.exe").unwrap();
        let listed = backend.list().unwrap();
        assert_eq!(listed.len(), 1);
        let id = listed[0].id;

        backend.save(Some(id), "新名称", "D:\\notepad.exe").unwrap();
        let stored = db.get_launchers().unwrap();
        assert_eq!(stored[0].id, id);
        assert_eq!(stored[0].name, "新名称");
        assert_eq!(stored[0].path, "D:\\notepad.exe");

        backend.delete(id).unwrap();
        assert!(backend.list().unwrap().is_empty());
    }
}
