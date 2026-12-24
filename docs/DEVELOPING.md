# For developers

## Build it

You need Windows 11 and [Rust](https://rustup.rs) with the Visual Studio C++ build tools.

```powershell
cargo run --release
```

To make the installer you also need [Inno Setup 6](https://jrsoftware.org/isinfo.php). The result lands in `dist\`.

```powershell
powershell -ExecutionPolicy Bypass -File installer\build.ps1
```

If linking fails with `LNK1104`, the folder path is too long. Move the project somewhere shorter or set `CARGO_TARGET_DIR` to a short path.

## Test it

```powershell
cargo test
```

This checks search, sorting, icons and settings, and runs real Windows file actions on dummy files in the temp folder. Some dummy files pass through the Recycle Bin and are taken out again.

The app tests need Python. They play clicks and keys inside the real window and then check the files on disk. The `drive` feature that makes this possible is never part of a normal build. They use dummy files too, but they do replace what is on your clipboard.

```powershell
cargo build --features drive
python tests\app\ui_test.py
python tests\app\shell_test.py
python tests\app\open_test.py
python tests\app\view_test.py
```

Useful extras:

- `cargo run --example make_icon` draws the app icon again from `src/icons.rs`.
- `cargo run --release --example search_speed -- <empty folder>` times searches.

## Where things are

| Path | What it does |
|---|---|
| `src/app/` | the window: tabs, toolbar, sidebar, file list, menus, Customize panel |
| `src/index/` | the search list: reading drives, watching for changes, matching and ranking |
| `src/shell/` | Windows itself: copy, move, delete, clipboard, right-click menu, thumbnails, sharing |
| `src/icons.rs`, `src/theme.rs` | icons, drawn as SVG, and colors |
| `src/settings.rs` | what is saved between runs |
| `src/takeover.rs` | the switch that makes Windows open folders here |
| `src/window.rs` | the glass effect, window frame and single window |
| `installer/` | the installer |

## How it works

- **Drawing:** [egui](https://github.com/emilk/egui) with OpenGL. There is no web browser inside. Only visible rows are drawn, so a folder with 20,000 items scrolls like a small one.
- **Changes in one place:** drawing code never changes anything itself. It queues an `Act`, and all acts run at the end of the frame in `src/app/mod.rs`.
- **Slow work in the background:** listing folders, reading thumbnails, searching and file actions run on other threads and send a `Msg` back.
- **Search:** each drive has one compact list of names in memory. It is saved with a checksum, loaded at start, compared with the drive in the background, and kept current with `ReadDirectoryChangesW`. No administrator rights and no service are needed.
- **Opening folders:** the switch writes `open` and `explore` for `Directory` and `Drive`, and for the File Explorer button, under `HKEY_CURRENT_USER\Software\Classes`. What was there before is kept in `HKEY_CURRENT_USER\Software\RustExplorer` and put back when it is switched off. `"Rust Explorer.exe" --folders off` does the same from a terminal. Test builds use `HKEY_CURRENT_USER\Software\RustExplorerTest` instead.
- **"Show in folder":** Windows opens the folder, then looks for a window in `IShellWindows` that can select the files. `src/shell/reveal.rs` signs up there for a few seconds after a folder came from outside.
- **File actions:** `IFileOperation`, the same Windows part that File Explorer uses, so conflicts, progress and permissions look familiar.

## Make a release

1. Change `version` in `Cargo.toml` and run `cargo build` once so `Cargo.lock` follows.
2. Commit and push to `main`.

GitHub then builds the installer and publishes it as a release. It does nothing if that version was already released. The steps are in `.github/workflows/release.yml`.
