//! IMOY Windows 当前用户安装程序。
//! `--silent [--dir <目录>] [--desktop-shortcut] [--launch] [--log <文件>]`
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
mod install;
#[cfg(target_os = "windows")]
mod pages;

fn main() {
    #[cfg(target_os = "windows")]
    std::process::exit(install::run());
    #[cfg(not(target_os = "windows"))]
    eprintln!("The IMOY installer supports Windows. Other systems use their own packages.");
}
