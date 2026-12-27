# `browser-pane`

Embeddable Chromium browser pane for Rune applications.

Talks over a local Unix socket to the out-of-process `OpenCode Browser Engine` CEF sidecar (`apps/browser-engine`) and streams accelerated frames and input events into a Rune element. Windows desktop builds can ship the engine beside `IMOY.exe`, while other builds can fetch it from the configured source and check it against the build's trust rule before anything of it runs (`source.rs`: `SOURCE` and `TRUST`, set with `IMOY_BROWSER_ENGINE_SOURCE` and `IMOY_BROWSER_ENGINE_TRUST` when the app is built), unpacking it as it downloads (`download.rs`, `unpack.rs`, `trust.rs`). A newer release installs beside a running engine for its next start.

On Windows, `bun run build:desktop` stages the engine beside `dist/IMOY/IMOY.exe`. The bundle updates with the app. The installer script accepts `-BrowserEngineStage` for a folder containing `OpenCode Browser Engine`. Desktop's General settings can stop the browser engine and disable downloads and startup across windows.

Windows debug builds use no download server by default. To use the local development server, set `IMOY_BROWSER_ENGINE_SOURCE=http://127.0.0.1:47981/index.json` and run `bun apps/browser-engine/scripts/serve.ts` with a packaged index. Debug builds also accept `IMOY_BROWSER_ENGINE_BIN`, `IMOY_BROWSER_ENGINE_APP`, and `IMOY_BROWSER_SOCKET` overrides.

With the engine enabled and a source configured, a build without an installed engine requests the index after its first frame. It checks hourly while its platform is unlisted. Bundled engines skip update checks.

Each install records the rule that accepted it (`<version>/trust`), and an engine starts only when the build's rule accepts that record, so a release build never runs an engine a development build took from the stand-in.

A Windows release of the engine with a publisher rule: `package-windows.ps1 -Arch <arch> -StageOnly` builds and stages `OpenCode Browser Engine/`; sign every `.exe` and `.dll` in it with the app's Authenticode identity; `package-windows.ps1 -Arch <arch> -ArchiveOnly <stage> -Out <dir>` archives it and writes its `index.json` entry. Build the app with `IMOY_BROWSER_ENGINE_SOURCE=<the published index>` and `IMOY_BROWSER_ENGINE_TRUST=publisher:<the signer's name>`.

On Linux (`x86_64` and `aarch64`), the installer reads `release.targets.linux-x64` or `release.targets.linux-arm64`. Its `.tar.zst` contains a ustar archive rooted at `OpenCode Browser Engine/`, with `opencode-browser-engine`, `opencode-browser-engine-helper` and CEF's resources together. Both programs must have execute permission in the archive. Until a release source and SHA-256 pin are configured, use `IMOY_BROWSER_ENGINE_BIN` or point a debug build at the `file:` URL of `package-linux.sh`'s `index.json` with `IMOY_BROWSER_ENGINE_SOURCE` and `IMOY_BROWSER_ENGINE_TRUST=local`.

To run from a Linux checkout (the pinned CEF distribution is downloaded on the first build):

```sh
cargo build --locked --release --manifest-path apps/browser-engine/Cargo.toml
IMOY_BROWSER_ENGINE_BIN="$PWD/apps/browser-engine/target/release/opencode-browser-engine" cargo run -p opencode-desktop
```

Press Ctrl+Alt+B and enter a URL. Linux CEF renders on the session's GPU with ANGLE on Vulkan, and WebGL and WebGPU run there. When the app's Vulkan device imports dmabufs and an X server answers (XWayland on a Wayland session), the engine uses X11 Ozone, the one backend whose windowless frames come as dmabufs, copies each frame on the GPU (EGL, on the app's render node) into a few linear dmabufs per tab, and passes them over the socket (`SCM_RIGHTS`); the app imports them with `rune::native_surface::linux` and says when its GPU has read each frame. When CEF hands back an implicit-modifier dmabuf (`DRM_FORMAT_MOD_INVALID`, e.g. Mesa/AMD under X11 Ozone) or runs on Wayland Ozone, the engine switches to `bgra-dmabuf`: CEF paints linear BGRA frames uploaded directly into the linear `ARGB8888` dmabuf pool (`mmap` + `DMA_BUF_IOCTL_SYNC`, or `gbm_bo_map`) instead of base64-encoding them over the socket. Otherwise, or once linear buffer allocation, mapping, or import fails, frames come as base64 BGRA paints over the socket (still on X11/XWayland when an X server answers so HiDPI scaling and Vulkan stay active, falling back to Wayland when no X server answers). A fixture that opens a real browser needs access to the compositor and GPU. `IMOY_BROWSER_ENGINE_TRACE=1` logs the selected platform and frame transport. Chromium's OS process sandbox (`no_sandbox: 0`) is always enabled on Windows and macOS; on Linux, startup preflight verifies unprivileged user/PID/network namespaces (or a root-owned setuid `chrome-sandbox` helper) before enabling `no_sandbox: 0`, falling back cleanly to `no_sandbox: 1` with an explicit diagnostic and `Ready.os_sandbox = false` when the host kernel, AppArmor, or container restricts both.

If browser pages show corrupted tiles on Linux, try BGRA frames with the same display backend. Quit Rune and wait for its browser engine to exit (it allows 15 seconds for reconnection). Then run `IMOY_BROWSER_DISABLE_DMABUF=1 opencode-rune` for a DEB or RPM install. For an AppImage, replace `opencode-rune` with the path to your downloaded AppImage.

Open the same page and look for `browser: page frames over bgra` in the terminal. To restore automatic selection, quit Rune, let its engine exit, and launch it again without the variable.
