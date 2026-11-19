use std::sync::Mutex;

use crate::launcher::{Launcher, LauncherBackend};

#[derive(Default)]
pub struct DemoLauncherBackend(Mutex<Vec<Launcher>>);

impl DemoLauncherBackend {
    pub fn set_populated(&self, populated: bool) {
        let mut launchers = self.0.lock().unwrap();
        launchers.clear();
        if populated {
            launchers.push(Launcher {
                id: 1,
                name: "记事本".into(),
                path: "C:\\Windows\\notepad.exe".into(),
            });
        }
    }
}

impl LauncherBackend for DemoLauncherBackend {
    fn list(&self) -> Result<Vec<Launcher>, String> {
        Ok(self.0.lock().unwrap().clone())
    }

    fn save(&self, id: Option<i64>, name: &str, path: &str) -> Result<(), String> {
        let mut launchers = self.0.lock().unwrap();
        if let Some(id) = id {
            let launcher = launchers
                .iter_mut()
                .find(|item| item.id == id)
                .ok_or("演示启动器已移除")?;
            launcher.name = name.into();
            launcher.path = path.into();
        } else {
            let id = launchers.iter().map(|item| item.id).max().unwrap_or(0) + 1;
            launchers.push(Launcher {
                id,
                name: name.into(),
                path: path.into(),
            });
        }
        Ok(())
    }

    fn delete(&self, id: i64) -> Result<(), String> {
        self.0.lock().unwrap().retain(|item| item.id != id);
        Ok(())
    }

    fn pick_file(&self) -> Option<String> {
        Some("E:\\tools\\demo\\demo-tool.exe".into())
    }

    fn launch(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}
