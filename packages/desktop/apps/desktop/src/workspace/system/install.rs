//! Windows 桌面卸载。仅在显式选择且没有其他客户端时清理应用数据。
//! `IMOY.exe --uninstall [--quiet] [--delete-data] [--plan] [--log <file>]`
#![allow(unsafe_code)]

mod data;

use data::Data;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const DETACHED_PROCESS: u32 = 0x0000_0008;
/// How long a running copy has to close on its own before it's ended.
const CLOSE_GRACE: Duration = Duration::from_secs(10);

/// Uninstalls and exits, when this run is the uninstaller.
pub fn run_if_asked() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("--uninstall") => uninstall(&Args::parse(&args[1..])),
        Some("--uninstall-cleanup") => cleanup(&Args::parse(&args[1..])),
        _ => return,
    };
    std::process::exit(code);
}

#[derive(Default)]
struct Args {
    quiet: bool,
    plan: bool,
    delete_data: bool,
    wait: u32,
    root: PathBuf,
    log: Option<PathBuf>,
}

impl Args {
    fn parse(args: &[String]) -> Args {
        let mut a = Args::default();
        let mut it = args.iter();
        while let Some(flag) = it.next() {
            match flag.as_str() {
                "--quiet" => a.quiet = true,
                "--plan" => a.plan = true,
                "--delete-data" | "--purge" => a.delete_data = true,
                "--wait" => a.wait = it.next().and_then(|p| p.parse().ok()).unwrap_or(0),
                "--root" => a.root = it.next().map(PathBuf::from).unwrap_or_default(),
                "--log" => a.log = it.next().map(PathBuf::from),
                _ => {}
            }
        }
        a
    }

    fn log(&self, line: &str) {
        eprintln!("{line}");
        let Some(path) = &self.log else { return };
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
            writeln!(f, "[uninstall pid {}] {line}", std::process::id()).ok();
        }
    }
}

fn uninstall(a: &Args) -> i32 {
    let built = crate::launch::product();
    let Some(root) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)) else { return 1 };
    if !a.root.as_os_str().is_empty() && !same(&a.root, &root) {
        a.log("指定的路径与当前安装目录不符。");
        return 1;
    }
    let Some(p) = win_install::registered_product_for_root(&built, &root) else {
        let registered = win_install::installed_root(&built);
        a.log(&format!("{} isn't where {} is installed ({registered:?}); nothing removed", root.display(), built.name()));
        if !a.quiet {
            dialog::error(&built, "此副本未通过安装程序安装，无法在这里卸载。");
        }
        return 1;
    };
    // The uninstall entry is the user's to write: what it names must still be an install folder.
    if let Err(why) = check_root(&p, &root) {
        a.log(&format!("{} can't be uninstalled from ({why}); nothing removed", root.display()));
        if !a.quiet {
            dialog::error(&p, &format!("无法从 {} 卸载。{why}", root.display()));
        }
        return 1;
    }
    let data = Data::inspect(&p, &root);
    if let Err(why) = &data {
        a.log(&format!("保留数据目录。{why}"));
    }
    let delete_data = if a.quiet || a.plan {
        a.delete_data && data.is_ok()
    } else {
        match dialog::confirm(&p, data.as_ref()) {
            Some(checked) => checked && data.is_ok(),
            None => return 2,
        }
    };
    if a.plan {
        let plan = plan(&root);
        for path in plan.delete.iter().chain(&plan.files) {
            println!("delete {}", path.display());
        }
        match data {
            Ok(data) if delete_data => {
                for dir in data.targets {
                    println!("delete {}", dir.display());
                }
            }
            Err(why) => println!("keep {why}"),
            _ => {}
        }
        return 0;
    }
    a.log(&format!("uninstalling {} {} from {}", p.name(), p.version(), root.display()));
    if !win_install::close_running(&root, CLOSE_GRACE) {
        a.log("a running copy didn't close; nothing removed");
        if !a.quiet {
            dialog::error(&p, &format!("请关闭 {} 后重试。", p.name()));
        }
        return 1;
    }
    if data.is_ok() {
        let result = data_free(&root.join(win_install::EXE))
            .and_then(|_| Data::inspect(&p, &root))
            .and_then(|data| data.stop_service())
            .and_then(|_| {
                if delete_data {
                    Data::inspect(&p, &root)?.remove(|line| a.log(line))?;
                }
                Ok(())
            });
        if let Err(why) = result {
            a.log(&why);
            if delete_data {
                if !a.quiet {
                    dialog::error(&p, &format!("{why}\n\n请重试，或取消勾选清除数据目录后卸载。"));
                }
                return 1;
            }
        }
    }
    match start_cleanup(&root, a.log.as_deref()) {
        Ok(pid) => a.log(&format!("cleanup (pid {pid}) removes the files once this process exits")),
        Err(e) => {
            a.log(&format!("couldn't start the cleanup: {e}"));
            if !a.quiet {
                dialog::error(&p, &format!("无法启动卸载程序。{e}"));
            }
            return 1;
        }
    }
    for line in win_install::unregister(&p, &root) {
        a.log(&line);
    }
    0
}

/// Copies this executable to the temp folder and starts it to delete the install, which a
/// running program can't do to its own folder.
fn start_cleanup(root: &Path, log: Option<&Path>) -> std::io::Result<u32> {
    let temp = std::env::temp_dir();
    let copy = temp.join(format!("imoy-uninstall-{}.exe", std::process::id()));
    std::fs::copy(std::env::current_exe()?, &copy)?;
    // A packaged build's exe loads the app from the library that carries its own name
    // (`apps/desktop-thin`): the copy gets one too. A hard link where it can be one: the library
    // is the app's whole size, and a link of a loaded file can be removed with the install.
    if let Some(library) = library() {
        let beside = copy.with_extension("dll");
        std::fs::remove_file(&beside).ok();
        std::fs::hard_link(&library, &beside).or_else(|_| std::fs::copy(&library, &beside).map(drop))?;
    }
    let mut cmd = Command::new(&copy);
    cmd.arg("--uninstall-cleanup").arg("--wait").arg(std::process::id().to_string()).arg("--root").arg(root);
    if let Some(log) = log {
        cmd.arg("--log").arg(log);
    }
    Ok(cmd.current_dir(&temp).creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW).spawn()?.id())
}

fn cleanup(a: &Args) -> i32 {
    let helper = std::env::temp_dir().join(format!("imoy-uninstall-{}.exe", a.wait));
    if a.wait == 0 || !std::env::current_exe().is_ok_and(|exe| same(&exe, &helper)) {
        return 2;
    }
    wait_for_exit(a.wait);
    let product = crate::launch::product();
    if let Err(why) = check_root(&product, &a.root) {
        a.log(&format!("{} isn't an install folder ({why}); nothing removed", a.root.display()));
        delete_self();
        return 2;
    }
    let Ok(lock) = win_install::acquire_install_lock(&a.root, true) else {
        a.log("无法锁定安装目录，已取消清理。");
        delete_self();
        return 2;
    };
    if win_install::installed_by_setup(&a.root) || check_root(&product, &a.root).is_err() {
        a.log("安装目录仍在使用，已取消清理。");
        delete_self();
        return 2;
    }
    let plan = plan(&a.root);
    let mut ok = true;
    for dir in &plan.delete {
        if !dir.exists() {
            continue;
        }
        let gone = win_install::remove_dir(dir);
        a.log(&format!("{} {}", if gone { "removed" } else { "couldn't remove" }, dir.display()));
        ok &= gone;
    }
    for file in &plan.files {
        std::fs::remove_file(file).ok();
    }
    let path = lock.path().to_owned();
    drop(lock);
    if ok && !a.root.exists() {
        remove_unused_lock(&path);
    }
    a.log(if ok { "uninstalled" } else { "uninstalled; some files stay until they're free" });
    delete_self();
    i32::from(!ok)
}

/// 独占打开已释放的空锁文件，避免影响并发安装。
fn remove_unused_lock(path: &Path) {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        DELETE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_DISPOSITION_INFO, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FileDispositionInfo, SetFileInformationByHandle,
    };
    let Ok(file) = OpenOptions::new().access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .share_mode(0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path) else { return };
    if file.metadata().is_ok_and(|m| m.is_file() && m.len() == 0 && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0) {
        let info = FILE_DISPOSITION_INFO { DeleteFile: true };
        // SAFETY: 在同一文件句柄上检查并标记删除。
        unsafe {
            SetFileInformationByHandle(file.as_raw_handle(), FileDispositionInfo, (&raw const info).cast(), std::mem::size_of_val(&info) as u32);
        }
    }
}

/// What an uninstall deletes: folders, each removed whole, and single files.
#[derive(Default)]
struct Plan {
    delete: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

fn plan(root: &Path) -> Plan {
    let mut plan = Plan { delete: std::iter::once(root.to_owned()).chain(updater_folders(root)).collect(), ..Plan::default() };
    if let Some(receipt) = win_install::stage_receipt_path(root).filter(|p| p.exists() && !is_link(p)) {
        plan.files.push(receipt);
    }
    plan
}

/// `target` lies inside `base`, and nothing between them, `target` included, is a junction or a
/// link: Windows follows one in the middle of a path, so a delete would land outside.
fn check_tree(target: &Path, base: &Path) -> Result<(), String> {
    let rest = inside(target, base).filter(|r| r.components().next().is_some()).ok_or_else(|| format!("{} 不在数据目录内。", target.display()))?;
    let mut at = base.to_owned();
    for part in rest.components() {
        at.push(part);
        if is_link(&at) {
            return Err(format!("{} 是链接，已保留数据目录。", at.display()));
        }
    }
    Ok(())
}

/// What follows `base` in `path`, compared without regard to case; none when it isn't inside.
/// Walks both paths' components once, folding each pair in place: no lowered copy of either.
fn inside(path: &Path, base: &Path) -> Option<PathBuf> {
    let mut rest = path.components();
    for b in base.components() {
        let p = rest.next()?;
        if !fold_eq(&p.as_os_str().to_string_lossy(), &b.as_os_str().to_string_lossy()) {
            return None;
        }
    }
    Some(rest.collect())
}

/// Refuses while a copy of the app holds this build's profile (its lease, `imoy.sqlite-boot`,
/// `opencode_storage`'s) or this install's browser profile (the engine's `engine.lock`): the
/// files nobody holds would go and the held ones stay, leaving half a profile under a copy that
/// still writes it. `close_running` closes only the copies inside the install folder.
fn data_free(exe: &Path) -> Result<(), String> {
    let held = |file: PathBuf| std::fs::File::open(&file).is_ok_and(|f| f.try_lock().is_err());
    let name = crate::launch::product().name().to_owned();
    if crate::dirs::data().is_some_and(|d| held(d.join("imoy.sqlite-boot"))) {
        return Err(format!("另一个 {name} 实例正在使用数据目录，请先退出。"));
    }
    if crate::dirs::engine().is_some_and(|e| held(browser_pane::profile::profile_dir_for(e.state(), exe).join("engine.lock"))) {
        return Err(format!("{name} 的浏览器仍在运行，请先关闭。"));
    }
    Ok(())
}

fn check_root(product: &win_install::Product, root: &Path) -> Result<(), String> {
    let location = win_install::InstallLocation::resolve(product, Some(root), false)?;
    if !location.is_some_and(|location| same(location.root(), root)) {
        return Err("安装路径无效".into());
    }
    if !root.join(win_install::EXE).is_file() || !win_install::has_receipt(root) {
        return Err("未找到匹配的安装记录".into());
    }
    Ok(())
}

/// A junction, a symbolic link or another reparse point.
fn is_link(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_attributes() & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT != 0)
}

/// The updater's and the setup's folders beside the install (`updater::windows::beside`,
/// `apps/installer`): `.<name>.old-*`, `.staging-*`, `.ready-*`, `.setup-*` and `.staged`, and no
/// other sibling.
fn updater_folders(root: &Path) -> Vec<PathBuf> {
    let Some(name) = root.file_name().map(|n| n.to_string_lossy().into_owned()) else { return Vec::new() };
    let Some(parent) = root.parent() else { return Vec::new() };
    let ours = |file: &str| {
        file.strip_prefix(&format!(".{name}.")).is_some_and(|rest| rest == "staged" || ["old-", "staging-", "ready-", "setup-"].iter().any(|p| rest.starts_with(p)))
    };
    std::fs::read_dir(parent)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| ours(&e.file_name().to_string_lossy()) && !is_link(&e.path()) && e.path().join(win_install::EXE).is_file())
        .map(|e| e.path())
        .collect()
}

/// The temp copy deletes itself, and its library, once it has exited. The paths reach `cmd.exe`
/// through the environment, read with delayed expansion after the line is parsed, so no
/// character in the temp folder's name can run a command.
fn delete_self() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(system) = system_folder() else { return };
    Command::new(system.join("cmd.exe"))
        .args(["/d", "/v:on", "/c"])
        .raw_arg("ping -n 3 127.0.0.1 >nul & del /f /q \"!IMOY_UNINSTALL_SELF!\" & if defined IMOY_UNINSTALL_LIBRARY del /f /q \"!IMOY_UNINSTALL_LIBRARY!\"")
        .env("IMOY_UNINSTALL_SELF", &exe)
        .envs(library().map(|library| ("IMOY_UNINSTALL_LIBRARY", library)))
        .current_dir(&system)
        .creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
        .spawn()
        .ok();
}

/// The app's library, when a thin exe loaded the app from one (a packaged build:
/// `apps/desktop-thin`): the file of the image this code is in, unless that is the exe.
pub fn library() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt as _;
    use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
    let mut name = [0u16; 1024];
    // SAFETY: the image's base is its module handle; the buffer is `name` with its length.
    let len = unsafe { GetModuleFileNameW(crate::launch::pe_module_base() as _, name.as_mut_ptr(), name.len() as u32) } as usize;
    if len == 0 || len >= name.len() {
        return None;
    }
    let path = PathBuf::from(std::ffi::OsString::from_wide(&name[..len]));
    (std::env::current_exe().ok()? != path).then_some(path)
}

/// `System32`, where Windows says it is.
fn system_folder() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt as _;
    let mut buf = [0u16; 260];
    // SAFETY: writes at most `buf.len()` characters into `buf` and returns how many.
    let n = unsafe { windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    (n > 0 && n < buf.len()).then(|| PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])))
}

fn wait_for_exit(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    if pid == 0 {
        return;
    }
    // SAFETY: a wait-only handle, closed once; a process already gone answers null.
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            WaitForSingleObject(handle, 30_000);
            CloseHandle(handle);
        }
    }
}

fn same(a: &Path, b: &Path) -> bool {
    let (a, b) = (a.to_string_lossy(), b.to_string_lossy());
    fold_eq(a.trim_end_matches('\\'), b.trim_end_matches('\\'))
}

/// `a` and `b` are the same text without regard to case. ASCII folds in place; anything else
/// keeps `str::to_lowercase`'s Unicode comparison.
fn fold_eq(a: &str, b: &str) -> bool {
    if a.is_ascii() && b.is_ascii() { a.eq_ignore_ascii_case(b) } else { a.to_lowercase() == b.to_lowercase() }
}

mod dialog {
    use windows_sys::Win32::Foundation::S_OK;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Controls::{
        TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TDCBF_CANCEL_BUTTON, TDCBF_CLOSE_BUTTON, TDF_ALLOW_DIALOG_CANCELLATION, TDF_POSITION_RELATIVE_TO_WINDOW,
        TD_ERROR_ICON, TaskDialogIndirect,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::IDCANCEL;
    use windows_sys::core::BOOL;

    use win_install::Product;

    const UNINSTALL: i32 = 100;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    pub fn confirm(p: &Product, data: Result<&super::Data, &String>) -> Option<bool> {
        let title = wide(&format!("卸载 {}", p.name()));
        let instruction = wide(&format!("确定要卸载 {} 吗？", p.name()));
        let detail = match data {
            Ok(d) => d.description(),
            Err(why) => why.clone(),
        };
        let content = wide(&format!("将移除桌面应用及其快捷方式。\n\n{detail}"));
        let verification = wide("同时清除数据目录");
        let label = wide("卸载");
        let buttons = [TASKDIALOG_BUTTON { nButtonID: UNINSTALL, pszButtonText: label.as_ptr() }];
        // SAFETY: the module handle of this executable, whose icon resource 1 the dialog shows.
        let instance = unsafe { GetModuleHandleW(std::ptr::null()) };
        // SAFETY: a zeroed config is the documented default for every field set below.
        let mut config: TASKDIALOGCONFIG = unsafe { std::mem::zeroed() };
        config.cbSize = std::mem::size_of::<TASKDIALOGCONFIG>() as u32;
        config.cxWidth = 246;
        config.hInstance = instance;
        config.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_POSITION_RELATIVE_TO_WINDOW;
        config.dwCommonButtons = TDCBF_CANCEL_BUTTON;
        config.pszWindowTitle = title.as_ptr();
        // MAKEINTRESOURCE(1): the exe's icon.
        config.Anonymous1.pszMainIcon = std::ptr::without_provenance(1);
        config.pszMainInstruction = instruction.as_ptr();
        config.pszContent = content.as_ptr();
        config.cButtons = buttons.len() as u32;
        config.pButtons = buttons.as_ptr();
        config.nDefaultButton = UNINSTALL;
        config.pszVerificationText = if data.is_ok() { verification.as_ptr() } else { std::ptr::null() };
        let (mut button, mut checked): (i32, BOOL) = (IDCANCEL, 0);
        // SAFETY: every string and the button array outlive the modal call, which writes the two out-values.
        let hr = unsafe { TaskDialogIndirect(&config, &mut button, std::ptr::null_mut(), &mut checked) };
        (hr == S_OK && button == UNINSTALL).then_some(checked != 0)
    }

    pub fn error(p: &Product, message: &str) {
        let title = wide(&format!("卸载 {}", p.name()));
        let instruction = wide(&format!("无法卸载 {}", p.name()));
        let content = wide(message);
        // SAFETY: as in `confirm`.
        let mut config: TASKDIALOGCONFIG = unsafe { std::mem::zeroed() };
        config.cbSize = std::mem::size_of::<TASKDIALOGCONFIG>() as u32;
        config.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION;
        config.dwCommonButtons = TDCBF_CLOSE_BUTTON;
        config.pszWindowTitle = title.as_ptr();
        config.Anonymous1.pszMainIcon = TD_ERROR_ICON;
        config.pszMainInstruction = instruction.as_ptr();
        config.pszContent = content.as_ptr();
        // SAFETY: the strings outlive the modal call.
        unsafe { TaskDialogIndirect(&config, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
    }
}
