//! Windows 安装项与命令入口。桌面自带的 CLI 不算独立客户端。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rune_update::win_install::{UNINSTALL_KEY, same_path};
use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

use crate::Product;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Client {
    Cli,
    Web,
    Desktop,
    Service,
}

fn registered(p: &Product, clients: &mut BTreeSet<Client>) {
    for hive in [CURRENT_USER, LOCAL_MACHINE] {
        for key in [
            UNINSTALL_KEY,
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ] {
            let Ok(base) = hive.open(key) else { continue };
            let Ok(ids) = base.keys() else { continue };
            for id in ids {
                if id.eq_ignore_ascii_case(p.id()) {
                    continue;
                }
                let Ok(app) = base.open(&id) else { continue };
                let id = id.to_ascii_lowercase();
                let name = app.get_string("DisplayName").unwrap_or_default().to_ascii_lowercase();
                if super::in_imoy_family(&id) {
                    clients.insert(Client::Desktop);
                } else if id.starts_with("com.imoy.cli")
                    || id == "imoy-cli"
                    || name.starts_with("imoy cli")
                    || name == "imoy-cli"
                {
                    clients.insert(Client::Cli);
                } else if id.starts_with("com.imoy.web")
                    || id == "imoy-web"
                    || name.starts_with("imoy web")
                    || name == "imoy-web"
                    || (name == "imoy"
                        && app
                            .get_string("UninstallString")
                            .is_ok_and(|s| s.contains("--uninstall-app-id")))
                {
                    clients.insert(Client::Web);
                }
            }
        }
    }
}

fn has_command(dir: &Path, names: &[&str]) -> bool {
    names.iter().any(|name| {
        ["exe", "cmd", "bat", "ps1", ""]
            .iter()
            .any(|ext| dir.join(name).with_extension(ext).is_file())
    })
}

pub fn installed_clients(p: &Product, root: &Path, home: &Path) -> BTreeSet<Client> {
    let mut clients = BTreeSet::new();
    registered(p, &mut clients);
    let mut dirs = vec![home.join("bin"), home.join("cli")];
    let mut web = vec![home.join("web")];
    if let Some(roaming) = super::roaming_app_data() {
        dirs.push(roaming.join("npm"));
    }
    if let Some(profile) = super::profile() {
        dirs.push(profile.join(r".bun\bin"));
        dirs.push(profile.join(r".local\bin"));
    }
    if let Some(local) = super::local_app_data() {
        dirs.push(local.join("pnpm"));
        dirs.push(local.join(r"Microsoft\WinGet\Links"));
        dirs.push(local.join(r"Microsoft\WindowsApps"));
        dirs.push(local.join(r"Programs\IMOY CLI"));
        web.push(local.join(r"Programs\IMOY Web"));
    }
    if let Some(path) = std::env::var_os("IMOY_WEB_DIR").filter(|d| !d.is_empty()) {
        web.push(PathBuf::from(path));
    }
    if web.iter().any(|dir| dir.join("index.html").is_file()) {
        clients.insert(Client::Web);
    }
    dirs.extend(web);
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path).filter(|d| d.is_absolute()));
    }
    let install = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    for dir in dirs {
        if same_path(&dir, root) {
            continue;
        }
        let cli = has_command(&dir, &["imoy", "imoy-cli"]);
        let web = has_command(&dir, &["imoy-web"]);
        if !(cli || web) || dir.canonicalize().is_ok_and(|d| same_path(&d, &install)) {
            continue;
        }
        if cli {
            clients.insert(Client::Cli);
        }
        if web {
            clients.insert(Client::Web);
        }
    }
    clients
}
