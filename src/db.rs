use rusqlite::{params, Connection, Result};
use std::sync::Mutex;

#[derive(Debug, Clone)]
/// 启动器实体，表示一条可执行程序配置。
pub struct Launcher {
    pub id: i64,
    pub name: String,
    pub path: String,
}

/// SQLite 数据访问层，负责启动器配置的持久化。
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// 创建数据库连接并初始化启动器表。
    ///
    /// 入参：
    /// - 无。
    ///
    /// 出参：
    /// - `Result<Self>`: 成功返回数据库访问实例，失败返回数据库错误。
    pub fn new() -> Result<Self> {
        let conn = Connection::open("data.db")?;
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
        Ok(Self { conn: Mutex::new(conn) })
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

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = stmt.query_map(params![key], |row| row.get::<_, String>(0))?;
        match rows.next() {
            Some(row) => Ok(Some(row?)),
            None => Ok(None),
        }
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO settings (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }
}
