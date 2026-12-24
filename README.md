<img src="assets/icon.png" width="72" alt="" align="left">

# Rust Explorer

A clean, fast file manager for Windows 11, written in Rust.
<br clear="left">

> [!IMPORTANT]
> **This is an unofficial personal project. It is not made by, approved by, or connected to Microsoft.**
> It was made to test Claude Opus 5.6 and for personal use. It may have bugs, comes with no guarantee, and won't get regular updates. Keep backups of files that matter to you. [Full disclaimer](#disclaimer)

![Rust Explorer showing a folder with the details pane open](docs/pictures/main.png)

## What it does

- **Feels familiar.** Tabs, the toolbar and the right-click menu are where you expect them.
- **Remembers each folder.** Every folder keeps its own icon size and layout.
- **Finds files as you type.** It keeps its own list of file names, so searching about 1.6 million items took 3 to 50 ms on the PC it was made on.
- **Has a tidy sidebar.** Your folders, your pins and your drives, each shown once.
- **Looks the way you like.** Eight themes, transparency, a background picture, and a color for any folder.
- **Shows code files clearly.** Rust, Python, TypeScript and many more have their own icons.
- **Can open your folders.** One switch makes Win+E, the desktop and other programs open folders here instead of in File Explorer. [How to turn it on](docs/GUIDE.md#instead-of-file-explorer)
- **Is careful with your files.** Delete always goes to the Recycle Bin, and Ctrl+Z undoes a move, copy, rename or delete.

| | |
|---|---|
| ![Background picture and colored folders](docs/pictures/background.png) | ![The Customize panel](docs/pictures/customize.png) |
| ![Search results](docs/pictures/search.png) | ![Light theme with the details list](docs/pictures/light.png) |

## Install

You need Windows 11 on a 64-bit Intel or AMD PC. Nothing else has to be installed first.

1. Open the [latest release](https://github.com/ItzOverWolf/rust-explorer/releases/latest).
2. Download `RustExplorerSetup-….exe` and run it.
3. Start **Rust Explorer** from the Start menu.

It installs only for you and doesn't need administrator rights.

**"Windows protected your PC"?** That appears because the installer isn't signed with a paid certificate. If you downloaded it from this page and trust it, choose **More info**, then **Run anyway**. You can also [build it yourself](docs/DEVELOPING.md).

**To update,** run a newer installer. Your settings stay.

**To remove it,** go to **Settings > Apps > Installed apps > Rust Explorer > Uninstall**. File Explorer itself is never changed, and folders open in it again. Your settings stay in `%LOCALAPPDATA%\RustExplorer`; delete that folder to remove them too.

## Learn more

- [User guide](docs/GUIDE.md): search, shortcuts, customizing and fixing problems
- [For developers](docs/DEVELOPING.md): building, testing and how it works

## Known limits

- Control Panel, This PC, phones, zip files and the "Open" and "Save" windows of other programs stay with File Explorer.
- The Network page opens in File Explorer.
- Windows doesn't let apps adjust its frosted blur. The blur slider only affects your background picture.
- Dragging to and from other programs, USB sticks, network folders and several screens have had little or no testing.

## Disclaimer

Rust Explorer is an unofficial, personal project.

- It is not made, approved or supported by Microsoft, and has no connection to Microsoft. Windows and File Explorer are trademarks of Microsoft.
- It was made to test Claude Opus 5.6 and for personal use.
- It may have bugs. It comes as it is, with no guarantee of any kind, and you use it at your own risk.
- Don't expect regular updates, fixes or support.

## License

No license has been chosen yet. You can read the code, but please ask before reusing it.
