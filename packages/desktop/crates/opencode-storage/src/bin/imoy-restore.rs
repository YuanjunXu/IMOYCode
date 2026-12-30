//! 手动合并已经使用过的正式版。默认只预览，退出桌面后加 --apply 写入。

#[cfg(not(windows))]
fn main() {
    eprintln!("仅适用于 Windows 桌面安装包。");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::fs::{self, File};
    use std::path::Path;

    use opencode_storage::native::{boot_record, seed::local};
    use rusqlite::{Connection, OpenFlags, TransactionBehavior};

    let mut apply = false;
    let mut prefer_old_settings = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--apply" => apply = true,
            "--prefer-local-settings" => prefer_old_settings = true,
            _ => return Err("用法 imoy-restore [--prefer-local-settings] [--apply]".into()),
        }
    }
    if std::env::var_os("RUNE_DIRS_ROOT").is_some_and(|root| !root.is_empty()) {
        return Err("隔离运行不使用本地安装包或正式版的用户目录。".into());
    }
    let home = opencode_kit::local_service::imoy_home(|k| std::env::var_os(k)).ok_or("无法确定 IMOY 数据目录")?;
    let base = home.join("desktop").join("data");
    let source = base.join("imoy-desktop");
    let dest = base.join("imoy-desktop.stable");
    let scratch = std::env::temp_dir();
    let load = |dir: &Path| local::read_profile(&dir.join("imoy.sqlite"), &scratch);
    // The app takes an exclusive lock on byte zero for the lifetime of the profile.
    let lock = |dir: &Path| -> Result<File, Box<dyn std::error::Error>> {
        let file = File::open(dir.join("imoy.sqlite-boot"))?;
        file.try_lock().map_err(|_| "请完全退出本地版和正式版（包括托盘）后重试。")?;
        Ok(file)
    };
    let _locks = if apply { Some((lock(&source)?, lock(&dest)?)) } else { None };
    let current = load(&dest)?;
    let changes = local::changes(load(&source)?, &current, prefer_old_settings);
    if changes.is_empty() {
        println!("没有需要合并的记录。");
        return Ok(());
    }
    println!("将合并 {} 项桌面状态到 {}", changes.len(), dest.display());
    println!("偏好设置冲突时保留{}的值。", if prefer_old_settings { "本地版" } else { "正式版" });
    for key in changes.keys() {
        let count = |row: &serde_json::Value| match key.as_str() {
            "server" => row["addedProjectDirectories"].as_object().map(|dirs| dirs.len()),
            "rune.model-selection" => row.as_object().map(|choices| choices.len()),
            "navigation.pins" => row["items"].as_array().map(Vec::len),
            _ => None,
        };
        if let Some(after) = count(&changes[key]) {
            println!("  {key}  {} → {after}", current.get(key).and_then(count).unwrap_or(0));
        } else {
            println!("  {key}");
        }
    }
    if !apply {
        println!("仅预览。退出桌面后加 --apply 写入，写入前会备份正式版数据库。");
        return Ok(());
    }

    let path = dest.join("imoy.sqlite");
    let mut conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if tx.query_row("PRAGMA quick_check(1)", [], |row| row.get::<_, String>(0))? != "ok" {
        return Err("正式版数据库未通过完整性检查，已取消合并。".into());
    }
    if local::read_rows(&tx)? != current {
        return Err("正式版数据库已变化，请重新预览。".into());
    }
    // Copy the original pages, including the draft journal. SQLite will recover the WAL on open.
    let now: i64 = tx.query_row("SELECT CAST(unixepoch('subsec') * 1000 AS INTEGER)", [], |r| r.get(0))?;
    let backup = dest.join(format!("before-import-{now}"));
    fs::create_dir(&backup)?;
    fs::copy(&path, backup.join("imoy.sqlite"))?;
    let wal = dest.join("imoy.sqlite-wal");
    if wal.try_exists()? && wal.metadata()?.len() > 0 {
        fs::copy(wal, backup.join("imoy.sqlite-wal"))?;
    }
    if load(&backup)? != current {
        return Err("备份校验失败，已取消合并。".into());
    }
    println!("正式版备份保存在 {}", backup.display());
    for (key, value) in changes {
        tx.execute(
            "INSERT INTO state(name, key, value, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(name, key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            (local::GLOBAL, key, value.to_string(), now),
        )?;
    }
    // Keep the draft journal owner in the old boot record. The app rebuilds it on next launch.
    boot_record::unstamp(&tx)?;
    tx.commit()?;
    println!("合并完成，可以启动正式版。");
    Ok(())
}
