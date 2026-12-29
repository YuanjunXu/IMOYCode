//! 当前用户安装向导。
#![allow(unsafe_code)]

mod folder;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use windows_sys::Win32::Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TD_ERROR_ICON, TDCBF_CANCEL_BUTTON, TDCBF_CLOSE_BUTTON,
    TDF_ALLOW_DIALOG_CANCELLATION, TDF_CALLBACK_TIMER, TDF_SHOW_MARQUEE_PROGRESS_BAR, TDF_VERIFICATION_FLAG_CHECKED,
    TDM_ENABLE_BUTTON, TDM_NAVIGATE_PAGE, TDM_SET_PROGRESS_BAR_MARQUEE, TDN_BUTTON_CLICKED, TDN_CREATED, TDN_NAVIGATED,
    TDN_TIMER, TDN_VERIFICATION_CLICKED, TaskDialogIndirect,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{IDCANCEL, SendMessageW};
use windows_sys::core::{HRESULT, PCWSTR};

use win_install::{InstallLocation, Product};

use crate::install::{self, Args};

const INSTALL: i32 = 100;
const CLOSE_AND_INSTALL: i32 = 101;
const FINISH: i32 = 102;
const BROWSE: i32 = 103;

type Destination = Result<InstallLocation, String>;

enum Stage {
    Welcome {
        destination: Destination,
        desktop: bool,
    },
    Running {
        location: InstallLocation,
        desktop: bool,
    },
    Installing {
        root: PathBuf,
        result: Receiver<Result<(), String>>,
    },
    Done {
        root: PathBuf,
        launch: bool,
    },
    Failed(String),
}

enum Event {
    Check(bool),
    Click(i32),
    Selected(Destination),
    Running(InstallLocation, bool),
    Started(PathBuf, Receiver<Result<(), String>>),
    Finished(Result<(), String>),
}

enum Action {
    Stay,
    Browse(PathBuf),
    CheckRunning(InstallLocation, bool),
    Start(InstallLocation, bool),
    Navigate,
    Warm(PathBuf),
    Close,
}

fn step(stage: &mut Stage, event: Event) -> Action {
    match (stage, event) {
        (Stage::Welcome { desktop, .. }, Event::Check(checked)) => *desktop = checked,
        (Stage::Done { launch, .. }, Event::Check(checked)) => *launch = checked,
        (Stage::Welcome { destination, .. }, Event::Click(BROWSE)) => {
            return Action::Browse(destination.as_ref().map(|d| d.root().to_owned()).unwrap_or_default());
        }
        (
            Stage::Welcome {
                destination: Ok(location),
                desktop,
            },
            Event::Click(INSTALL),
        ) => {
            return Action::CheckRunning(location.clone(), *desktop);
        }
        (Stage::Welcome { destination, .. }, Event::Selected(selected)) => {
            *destination = selected;
            return Action::Navigate;
        }
        (s @ Stage::Welcome { .. }, Event::Running(location, desktop)) => {
            *s = Stage::Running { location, desktop };
            return Action::Navigate;
        }
        (Stage::Running { location, desktop }, Event::Click(CLOSE_AND_INSTALL)) => {
            return Action::Start(location.clone(), *desktop);
        }
        (s @ (Stage::Welcome { .. } | Stage::Running { .. }), Event::Started(root, result)) => {
            *s = Stage::Installing { root, result };
            return Action::Navigate;
        }
        (s @ Stage::Installing { .. }, Event::Finished(Err(error))) => {
            *s = Stage::Failed(error);
            return Action::Navigate;
        }
        (s @ Stage::Installing { .. }, Event::Finished(Ok(()))) => {
            let Stage::Installing { root, .. } = s else {
                unreachable!()
            };
            let root = std::mem::take(root);
            *s = Stage::Done {
                root: root.clone(),
                launch: true,
            };
            return Action::Warm(root);
        }
        (Stage::Installing { .. }, Event::Click(_)) => {}
        (_, Event::Click(_)) => return Action::Close,
        _ => {}
    }
    Action::Stay
}

/// One page: its config, and the strings and buttons it points at.
struct Page {
    config: TASKDIALOGCONFIG,
    _strings: Vec<Vec<u16>>,
    _buttons: Vec<TASKDIALOG_BUTTON>,
}

struct Text<'a> {
    instruction: &'a str,
    content: &'a str,
    footer: &'a str,
    verification: &'a str,
}

fn page(p: &Product, text: Text, buttons: &[(i32, &str)], common: i32, flags: i32, error: bool) -> Page {
    // The title, the four texts and one label per button.
    let mut strings = Vec::with_capacity(5 + buttons.len());
    let mut keep = |s: &str| -> PCWSTR {
        if s.is_empty() {
            return std::ptr::null();
        }
        // One allocation: UTF-16 never takes more units than UTF-8 takes bytes, plus the NUL.
        let mut wide = Vec::with_capacity(s.len() + 1);
        wide.extend(s.encode_utf16());
        wide.push(0);
        let ptr = wide.as_ptr();
        strings.push(wide);
        ptr
    };
    let title = keep(&format!("安装 {}", p.name()));
    let (instruction, content, footer, verification) = (
        keep(text.instruction),
        keep(text.content),
        keep(text.footer),
        keep(text.verification),
    );
    let buttons: Vec<TASKDIALOG_BUTTON> = buttons
        .iter()
        .map(|&(id, label)| TASKDIALOG_BUTTON {
            nButtonID: id,
            pszButtonText: keep(label),
        })
        .collect();
    // SAFETY: a zeroed config is the documented default for every field not set below.
    let mut config: TASKDIALOGCONFIG = unsafe { std::mem::zeroed() };
    config.cbSize = std::mem::size_of::<TASKDIALOGCONFIG>() as u32;
    config.cxWidth = 246;
    // SAFETY: this executable's module, whose icon resource 1 is the app's icon.
    config.hInstance = unsafe { GetModuleHandleW(std::ptr::null()) };
    config.dwFlags = flags;
    config.dwCommonButtons = common;
    config.pszWindowTitle = title;
    // MAKEINTRESOURCE(1): the exe's icon.
    config.Anonymous1.pszMainIcon = if error {
        TD_ERROR_ICON
    } else {
        std::ptr::without_provenance(1)
    };
    config.pszMainInstruction = instruction;
    config.pszContent = content;
    config.pszFooter = footer;
    config.pszVerificationText = verification;
    config.cButtons = buttons.len() as u32;
    config.pButtons = buttons.as_ptr();
    config.nDefaultButton = buttons.first().map_or(0, |b| b.nButtonID);
    config.pfCallback = Some(callback);
    Page {
        config,
        _strings: strings,
        _buttons: buttons,
    }
}

fn screen(p: &Product, stage: &Stage) -> Page {
    let name = p.name();
    let cancel = TDF_ALLOW_DIALOG_CANCELLATION;
    match stage {
        Stage::Welcome { destination, desktop } => {
            let content = match destination {
                Ok(d) => format!("仅为当前用户安装。\n\n安装位置\n{}", d.root().display()),
                Err(why) if why.contains("is not an empty folder") => {
                    "此目录包含其他文件。请点击「更改目录」选择一个空文件夹。".to_owned()
                }
                Err(why) => format!("请选择一个可写的空文件夹。\n\n{why}"),
            };
            let mut buttons = vec![(BROWSE, "更改目录…")];
            if destination.is_ok() {
                buttons.insert(0, (INSTALL, "安装"));
            }
            page(
                p,
                Text {
                    instruction: &format!("安装 {name} {}", p.version()),
                    content: &content,
                    footer: "",
                    verification: "创建桌面快捷方式",
                },
                &buttons,
                TDCBF_CANCEL_BUTTON,
                cancel | if *desktop { TDF_VERIFICATION_FLAG_CHECKED } else { 0 },
                false,
            )
        }
        Stage::Running { .. } => page(
            p,
            Text {
                instruction: &format!("{name} 正在运行"),
                content: "请先保存当前工作。继续安装将关闭正在运行的程序。",
                footer: "",
                verification: "",
            },
            &[(CLOSE_AND_INSTALL, "关闭并安装")],
            TDCBF_CANCEL_BUTTON,
            cancel,
            false,
        ),
        Stage::Installing { .. } => page(
            p,
            Text {
                instruction: &format!("正在安装 {name}…"),
                content: "正在解压并注册应用，请稍候。",
                footer: "",
                verification: "",
            },
            &[],
            TDCBF_CANCEL_BUTTON,
            TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_CALLBACK_TIMER,
            false,
        ),
        Stage::Done { .. } => page(
            p,
            Text {
                instruction: &format!("{name} 已安装"),
                content: "可以从开始菜单启动应用。",
                footer: "",
                verification: &format!("启动 {name}"),
            },
            &[(FINISH, "完成")],
            0,
            cancel | TDF_VERIFICATION_FLAG_CHECKED,
            false,
        ),
        Stage::Failed(error) => page(
            p,
            Text {
                instruction: &format!("无法安装 {name}"),
                content: error,
                footer: "",
                verification: "",
            },
            &[],
            TDCBF_CLOSE_BUTTON,
            cancel,
            true,
        ),
    }
}

struct Wizard<'a> {
    p: &'a Product,
    args: &'a Args,
    stage: RefCell<Stage>,
    page: RefCell<Page>,
}

fn destination(location: Result<Option<InstallLocation>, String>) -> Destination {
    location?.ok_or_else(|| "找不到安装目录。".to_owned())
}

fn browse(p: &Product, hwnd: HWND, current: &Path) -> Option<Destination> {
    let mut path = match folder::choose(windows::Win32::Foundation::HWND(hwnd), current) {
        Ok(path) => path?,
        Err(e) => return Some(Err(format!("无法打开文件夹选择器。{e}"))),
    };
    // 选到盘符或已有文件的父目录时，只使用其中的产品子目录。
    if path.file_name().is_none()
        || (!path.join(win_install::EXE).is_file()
            && !path.ends_with(p.folder())
            && std::fs::read_dir(&path).is_ok_and(|mut list| list.next().is_some()))
    {
        path.push(p.folder());
    }
    Some(destination(InstallLocation::resolve(p, Some(&path), false)))
}

impl Wizard<'_> {
    fn act(&self, hwnd: HWND, event: Event) -> HRESULT {
        let advance = |event| step(&mut self.stage.borrow_mut(), event);
        let mut action = advance(event);
        loop {
            action = match action {
                Action::Stay => return S_FALSE,
                Action::Close => return S_OK,
                Action::Browse(current) => {
                    let Some(selected) = browse(self.p, hwnd, &current) else {
                        return S_FALSE;
                    };
                    advance(Event::Selected(selected))
                }
                Action::CheckRunning(location, desktop) => {
                    if location.running() {
                        advance(Event::Running(location, desktop))
                    } else {
                        Action::Start(location, desktop)
                    }
                }
                Action::Start(location, desktop) => {
                    let root = location.root().to_owned();
                    let p = self.p.clone();
                    let args = Args {
                        log: self.args.log.clone(),
                        ..Args::default()
                    };
                    let (tx, rx) = mpsc::channel();
                    std::thread::spawn(move || {
                        let result = install::install(&p, &location, desktop, false, &|line| args.log(line));
                        if let Err(e) = &result {
                            args.log(&format!("couldn't install: {e}"));
                        }
                        let _ = tx.send(result);
                    });
                    advance(Event::Started(root, rx))
                }
                Action::Warm(root) => {
                    install::first_start(&root, &self.args.log);
                    Action::Navigate
                }
                Action::Navigate => {
                    let mut next = screen(self.p, &self.stage.borrow());
                    next.config.lpCallbackData = std::ptr::from_ref(self) as isize;
                    let config = next.config;
                    let _previous = self.page.replace(next);
                    // SAFETY: 切换时会同步回调。新旧文本都有效，且没有未释放的可变借用。
                    unsafe { SendMessageW(hwnd, TDM_NAVIGATE_PAGE as u32, 0, &raw const config as LPARAM) };
                    return S_FALSE;
                }
            };
        }
    }
}

unsafe extern "system" fn callback(hwnd: HWND, msg: u32, wparam: WPARAM, _: LPARAM, data: isize) -> HRESULT {
    if data == 0 {
        return S_OK;
    }
    // SAFETY: run 在整个模态对话期间持有 Wizard。
    let w = unsafe { &*(data as *const Wizard) };
    match msg as i32 {
        TDN_CREATED => w.args.log(&format!(
            "window created {} µs after the process started",
            since_start_us()
        )),
        TDN_VERIFICATION_CLICKED => {
            w.act(hwnd, Event::Check(wparam != 0));
        }
        TDN_BUTTON_CLICKED => return w.act(hwnd, Event::Click(wparam as i32)),
        TDN_NAVIGATED if matches!(*w.stage.borrow(), Stage::Installing { .. }) => {
            // SAFETY: hwnd 是当前对话框的窗口。
            unsafe {
                SendMessageW(hwnd, TDM_SET_PROGRESS_BAR_MARQUEE as u32, 1, 0);
                SendMessageW(hwnd, TDM_ENABLE_BUTTON as u32, IDCANCEL as WPARAM, 0);
            }
        }
        TDN_TIMER => {
            let done = match &*w.stage.borrow() {
                Stage::Installing { result, .. } => match result.try_recv() {
                    Ok(done) => done,
                    Err(TryRecvError::Empty) => return S_OK,
                    Err(TryRecvError::Disconnected) => Err("安装意外中断，请重试。".into()),
                },
                _ => return S_OK,
            };
            w.act(hwnd, Event::Finished(done));
        }
        _ => {}
    }
    S_OK
}

pub fn run(p: &Product, location: Result<Option<InstallLocation>, String>, args: &Args) -> i32 {
    let stage = Stage::Welcome {
        destination: destination(location),
        desktop: true,
    };
    let wizard = Wizard {
        p,
        args,
        page: RefCell::new(screen(p, &stage)),
        stage: RefCell::new(stage),
    };
    let mut first = wizard.page.borrow().config;
    first.lpCallbackData = &raw const wizard as isize;
    let (mut button, mut verified) = (0, 0);
    // SAFETY: 页面和回调数据在对话框关闭前有效。
    let hr = unsafe { TaskDialogIndirect(&first, &raw mut button, std::ptr::null_mut(), &raw mut verified) };
    if hr != S_OK {
        args.log(&format!("TaskDialogIndirect: {hr:#x}"));
        return 1;
    }
    match wizard.stage.into_inner() {
        Stage::Done { root, launch: true } if button == FINISH => install::launch(&root, args),
        Stage::Done { .. } => 0,
        Stage::Failed(_) => 1,
        _ => 2,
    }
}

/// Microseconds since this process was created (`GetProcessTimes`), for the log.
fn since_start_us() -> u64 {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let ticks = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    let (mut created, mut exited, mut kernel, mut user, mut now) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: the pseudo handle needs no closing; every out-pointer is ours.
    unsafe {
        GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user);
        GetSystemTimePreciseAsFileTime(&mut now);
    }
    ticks(now).saturating_sub(ticks(created)) / 10
}
