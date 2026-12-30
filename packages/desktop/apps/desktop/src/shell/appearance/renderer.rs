//! Launch renderer resolution (`--renderer`, `RUNE_CPU_FIRST`, saved `settings.renderer`),
//! `wasm32` `globalThis.RUNE_CPU_FIRST` parity, and crash-safe GPU startup recovery.

#![forbid(unsafe_code)]

use std::sync::OnceLock;

use opencode_feature_settings::{Renderer, RendererOverride};

/// Explicit `--renderer auto|gpu|cpu` (or `--renderer=...`) CLI override, last flag wins.
pub fn explicit_renderer_arg() -> Option<Renderer> {
    let args = rune::extra_args();
    args.iter().enumerate().rev().find_map(|(i, arg)| {
        let raw = if arg == "--renderer" {
            args.get(i + 1).map(String::as_str)
        } else {
            arg.strip_prefix("--renderer=")
        }?;
        Renderer::parse_flag(raw)
    })
}

/// Recognized `RUNE_CPU_FIRST` override active for this session, cached once at launch
/// (matching Rune's `CpuFirst::parse_env`: process env on desktop, `globalThis.RUNE_CPU_FIRST`
/// on web).
fn env_renderer_override() -> Option<Renderer> {
    static OVERRIDE: OnceLock<Option<Renderer>> = OnceLock::new();
    *OVERRIDE.get_or_init(|| {
        #[cfg(not(target_arch = "wasm32"))]
        let raw = std::env::var_os("RUNE_CPU_FIRST").and_then(|v| v.into_string().ok());
        #[cfg(target_arch = "wasm32")]
        let raw = js_sys::Reflect::get(&js_sys::global(), &"RUNE_CPU_FIRST".into())
            .ok()
            .and_then(|v| v.as_string());
        raw.as_deref().and_then(Renderer::from_cpu_first_env)
    })
}

/// Active session override from `RUNE_CPU_FIRST` or `--renderer` (`RUNE_CPU_FIRST` takes
/// precedence, matching Rune's `CpuFirst::resolve`).
pub fn renderer_override() -> Option<RendererOverride> {
    env_renderer_override()
        .map(RendererOverride::Env)
        .or_else(|| explicit_renderer_arg().map(RendererOverride::Flag))
}

/// 优先使用显式参数，正常桌面启动时才检查上一次 GPU 故障。
pub fn launch_renderer() -> Renderer {
    static LAUNCH: OnceLock<Renderer> = OnceLock::new();
    *LAUNCH.get_or_init(|| {
        let env = super::adapter::launch_env();
        (env.init_features)();
        if let Some(renderer) = explicit_renderer_arg() {
            return renderer;
        }
        if super::cli_arg("--fixture").is_some()
            || (env.demo_requested)()
            || (rune::is_headless() && !super::cli_flag("--live") && !(env.launch_deferred)())
        {
            return Renderer::default();
        }
        #[cfg(not(target_arch = "wasm32"))]
        let saved = match boot_marker::read() {
            Some(renderer) => renderer,
            None => {
                let renderer = super::load_cached_settings().renderer;
                boot_marker::sync(renderer, (env.attended)());
                renderer
            }
        };
        #[cfg(target_arch = "wasm32")]
        let saved = super::load_cached_settings().renderer;
        #[cfg(not(target_arch = "wasm32"))]
        if !rune::is_headless() && env_renderer_override().is_none() && (env.attended)() {
            return gpu_probe::on_launch(saved);
        }
        saved
    })
}

/// Reconciles hydrated `Settings::renderer` with any pending GPU startup recovery and the
/// 1-byte launch renderer marker (`renderer-boot`).
pub fn reconcile_settings_renderer(settings: &mut opencode_feature_settings::Settings, persists: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(target) = gpu_probe::pending_recovery_target() {
        settings.renderer = target;
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    boot_marker::sync_hydrated(settings.renderer, persists);
    #[cfg(target_arch = "wasm32")]
    let _ = (settings, persists);
}

/// Synchronizes the 1-byte launch renderer marker (`renderer-boot`) only after the changed
/// `Settings::renderer` is confirmed durable in SQLite, preventing marker/SQLite divergence on a
/// crash before write-behind commits.
pub fn sync_renderer_boot_marker_on_save(renderer: Renderer, persists: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    if persists && gpu_probe::pending_recovery_target().is_none() {
        boot_marker::sync_on_save(renderer);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (renderer, persists);
}

/// Effective renderer driving this launch after applying `RUNE_CPU_FIRST` over [`launch_renderer`].
pub fn effective_launch_renderer() -> Renderer {
    env_renderer_override().unwrap_or_else(launch_renderer)
}

/// Speculative effect-pipeline prewarm for a new window (`App::prewarm_effects`).
///
/// Returns `PrewarmEffects::NONE` on all targets so unused blur/isolation PSOs (`BACKDROP_BLUR`,
/// `ISOLATION`, `LAYER_BLUR`) are not compiled eagerly into driver shader-compiler heap at launch;
/// each effect compiles lazily on first use and caches in the platform pipeline archive.
pub fn launch_prewarm_effects() -> rune::PrewarmEffects {
    rune::PrewarmEffects::NONE
}

/// Rune's [`rune::CpuFirst`] startup policy for this launch, derived from [`launch_renderer`].
///
/// [`Renderer::Gpu`] passes [`rune::CpuFirst::Gpu`] so startup opens on the CPU renderer until
/// the GPU is ready in the background. `RUNE_CPU_FIRST` overrides this value inside Rune's
/// `CpuFirst::resolve`, preserving `0`/`off` as the explicit [`rune::CpuFirst::Off`] debug
/// opt-out alongside `gpu`/`prefer-gpu`, `auto`, and `only`.
pub fn launch_cpu_first() -> rune::CpuFirst {
    launch_renderer().cpu_first()
}

/// 首个 GPU 帧开始计时，确定回退软件渲染后立即解除保护。
#[cfg(not(target_arch = "wasm32"))]
pub fn confirm_renderer_frame(
    active_renderer: rune::RendererKind,
    render_tier: Option<rune::RenderTier>,
) {
    gpu_probe::confirm_frame(active_renderer, render_tier);
}

/// 存储就绪后再持久化回退设置。
pub fn poll_renderer_recovery() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        gpu_probe::poll_recovered();
        boot_marker::poll_pending();
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn take_cpu_recovery_notice() -> bool {
    gpu_probe::take_cpu_recovery_notice()
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn note_user_selected_renderer(renderer: Renderer) {
    gpu_probe::note_user_selected_renderer(renderer);
}

/// 正常退出时保留尚未落盘的恢复标记。
#[cfg(not(target_arch = "wasm32"))]
pub fn disarm_gpu_probe_on_quit() {
    gpu_probe::disarm_on_quit();
}

#[cfg(not(target_arch = "wasm32"))]
mod boot_marker {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU8, Ordering};

    use opencode_feature_settings::Renderer;

    const MARKER: &str = "renderer-boot";
    const UNKNOWN: u8 = 0;

    static CACHED: AtomicU8 = AtomicU8::new(UNKNOWN);
    static PENDING_SYNC: AtomicU8 = AtomicU8::new(UNKNOWN);

    fn path() -> Option<PathBuf> {
        (super::super::adapter::launch_env().data_dir)().map(|d| d.join(MARKER))
    }

    const fn encode(renderer: Renderer) -> u8 {
        match renderer {
            Renderer::Auto => b'a',
            Renderer::Gpu => b'g',
            Renderer::Cpu => b'c',
        }
    }

    const fn decode(byte: u8) -> Option<Renderer> {
        match byte {
            b'a' => Some(Renderer::Auto),
            b'g' => Some(Renderer::Gpu),
            b'c' => Some(Renderer::Cpu),
            _ => None,
        }
    }

    pub(super) fn read() -> Option<Renderer> {
        if let Some(cached) = decode(CACHED.load(Ordering::Acquire)) {
            return Some(cached);
        }
        let path = path()?;
        let meta = std::fs::symlink_metadata(&path).ok()?;
        if meta.file_type().is_symlink() || !meta.is_file() || meta.len() != 1 {
            return None;
        }
        let bytes = std::fs::read(&path).ok()?;
        let renderer = decode(*bytes.first()?)?;
        CACHED.store(encode(renderer), Ordering::Release);
        Some(renderer)
    }

    pub(super) fn sync(renderer: Renderer, persists: bool) {
        if !persists {
            return;
        }
        let byte = encode(renderer);
        if CACHED.load(Ordering::Acquire) == byte {
            return;
        }
        let Some(path) = path() else {
            return;
        };
        if let Ok(meta) = std::fs::symlink_metadata(&path) {
            if meta.file_type().is_symlink() {
                return;
            }
            if meta.is_file()
                && meta.len() == 1
                && std::fs::read(&path).is_ok_and(|b| b.as_slice() == [byte].as_slice())
            {
                CACHED.store(byte, Ordering::Release);
                return;
            }
        }
        if let Some(parent) = path.parent()
            && std::fs::create_dir_all(parent).is_err()
        {
            return;
        }
        let mut tmp = path.as_os_str().to_os_string();
        tmp.push(format!(".{}.tmp", std::process::id()));
        let tmp = PathBuf::from(tmp);
        if std::fs::write(&tmp, [byte]).is_ok() {
            if std::fs::rename(&tmp, &path).is_ok() {
                CACHED.store(byte, Ordering::Release);
            } else {
                drop(std::fs::remove_file(&tmp));
            }
        } else {
            drop(std::fs::remove_file(&tmp));
        }
    }

    pub(super) fn sync_hydrated(renderer: Renderer, persists: bool) {
        PENDING_SYNC.store(UNKNOWN, Ordering::Release);
        sync(renderer, persists);
    }

    pub(super) fn sync_on_save(renderer: Renderer) {
        let byte = encode(renderer);
        if CACHED.load(Ordering::Acquire) == byte {
            PENDING_SYNC.store(UNKNOWN, Ordering::Release);
            return;
        }
        if (super::super::adapter::launch_env().storage_flush_close_confirmed)() {
            PENDING_SYNC.store(UNKNOWN, Ordering::Release);
            sync(renderer, true);
        } else {
            PENDING_SYNC.store(byte, Ordering::Release);
        }
    }

    pub(super) fn poll_pending() {
        let Some(renderer) = decode(PENDING_SYNC.load(Ordering::Acquire)) else {
            return;
        };
        let env = super::super::adapter::launch_env();
        if !(env.storage_on_disk)() || !(env.storage_boot_writes_drained)() {
            return;
        }
        if (env.storage_flush_close_confirmed)() {
            let byte = encode(renderer);
            if PENDING_SYNC.compare_exchange(byte, UNKNOWN, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                sync(renderer, true);
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod fault;
#[cfg(not(target_arch = "wasm32"))]
mod gpu_probe;
