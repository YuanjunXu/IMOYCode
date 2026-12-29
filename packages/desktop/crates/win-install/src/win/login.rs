//! Per-user Windows startup registration for the installed desktop executable.

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows::core::HRESULT;
use windows_registry::CURRENT_USER;

use super::{registered_product_for_root, same_path};
use crate::{EXE, Product, STABLE_ID};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

fn optional<T>(result: windows_registry::Result<T>) -> Result<Option<T>, String> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(e)
            if [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND]
                .iter()
                .any(|code| e.code() == HRESULT::from_win32(code.0)) =>
        {
            Ok(None)
        }
        Err(e) => Err(e.to_string()),
    }
}

pub struct LoginItem {
    name: String,
    exe: PathBuf,
}

impl LoginItem {
    pub(super) fn new(product: &Product, root: &Path) -> Self {
        let name = if product.id() == STABLE_ID {
            "IMOY"
        } else {
            product.id()
        };
        Self {
            name: name.to_owned(),
            exe: root.join(EXE),
        }
    }

    /// A checkout or a copied bundle must never take over the installed app's entry.
    pub fn for_current_install(product: &Product) -> Option<Self> {
        let exe = std::env::current_exe().ok()?;
        let root = exe.parent()?;
        let owner = registered_product_for_root(product, root)?;
        let item = Self::new(&owner, root);
        same_path(&exe, &item.exe).then_some(item)
    }

    pub fn registered(&self) -> Result<bool, String> {
        let Some(command) = optional(
            CURRENT_USER
                .open(RUN)
                .and_then(|key| key.get_string(&self.name)),
        )?
        else {
            return Ok(false);
        };
        let path = command
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(&command);
        if !same_path(Path::new(path), &self.exe) {
            return Err(format!(
                "Windows startup entry {} is already in use",
                self.name
            ));
        }
        Ok(true)
    }

    /// Explorer owns this value. Respect Task Manager's disable action without resetting it.
    pub fn disabled_by_windows(&self) -> Result<bool, String> {
        let value = optional(
            CURRENT_USER
                .open(APPROVED)
                .and_then(|key| key.get_value(&self.name)),
        )?;
        Ok(matches!(
            value.as_deref().and_then(|v| v.first()),
            Some(3 | 7)
        ))
    }

    pub fn set_enabled(&self, enabled: bool) -> Result<(), String> {
        if self.registered()? == enabled {
            return Ok(());
        }
        if enabled {
            let path = self.exe.to_str().ok_or("Invalid Windows startup path")?;
            let command = format!(r#""{path}""#);
            // Windows limits a Run command to 260 UTF-16 code units, including quotes.
            if command.encode_utf16().count() > 260 {
                return Err("Windows startup path exceeds 260 characters".into());
            }
            CURRENT_USER
                .create(RUN)
                .and_then(|key| key.set_string(&self.name, command))
        } else {
            CURRENT_USER
                .options()
                .write()
                .open(RUN)
                .and_then(|key| key.remove_value(&self.name))
        }
        .map_err(|e| e.to_string())
    }
}
