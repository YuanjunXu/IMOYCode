# IMOY Desktop

从仓库根目录运行 `.\bun.ps1 run dev:desktop`。桌面端默认连接本机 IMOY 服务，详见[桌面开发说明](../../README.md)。

- `cargo run -p opencode-desktop -- --fixture apps/desktop/assets/fixture.json --scene session` runs offline against the bundled fixture.

## Shared parts

Use these; don't draw your own. When one lacks what you need, extend it in its module (and its story), never a local copy beside your feature.

| Need | Use (`opencode_ui::popover`, re-exported as `crate::popover` via `src/shell/menus/popover/`) |
|---|---|
| A menu, picker or popover | `popover`: `surface`, `place`, `scrim`, `search_row`, `List` (group headers), `option` (`Opt`), `nav` for the keys. Looks: `MENU` (actions, short choices) and `LIST` (long lists with search). |
| A popover opening and closing | `popover::place` gives it the ⌥⇧⌘K Popover knobs' entrance and exit; commits that open or close one call `popover::motion::opening` / `closing`. Story: Popover › Open and close. |
| A lit row (pointer or keys) | `popover::lit` (`p.row_active`) |
| A group's title | `popover::group_header` |
| Keycaps / a shortcut at a row's end | `opencode_ui::keycap::{cap, chord, chord_width}` (`Size::Md` 18×18 / `Size::Sm` 15×15, `Tone::Row` / `Selected` / `Quiet`) |
