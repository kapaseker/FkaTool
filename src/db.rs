use anyhow::Context;
use rusqlite::{Connection, Result, params};
use std::path::PathBuf;
use std::sync::Mutex;

pub use crate::launcher::Launcher;
pub use crate::repository::Repo;

/// SQLite 数据访问层，负责启动器配置的持久化。
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// 创建数据库连接并初始化表，数据存放在 `%LOCALAPPDATA%\FkaTool\data.db`。
    ///
    /// 入参：
    /// - 无。
    ///
    /// 出参：
    /// - `anyhow::Result<Self>`: 成功返回数据库访问实例，失败返回目录创建或数据库错误。
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self::from_connection(Connection::open(data_path()?)?)?)
    }

    /// 测试专用：内存数据库，避免在仓库目录落 `data.db`。
    #[cfg(test)]
    pub fn in_memory() -> Result<Self> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(conn: Connection) -> Result<Self> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS launchers (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                path TEXT NOT NULL
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            )",
            [],
        )?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS repos (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                path TEXT NOT NULL
            )",
            [],
        )?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// 查询所有启动器配置。
    ///
    /// 入参：
    /// - 无。
    ///
    /// 出参：
    /// - `Result<Vec<Launcher>>`: 成功返回启动器列表，失败返回查询错误。
    pub fn get_launchers(&self) -> Result<Vec<Launcher>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, name, path FROM launchers")?;
        let launcher_iter = stmt.query_map([], |row| {
            Ok(Launcher {
                id: row.get(0)?,
                name: row.get(1)?,
                path: row.get(2)?,
            })
        })?;

        let mut launchers = Vec::new();
        for launcher in launcher_iter {
            launchers.push(launcher?);
        }
        Ok(launchers)
    }

    /// 新增一个启动器并返回其数据库 ID。
    ///
    /// 入参：
    /// - `name`: 启动器显示名称。
    /// - `path`: 可执行文件路径。
    ///
    /// 出参：
    /// - `Result<i64>`: 成功返回新插入记录的 ID，失败返回写入错误。
    pub fn add_launcher(&self, name: &str, path: &str) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO launchers (name, path) VALUES (?1, ?2)",
            params![name, path],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// 按 ID 更新启动器的名称与路径。
    ///
    /// 入参：
    /// - `id`: 目标启动器 ID。
    /// - `name`: 新的启动器名称。
    /// - `path`: 新的可执行文件路径。
    ///
    /// 出参：
    /// - `Result<()>`: 成功返回空值，失败返回更新错误。
    pub fn update_launcher(&self, id: i64, name: &str, path: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE launchers SET name = ?1, path = ?2 WHERE id = ?3",
            params![name, path, id],
        )?;
        Ok(())
    }

    /// 按 ID 删除启动器配置。
    ///
    /// 入参：
    /// - `id`: 目标启动器 ID。
    ///
    /// 出参：
    /// - `Result<()>`: 成功返回空值，失败返回删除错误。
    pub fn delete_launcher(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM launchers WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_repos(&self) -> Result<Vec<Repo>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT id, name, path FROM repos")?;
        let repo_iter = stmt.query_map([], |row| {
            Ok(Repo {
                id: row.get(0)?,
                name: row.get(1)?,
                path: row.get(2)?,
            })
        })?;

        let mut repos = Vec::new();
        for repo in repo_iter {
            repos.push(repo?);
        }
        Ok(repos)
    }

    pub fn add_repo(&self, name: &str, path: &str) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO repos (name, path) VALUES (?1, ?2)",
            params![name, path],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn delete_repo(&self, id: i64) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM repos WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn update_repo(&self, id: i64, name: &str, path: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "UPDATE repos SET name = ?1, path = ?2 WHERE id = ?3",
            params![name, path, id],
        )?;
        Ok(())
    }

    /// 根据键名查询设置项的值。
    ///
    /// 入参：
    /// - `key`: 设置项键名。
    ///
    /// 出参：
    /// - `Result<Option<String>>`: 成功返回设置值（不存在则为 `None`），失败返回查询错误。
    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = stmt.query_map(params![key], |row| row.get::<_, String>(0))?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    /// 写入或更新设置项（存在则覆盖）。
    ///
    /// 入参：
    /// - `key`: 设置项键名。
    /// - `value`: 设置项值。
    ///
    /// 出参：
    /// - `Result<()>`: 成功返回空值，失败返回写入错误。
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_wifi_addresses(&self) -> Result<Vec<String>> {
        match self.get_setting("wifi_adb_history")? {
            Some(val) => Ok(val
                .split('\n')
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect()),
            None => Ok(vec![]),
        }
    }

    /// 保存 WiFi ADB 地址（已存在则不重复添加）。
    ///
    /// 入参：
    /// - `addr`: 待保存的连接地址。
    ///
    /// 出参：
    /// - `Result<()>`: 成功返回空值，失败返回写入错误。
    pub fn save_wifi_address(&self, addr: &str) -> Result<()> {
        let mut addrs = self.get_wifi_addresses()?;
        if !addrs.iter().any(|a| a == addr) {
            addrs.push(addr.to_string());
            let val = addrs.join("\n");
            self.set_setting("wifi_adb_history", &val)?;
        }
        Ok(())
    }
    pub fn delete_wifi_address(&self, addr: &str) -> Result<()> {
        let mut addresses = self.get_wifi_addresses()?;
        addresses.retain(|entry| entry != addr);
        self.set_setting("wifi_adb_history", &addresses.join("\n"))
    }
}

#[cfg(test)]
#[test]
fn delete_wifi_address_matches_the_whole_endpoint() {
    let db = Db::in_memory().unwrap();
    for address in ["10.0.0.1:5555", "10.0.0.1:5556", "10.0.0.2:5555"] {
        db.save_wifi_address(address).unwrap();
    }
    db.delete_wifi_address("10.0.0.1:5556").unwrap();
    assert_eq!(db.get_wifi_addresses().unwrap(), ["10.0.0.1:5555", "10.0.0.2:5555"]);
}

/// 解析用户数据库路径为 `%LOCALAPPDATA%\FkaTool\data.db`，并确保目录存在。
fn data_path() -> anyhow::Result<PathBuf> {
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .context("环境变量 LOCALAPPDATA 不可用")?
        .join("FkaTool");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("data.db"))
}
