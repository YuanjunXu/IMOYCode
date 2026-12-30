//! 旧版 Windows 本地安装包与正式版共用本地服务，但各自有独立的桌面数据库。
//! 只迁移本地项目和偏好。窗口、草稿、发送队列、远程连接、授权和更新状态留在原渠道。

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use opencode_kit::servers::ServerKey;
use rusqlite::Connection;
use serde_json::Value;

use super::merge::fill_objects;
use super::snapshot::{self, SnapshotErr};
use super::{Collected, GLOBAL_BUDGET_BYTES, MAX_WINDOW_VALUE_BYTES, SeedBundle, SeedFailure};
use crate::native::schema;

pub const GLOBAL: &str = "opencode.global.dat";
pub type Rows = BTreeMap<String, Value>;

pub(super) fn collect(db: &Path, scratch: &Path) -> Collected {
    match snapshot_rows(db, scratch) {
        Ok(None) => Collected::NoSource,
        Err(why) => Collected::Failed(why),
        Ok(Some(mut rows)) => {
            retain_local(&mut rows);
            let global_rows =
                rows.into_iter().map(|(key, value)| (GLOBAL.to_owned(), key, value.to_string())).collect();
            Collected::Bundle {
                dir: db.parent().unwrap_or(db).to_owned(),
                bundle: Box::new(SeedBundle { global_rows, ..Default::default() }),
            }
        }
    }
}

/// The recovery tool previews the same snapshot as first launch, even with committed WAL frames.
pub fn read_profile(db: &Path, scratch: &Path) -> Result<Rows, String> {
    match snapshot_rows(db, scratch) {
        Ok(Some(rows)) => Ok(rows),
        Ok(None) => Err(format!("找不到数据库 {}", db.display())),
        Err(SeedFailure::Transient(e) | SeedFailure::Invalid(e)) => Err(e),
    }
}

fn snapshot_rows(db: &Path, scratch: &Path) -> Result<Option<Rows>, SeedFailure> {
    #[cfg(windows)]
    check_files(db).map_err(SeedFailure::Invalid)?;
    if let Some(snap) = snapshot::open_quiet(db.to_owned())
        && let Some(conn) = snap.conn_opt()
    {
        let rows = read_rows(conn);
        if snap.held() {
            return rows.map(Some).map_err(SeedFailure::Invalid);
        }
    }
    let snap = match snapshot::open_file(db, scratch) {
        Ok(snap) => snap,
        Err(SnapshotErr::NotFound) => return Ok(None),
        Err(SnapshotErr::Failed(why)) => return Err(*why),
    };
    snap.conn_opt().map(read_rows).transpose().map_err(SeedFailure::Invalid)
}

/// A channel directory or SQLite sidecar may be a Windows junction or link to a different profile.
#[cfg(windows)]
fn check_files(db: &Path) -> Result<(), String> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

    let check = |path: &Path| match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 => {
            Err(format!("跳过链接路径 {}", path.display()))
        }
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    };
    if let Some(dir) = db.parent() {
        check(dir)?;
    }
    for suffix in ["", "-wal", "-shm", "-journal", "-boot"] {
        check(&snapshot::sidecar(db, suffix))?;
    }
    Ok(())
}

/// Never read the rest of the global namespace (in particular, launch and connection caches).
pub fn read_rows(conn: &Connection) -> Result<Rows, String> {
    let version = schema::user_version(conn).map_err(|e| e.to_string())? >> schema::FLAG_BITS;
    if !(schema::BASE_SCHEMA..=schema::SCHEMA_VERSION).contains(&version) {
        return Err(format!("不支持的桌面数据库版本 {version}"));
    }
    let mut stmt = conn
        .prepare(
            "SELECT key, CASE WHEN length(CAST(value AS BLOB)) <= ?2 THEN value END
         FROM state WHERE name = ?1 AND key IN (
            'server', 'navigation.pins', 'settings.v3', 'rune.settings', 'language', 'zoom',
            'rune.model-selection', 'model', 'model.presets', 'settings-v2.models.providers')",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params![GLOBAL, MAX_WINDOW_VALUE_BYTES as i64], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| e.to_string())?;
    let mut result = Rows::new();
    let mut budget = GLOBAL_BUDGET_BYTES;
    for row in rows {
        let (key, text) = row.map_err(|e| e.to_string())?;
        budget = budget.checked_sub(text.len()).ok_or("桌面偏好数据过大")?;
        let value = serde_json::from_str::<Value>(&text).map_err(|e| format!("{key}: {e}"))?;
        let valid =
            if key == "zoom" { value.as_f64().is_some_and(|z| (0.25..=4.0).contains(&z)) } else { value.is_object() };
        if !valid {
            return Err(format!("无法识别的桌面偏好格式 {key}"));
        }
        result.insert(key, value);
    }
    Ok(result)
}

/// The `server` row also stores remote hosts. Only local project visibility and order transfer.
fn retain_local(rows: &mut Rows) {
    if let Some(server) = rows.get_mut("server").and_then(Value::as_object_mut) {
        server.retain(|key, value| match key.as_str() {
            "addedProjectDirectories" => value.is_object(),
            "usedProjectIDs" | "closedProjectIDs" => {
                let Some(scopes) = value.as_object_mut() else { return false };
                scopes.retain(|scope, ids| scope == "local" && ids.is_array());
                !scopes.is_empty()
            }
            _ => false,
        });
    }
    if let Some(items) =
        rows.get_mut("navigation.pins").and_then(|pins| pins.get_mut("items")).and_then(Value::as_array_mut)
    {
        let local = |pin: &Value| pin["server"] == ServerKey::SIDECAR && pin["sessionId"].is_string();
        items.retain_mut(|item| match item["type"].as_str() {
            Some("session") => local(item),
            Some("group") => {
                let Some(sessions) = item.get_mut("sessions").and_then(Value::as_array_mut) else { return false };
                sessions.retain(local);
                !sessions.is_empty()
            }
            _ => false,
        });
    }
    for key in ["settings.v3", "rune.settings"] {
        if let Some(settings) = rows.get_mut(key).and_then(Value::as_object_mut) {
            settings.remove("permissions");
        }
    }
}

/// 已经启动过的正式版只允许显式恢复。保留现有顺序、关闭的项目和每个会话的新选择。
pub fn changes(mut old: Rows, current: &Rows, prefer_old_settings: bool) -> Rows {
    retain_local(&mut old);
    old.retain(|key, incoming| {
        let Some(existing) = current.get(key) else { return true };
        let mut merged = existing.clone();
        if prefer_old_settings
            && matches!(
                key.as_str(),
                "settings.v3" | "rune.settings" | "language" | "zoom" | "settings-v2.models.providers" | "model"
            )
        {
            std::mem::swap(incoming, &mut merged);
        }
        match key.as_str() {
            "server" => merge_projects(&mut merged, incoming.take()),
            "navigation.pins" => merge_pins(&mut merged, incoming.take()),
            "rune.model-selection" => merge_choices(&mut merged, incoming.take()),
            "model" | "model.presets" => merge_models(&mut merged, incoming.take()),
            _ => fill_objects(&mut merged, incoming.take()),
        }
        *incoming = merged;
        incoming != existing
    });
    old
}

fn merge_projects(current: &mut Value, mut old: Value) {
    let fields = ["usedProjectIDs", "closedProjectIDs"];
    let mut known: HashSet<String> = fields
        .iter()
        .filter_map(|field| current[*field]["local"].as_array())
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    for field in fields {
        if let Some(ids) = old.get_mut(field).and_then(|v| v.get_mut("local")).and_then(Value::as_array_mut) {
            ids.retain(|id| id.as_str().is_some_and(|id| known.insert(id.to_owned())));
            if let Some(dest) = current.get_mut(field).and_then(|v| v.get_mut("local")).and_then(Value::as_array_mut) {
                dest.append(ids);
            }
        }
    }
    fill_objects(current, old);
}

fn merge_choices(current: &mut Value, old: Value) {
    let (Some(to), Value::Object(from)) = (current.as_object_mut(), old) else { return };
    let mut choices: Vec<_> = from.into_iter().filter(|(id, _)| !to.contains_key(id)).collect();
    choices.sort_by_key(|(_, entry)| std::cmp::Reverse(entry["at"].as_i64().unwrap_or(0)));
    // Same per-profile bound as session/composer/pickers/saved.rs.
    to.extend(choices.into_iter().take(64usize.saturating_sub(to.len())));
}

fn merge_models(current: &mut Value, mut other: Value) {
    for key in ["recent", "favorite", "user", "items"] {
        let Some(to) = current.get_mut(key).and_then(Value::as_array_mut) else { continue };
        let Some(from) = other.get_mut(key).and_then(Value::as_array_mut) else { continue };
        let mut seen = HashSet::new();
        let mut unique = |model: &Value| {
            let identity = if key == "items" {
                // Presets for the same model can differ in effort and speed.
                model.clone()
            } else {
                serde_json::json!([model["providerID"], model["modelID"]])
            };
            seen.insert(identity)
        };
        for model in to.iter() {
            unique(model);
        }
        to.extend(from.drain(..).filter(unique));
        if key == "recent" {
            to.truncate(5);
        }
    }
    fill_objects(current, other);
}

fn merge_pins(current: &mut Value, mut old: Value) {
    let mut seen = HashSet::new();
    let mut remember = |pin: &Value| {
        pin["server"] == ServerKey::SIDECAR && pin["sessionId"].as_str().is_some_and(|id| seen.insert(id.to_owned()))
    };
    if let (Some(to), Some(from)) =
        (current.get_mut("items").and_then(Value::as_array_mut), old.get_mut("items").and_then(Value::as_array_mut))
    {
        for item in to.iter() {
            remember(item);
            for pin in item["sessions"].as_array().into_iter().flatten() {
                remember(pin);
            }
        }
        for mut item in from.drain(..) {
            if item["type"] == "session" {
                if remember(&item) {
                    to.push(item);
                }
                continue;
            }
            let group = to.iter_mut().find(|g| g["type"] == "group" && g["id"] == item["id"]);
            let Some(pins) = item.get_mut("sessions").and_then(Value::as_array_mut) else { continue };
            pins.retain(&mut remember);
            if pins.is_empty() {
                continue;
            }
            if let Some(group) = group {
                if let Some(dest) = group["sessions"].as_array_mut() {
                    dest.append(pins);
                }
            } else {
                to.push(item);
            }
        }
    }
    fill_objects(current, old);
}
