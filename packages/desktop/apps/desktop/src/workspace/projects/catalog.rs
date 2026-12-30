//! 本机项目由默认目录和用户明确添加的目录组成。引擎的工作目录记录只用于解析会话。

use opencode_feature_projects::{folder_name, synthetic_project_id};
use opencode_kit::model::{LocationInfo, Project};
use opencode_kit::path::{self, same_directory, same_directory_key};
use opencode_kit::servers::ServerKey;
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;

use crate::{App, servers::runtime, storage};
use super::home::GLOBAL;

const ADDED: &str = "addedProjectDirectories";

#[cfg(not(target_arch = "wasm32"))]
fn local_dir() -> Option<&'static str> {
    static DIR: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let root = std::env::var_os("RUNE_DIRS_ROOT")
            .filter(|v| !v.is_empty())
            .map(|root| std::path::PathBuf::from(root).join(".imoy"))
            .or_else(|| opencode_kit::local_service::imoy_home(|k| std::env::var_os(k)))?;
        std::path::absolute(root.join("project")).ok()?.into_os_string().into_string().ok()
    }).as_deref()
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn default_directory(server: &ServerKey) -> Option<&'static str> {
    if runtime::is_local_sidecar(server) { local_dir() } else { None }
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn default_directory(_server: &ServerKey) -> Option<&'static str> {
    None
}

pub(crate) fn local_default(s: &App) -> Option<&'static str> {
    if s.live() { default_directory(runtime::active(s)) } else { None }
}

pub(crate) fn is_default(server: &ServerKey, dir: &str) -> bool {
    default_directory(server).is_some_and(|d| same_directory(d, dir))
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn prepare(
    server: &opencode_kit::client::Server,
    projects: &mut Vec<opencode_kit::project::WireProject>,
) -> Result<(), String> {
    if !server.is_local() || server.project_scope() != ServerKey::SIDECAR || !crate::attended() {
        return Ok(());
    }
    let Some(dir) = local_dir() else { return Ok(()) };
    std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
    if projects.iter().any(|p| same_directory(p.directory(), dir)) {
        return Ok(());
    }
    let location = server.resolve_location(dir).await.map_err(|e| e.to_string())?;
    if same_directory(&location.canonical, dir) {
        *projects = server.get_json_with("/api/project", opencode_kit::project::parse_projects_wire_bytes)
            .await.map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn name_default(project: &mut Project) {
    if opencode_kit::project::project_meta(&project.id).name.is_empty() {
        project.name = opencode_i18n::t!("desktop.onboarding.defaultProject").to_owned();
    }
}

pub(crate) fn refresh_default_name(s: &mut App) {
    let Some(dir) = local_default(s) else { return };
    if let Some(idx) = s.projects.iter().position(|p| same_directory(&p.directory, dir))
        && s.projects[idx].name != opencode_i18n::t!("desktop.onboarding.defaultProject")
    {
        name_default(&mut s.projects[idx]);
    }
}

/// 只登记用户成功打开的目录。同一仓库的子目录需要独立的本地标识。
pub(super) fn register(s: &App, location: &mut LocationInfo, projects: &[Project]) {
    let Some(default) = local_default(s) else { return };
    let dir = if location.directory.is_empty() { &location.project_directory } else { &location.directory };
    if dir.is_empty() || !s.persists() {
        return;
    }
    let dir = dir.clone();
    if !projects.iter().any(|p| p.id == location.project_id && same_directory(&p.directory, &dir)) {
        location.project_id = synthetic_project_id(&same_directory_key(&dir));
        location.canonical.clone_from(&dir);
        location.project_directory.clone_from(&dir);
    }
    if same_directory(&dir, default) {
        return;
    }
    storage::update(GLOBAL, "server", |state| {
        let added = state.entry(ADDED).or_insert_with(|| Value::Object(Default::default()));
        if let Some(dirs) = added.as_object_mut() {
            dirs.retain(|_, v| !v.as_str().is_some_and(|d| same_directory(d, &dir)));
            dirs.insert(location.project_id.clone(), Value::String(dir));
        }
    });
}

pub(crate) type ProjectAliases = FxHashMap<String, String>;

pub(crate) fn filter(s: &App, projects: &mut Vec<Project>) -> ProjectAliases {
    let mut aliases = ProjectAliases::default();
    let Some(default) = local_default(s) else { return aliases };
    let state = storage::json(GLOBAL, "server").unwrap_or_default();
    let mut wanted = FxHashMap::default();
    let added = state.get(ADDED).and_then(Value::as_object);
    if let Some(dirs) = added {
        for (id, path) in dirs {
            if let Some(dir) = path.as_str().filter(|d| !d.is_empty()) {
                wanted.insert(same_directory_key(dir), (Some(id), dir));
            }
        }
    }
    wanted.insert(same_directory_key(default), (None, default));
    projects.retain_mut(|p| {
        let Some((id, _)) = wanted.remove(&same_directory_key(&p.directory)) else { return false };
        if let Some(old) = id.filter(|old| old.as_str() != p.id) {
            // 多个本地目录共用仓库 ID 时，保持目录各自独立。
            if added.is_some_and(|dirs| dirs.contains_key(&p.id)) {
                p.id = synthetic_project_id(&same_directory_key(&p.directory));
            }
            if old != &p.id {
                aliases.insert(old.clone(), p.id.clone());
            }
        }
        if id.is_none() {
            name_default(p);
        }
        true
    });
    // 缓存尚未更新或引擎只返回了上级 Git 仓库时，保留用户选定的目录。
    for (key, (id, dir)) in wanted {
        let mut project = Project {
            id: id.cloned().unwrap_or_else(|| synthetic_project_id(&key)),
            directory: dir.to_owned(),
            name: folder_name(dir),
            active: 0,
            icon: Default::default(),
        };
        if id.is_none() {
            name_default(&mut project);
        }
        projects.push(project);
    }
    aliases
}

fn save_aliases(aliases: ProjectAliases) {
    storage::update(GLOBAL, "server", |state| {
        let Some(dirs) = state.get_mut(ADDED).and_then(Value::as_object_mut) else { return };
        for (old, next) in aliases {
            if !dirs.contains_key(&next) && let Some(dir) = dirs.remove(&old) {
                dirs.insert(next, dir);
            }
        }
    });
}

pub(crate) fn accept_update(s: &App, project: &mut Project) -> bool {
    let Some(default) = local_default(s) else { return true };
    if !s.project(&project.id).is_some_and(|p| same_directory(&p.directory, &project.directory)) {
        return false;
    }
    if same_directory(&project.directory, default) {
        name_default(project);
    }
    true
}

pub(crate) fn restore_membership(s: &mut App, live: bool, aliases: ProjectAliases) {
    let Some(default) = local_default(s) else { return };
    let projects = &*s.projects;
    let state = &mut s.project_state;
    let before = (state.used.len(), state.closed.len());
    // 先按已登记目录迁移 ID，再按关闭状态去重，避免重新显示已关闭的项目。
    if !aliases.is_empty() {
        for id in state.used.iter_mut().chain(state.closed.iter_mut()) {
            if let Some(next) = aliases.get(id) {
                id.clone_from(next);
            }
        }
    }
    let mut visible: FxHashSet<&str> = projects.iter().map(|p| p.id.as_str()).collect();
    let permanent = projects.iter().find(|p| same_directory(&p.directory, default)).map(|p| p.id.as_str());
    state.closed.retain(|id| Some(id.as_str()) != permanent && visible.remove(id.as_str()));
    state.used.retain(|id| visible.remove(id.as_str()));
    let changed = !aliases.is_empty() || !visible.is_empty() || before != (state.used.len(), state.closed.len());
    state.used.extend(projects.iter().filter(|p| visible.contains(p.id.as_str())).map(|p| p.id.clone()));
    if live && changed && s.persists() && !storage::seed_deferred() {
        opencode_feature_projects::save_used_projects(s);
        if !aliases.is_empty() {
            save_aliases(aliases);
        }
    }
}

pub(super) fn restore_draft_directories(s: &mut App) {
    let server = runtime::active(s);
    let Some(default) = default_directory(server) else { return };
    if crate::arg("--directory").is_some() {
        return;
    }
    let orphan = |dir: &str| !path::is_scratch(dir) && s.project_at(dir).is_none();
    let reset_default = orphan(&s.default_dir);
    let stale: Vec<_> = s.tabs.iter().enumerate().filter_map(|(idx, tab)| {
        (tab.is_draft() && tab.server == *server && orphan(&tab.directory)).then_some(idx)
    }).collect();
    if reset_default {
        *s.default_dir = default.to_owned();
    }
    if !stale.is_empty() {
        for idx in stale {
            s.tabs[idx].directory = default.to_owned();
        }
        s.save_tabs();
    }
}
