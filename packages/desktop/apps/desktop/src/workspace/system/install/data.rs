//! 仅清理 IMOY 管理的目录。独立客户端的入口只用于判断是否共享。

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use opencode_kit::local_service;
use win_install::{Client, Product};

use super::{check_tree, inside, is_link, same};
use crate::servers::sidecar;

pub(super) struct Data {
    home: PathBuf,
    standard: bool,
    pub targets: Vec<PathBuf>,
    empty: Vec<PathBuf>,
    state: PathBuf,
    cli: PathBuf,
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let items = match fs::read_dir(dir) {
        Ok(items) => items,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("无法检查 {}。{e}", dir.display())),
    };
    items
        .map(|item| item.map(|i| i.path()).map_err(|e| e.to_string()))
        .collect()
}

fn portable_clients(state: &Path, clients: &mut BTreeSet<Client>) -> Result<(), String> {
    let dir = state.join("clients");
    check_tree(&dir, state)?;
    for marker in entries(&dir)? {
        let Some(name) = marker.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        let client = match name.split_once('-') {
            Some(("cli", _)) => Client::Cli,
            Some(("web", _)) => Client::Web,
            _ => continue,
        };
        if !name.ends_with(".path") || is_link(&marker) {
            continue;
        }
        let entry = fs::read_to_string(&marker).map_err(|e| e.to_string())?;
        let path = Path::new(&entry);
        if !path.is_absolute() || path.try_exists().unwrap_or(true) {
            clients.insert(client);
        }
    }
    Ok(())
}

fn shared_reason(clients: BTreeSet<Client>) -> String {
    let names = clients
        .into_iter()
        .map(|client| match client {
            Client::Cli => "CLI",
            Client::Web => "Web 端",
            Client::Desktop => "其他桌面版本",
            Client::Service => "独立的 CLI 或 Web 服务",
        })
        .collect::<Vec<_>>();
    format!(
        "检测到 {}，本次卸载将保留共享数据目录。请先移除其他客户端或停止独立服务，才能清除数据。",
        names.join("、")
    )
}

impl Data {
    pub fn inspect(p: &Product, root: &Path) -> Result<Self, String> {
        let var = |key: &str| std::env::var_os(key);
        let app = crate::dirs::app().ok_or("无法确定桌面数据目录。")?;
        let scratch = var("RUNE_DIRS_ROOT").filter(|d| !d.is_empty()).map(PathBuf::from);
        let home = match &scratch {
            Some(base) => base.join(".imoy"),
            None => local_service::imoy_home(var).ok_or("无法确定数据目录。")?,
        };
        if !home.is_absolute() || inside(root, &home).is_some() || inside(&home, root).is_some() {
            return Err("无法安全分离安装目录和数据目录。".into());
        }
        let state = if scratch.is_some() {
            home.join("state")
        } else {
            local_service::state_dir(var).ok_or("无法确定服务目录。")?
        };
        let config = if scratch.is_some() {
            home.join("config")
        } else {
            local_service::config_dir(var).ok_or("无法确定配置目录。")?
        };
        let base = scratch.clone().unwrap_or_else(|| home.join("desktop"));
        let cli = app.data().join("cli");
        if is_link(&home) || is_link(&base) || is_link(&state) || is_link(&config) {
            return Err("数据目录是链接，本次卸载将保留该目录。".into());
        }
        check_tree(&cli, &base)?;
        let mut clients = win_install::installed_clients(p, root, &home);
        portable_clients(&state, &mut clients)?;
        if !same(&state, &home.join("state")) {
            portable_clients(&home.join("state"), &mut clients)?;
        }
        let owned = win_install::running_under(&cli);
        for file in entries(&state)?.into_iter().chain(entries(&config)?) {
            let Some(name) = file.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if (name == "service.json" || (name.starts_with("service-") && name.ends_with(".json")))
                && let Some(pid) = sidecar::active_service_pid(&file)
                && !owned.contains(&pid)
            {
                clients.insert(Client::Service);
            }
        }
        if !clients.is_empty() {
            return Err(shared_reason(clients));
        }

        let profile = var("IMOY_TEST_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(win_install::profile)
            .ok_or("无法确定用户目录。")?;
        let standard = scratch.is_some() || same(&home, &profile.join(".imoy"));
        let mut targets = Vec::new();
        let mut empty = Vec::new();
        if standard {
            check_tree(&home, scratch.as_deref().unwrap_or(&profile))?;
            let data = home.join("data");
            check_tree(&data, &home)?;
            // 仓库、工作树和临时项目可能有未提交的文件。
            for entry in entries(&data)? {
                let name = entry
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_ascii_lowercase();
                if matches!(name.as_str(), "repos" | "worktree" | "scratch") {
                    empty.push(entry);
                } else {
                    check_tree(&entry, &data)?;
                    targets.push(entry);
                }
            }
            empty.push(data);
            for name in ["config", "cache", "state", "logs", "bin", "tmp"] {
                let dir = home.join(name);
                check_tree(&dir, &home)?;
                targets.push(dir);
            }
            // 默认项目可能包含用户文件，只在空目录时移除。
            let project = home.join("project");
            if !is_link(&project) {
                empty.push(project);
            }
        }
        if scratch.is_none() {
            check_tree(&base, &home)?;
        }
        for dir in [app.config(), app.data(), app.cache(), app.state(), app.logs()] {
            check_tree(dir, &base)?;
            targets.push(dir.to_owned());
            if let Some(parent) = dir.parent() {
                empty.push(parent.to_owned());
            }
        }
        if let Some(engine) = crate::dirs::engine() {
            let dir = browser_pane::profile::profile_dir_for(engine.state(), &root.join(win_install::EXE));
            check_tree(&dir, &base)?;
            targets.push(dir);
            empty.insert(0, engine.state().to_owned());
        }
        if scratch.is_none() {
            empty.push(base);
        }
        if standard {
            empty.push(home.clone());
        }
        let home = if standard { home } else { home.join("desktop") };
        Ok(Self {
            home,
            standard,
            targets,
            empty,
            state,
            cli,
        })
    }

    pub fn description(&self) -> String {
        let detail = if self.standard {
            "勾选后将永久删除本地会话、配置、草稿和缓存，保留项目文件和外部自定义目录。"
        } else {
            "当前使用自定义数据目录。勾选后只清理此桌面版本的配置、草稿和缓存，保留共享数据。"
        };
        format!("默认保留数据。{detail}\n\n{}", self.home.display())
    }

    pub fn stop_service(&self) -> Result<(), String> {
        let file = self
            .state
            .join(local_service::registration_filename(|k| std::env::var_os(k)));
        sidecar::stop_bundled_service(&file, &self.cli)?;
        if !win_install::running_under(&self.cli).is_empty() {
            return Err("请先退出仍在运行的 IMOY 终端，再重试。".into());
        }
        Ok(())
    }

    pub fn remove(&self, log: impl Fn(&str)) -> Result<(), String> {
        for path in &self.targets {
            let removed = !is_link(path)
                && if path.is_file() {
                    fs::remove_file(path).is_ok()
                } else {
                    win_install::remove_dir(path)
                };
            if !removed {
                return Err(format!("无法清理 {}。请检查文件是否仍在使用。", path.display()));
            }
            log(&format!("清理了 {}", path.display()));
        }
        for dir in &self.empty {
            if !is_link(dir) {
                fs::remove_dir(dir).ok();
            }
        }
        Ok(())
    }
}
