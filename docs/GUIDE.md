# User guide

[Search](#search) · [Moving around](#moving-around) · [Icon size and layout](#icon-size-and-layout) · [Working with files](#working-with-files) · [Customizing](#customizing) · [Instead of File Explorer](#instead-of-file-explorer) · [Shortcuts](#shortcuts) · [Fixing problems](#fixing-problems)

## Search

Click the search box or press **Ctrl+F** and start typing. **In this folder** and **Everywhere** switch where it looks.

On the first start it reads your drives, which usually takes under half a minute. The bottom right corner shows when search is ready. After that it's ready as soon as the app opens, and it notices new and deleted files by itself.

| Type | To find |
|---|---|
| `trip photos` | names with both words, in any order |
| `"summer trip"` | that exact phrase |
| `*.png` | names that fit a pattern (`*` is anything, `?` is one letter) |
| `ext:rs;toml` | files with these endings |
| `type:video` | a kind of file: `image`, `video`, `audio`, `document`, `code`, `archive`, `app`, `font` or `3d` |
| `folder:` or `file:` | only folders, or only files |
| `!draft` | leaves out names with this word |
| `photos\beach` | "beach" inside a folder named "photos" |

You can combine them: `type:image !draft beach`.

Search looks at names, not at what is inside files. It skips the Recycle Bin, other people's user folders and protected system folders. Network and Linux folders aren't in the list, so searching those takes longer.

## Moving around

- **Start:** the app opens in Home. To get your tabs back as well, tick **Reopen my tabs next time** at the bottom of Customize.
- **Tabs:** drag to reorder, middle-click to close, right-click for more. Middle-click a folder to open it in a new tab.
- **Address bar:** click a folder name to jump there, or click the empty part to type a path.
- **Pinned:** drag a folder onto **Pinned** in the sidebar, or right-click it and choose **Pin to sidebar**.
- **Drives:** right-click a drive and choose **Nickname** to tell two drives called "New Volume" apart. This changes the name only inside Rust Explorer.

## Icon size and layout

Hold **Ctrl** and turn the mouse wheel to make icons bigger or smaller, one small step at a time. The **View** menu has the named sizes and layouts.

Rust Explorer remembers this for each folder. Changing one folder leaves all others as they are, and it stays that way when you rename or move the folder.

To change every folder you haven't adjusted yourself, set up one folder the way you like and choose **View > Make this the default**.

## Working with files

- Dragging moves files on the same drive and copies them to another drive. Hold **Ctrl** to copy or **Shift** to move.
- Files dragged in from other programs are copied. Hold **Shift** to move them.
- Delete always goes to the Recycle Bin. **Ctrl+Z** brings the files back.
- If a file with the same name exists, Windows asks what to do.
- **More options from Windows** at the bottom of the right-click menu opens the full Windows menu, with entries other programs added.

## Customizing

Press the palette button, or **Ctrl+,**.

- **Theme, accent color, window color:** pick a theme, then change its colors if you like.
- **See-through:** how much shows through the window. **Frosted** blurs what is behind, **Wallpaper** uses a soft tint from your wallpaper, **Clear** doesn't blur.
- **Background picture:** choose a picture, then dim or blur it so names stay easy to read.
- **Folder colors:** set a color for most folders here. Right-click a single folder to give it its own.
- **Text size, compact rows, file name extensions, hidden items** are at the bottom.

## Instead of File Explorer

Folders keep opening in File Explorer until you change it: open Customize, scroll down to **Windows** and tick **Open folders in Rust Explorer**. Untick it to switch back.

While it is on, these open in Rust Explorer:

- folders and drives you open from the desktop, the Start menu or another program
- **Win+E** and the File Explorer button in the Start menu or on the taskbar
- "Show in folder" in browsers and other programs, with the file selected

A folder that is already open in a tab is shown again instead of opened twice.

These stay with File Explorer: Control Panel, This PC, phones, zip files, the "Open" and "Save" windows of other programs, and programs that start File Explorer directly.

This changes settings for your Windows user only. Uninstalling Rust Explorer switches it back.

## Shortcuts

| Keys | What they do |
|---|---|
| Ctrl+T, Ctrl+W | New tab, close tab |
| Ctrl+Tab, Ctrl+Shift+Tab | Next tab, previous tab |
| Ctrl+F or F3 | Search |
| Ctrl+L or Alt+D | Type an address |
| Alt+Left, Alt+Right, Alt+Up | Back, forward, up one folder |
| Ctrl+C, Ctrl+X, Ctrl+V | Copy, cut, paste |
| Ctrl+Z | Undo |
| F2, Delete | Rename, move to the Recycle Bin |
| Ctrl+Shift+N | New folder |
| Ctrl+Shift+C | Copy the path |
| Ctrl+Enter | Open in a new tab |
| Alt+Enter | Properties |
| Ctrl+A, Esc | Select all, select nothing |
| Ctrl+wheel | Bigger or smaller icons in this folder |
| F5 | Refresh |
| Ctrl+, | Customize |

Typing letters jumps to the first name that starts with them.

## Fixing problems

- **Start fresh:** close the app and delete `%LOCALAPPDATA%\RustExplorer`. That folder holds only settings and the search list, never your files.
- **It closed by itself:** the reason is saved in `%LOCALAPPDATA%\RustExplorer\crash.txt`. It can contain folder names, so read it before you share it.
- **Folders don't open at all:** this can happen if the program file was deleted without uninstalling. Install Rust Explorer again, then untick **Open folders in Rust Explorer** or uninstall it. Until then, press Win+R and type `explorer C:\`, which always opens File Explorer.
- **Search misses a file:** check that **Everywhere** is on, and that the bottom right corner says search is ready.
