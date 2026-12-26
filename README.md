# ZipClip

A small Windows app for looking after NVIDIA ShadowPlay (NVIDIA App) recordings and screenshots. It is made for people who just want to find a clip, tidy up and share.

> ZipClip is in development. There is no installer to download yet.

## What it does

- **Library:** finds videos and screenshots in your ShadowPlay folder. Search by name, game or date, show only recordings or only your clips, and sort, filter and group by date, game, size, length, resolution or video format.
- **Trim:** drag the handles on the timeline. A quick cut keeps the exact quality, an exact cut starts on the very frame you chose.
- **Make it fit:** pick Discord's free limit or any size, and the result always stays under it. Separate sound levels for the game and the microphone, video format, resolution, frame rate and audio tracks are there if you need them.
- **Share:** drag any file into Discord or copy it and paste, with no smaller copy needed if it already fits. Or get a [filebin.net](https://filebin.net) link with one click. Anyone with the link can download or delete the file, and it expires after about a week.
- **Save a frame** as a picture, and turn HDR screenshots into normal ones.
- **Keep or delete:** go through a month, a game or a size group one file at a time and swipe to decide. Nothing is deleted until the end.
- **Free up space:** the biggest files first, with a preview and the free space on your disk.
- **Favorites:** protected from every kind of cleanup.
- **Rename**, English and Bulgarian, light and dark mode, and your Windows accent color.

Deleted files go to the Recycle Bin and **Undo** brings them back. Originals are never edited. New clips are saved in `Videos\ZipClip` unless you choose another folder. Your files never leave your PC unless you press **Get a link**. The app can also ask GitHub if there is a new version, which you can turn off in Settings.

It reads H.264, HEVC and AV1 recordings, including HDR and separate microphone tracks, and PNG, JPEG, JPEG XR and EXR screenshots. Videos that Windows can't play are converted while you watch.

## Requirements

- Windows 10 or 11 (64-bit)
- An NVIDIA graphics card is used when present. Without one, the processor does the work.

## Building it yourself

You need [Node.js](https://nodejs.org), [pnpm](https://pnpm.io), [Rust](https://rustup.rs) and the Visual Studio **Desktop development with C++** workload.

```powershell
pnpm install
powershell -ExecutionPolicy Bypass -File scripts/get-ffmpeg.ps1
pnpm tauri dev      # run it
pnpm tauri build    # make the installer
```

Checks:

```powershell
pnpm check
cd src-tauri; cargo test
```

In debug builds, set `ZIPCLIP_DATA` to an empty folder to use a throwaway profile.

Updates are looked up in the GitHub repository named by `HOME` in `src-tauri/src/updates.rs`. It is empty for now, so the check has nowhere to look. Settings can point to a private repository instead, and its key is kept in Windows Credential Manager.

## How it is put together

| Folder | What is in it |
| --- | --- |
| `src/` | The screens (Svelte and TypeScript) |
| `src-tauri/src/library.rs` | The file index, scanning, favorites, renaming |
| `src-tauri/src/media.rs` | Everything that runs FFmpeg |
| `src-tauri/src/export.rs` | Trimming, compressing and saving frames |
| `src-tauri/src/share.rs` | Uploading to filebin.net |
| `src-tauri/src/jxr.rs` | HDR screenshots, using Windows' own decoder |
| `src-tauri/src/updates.rs` | Checking GitHub for a new version |
| `src-tauri/src/win.rs` | Recycle Bin, clipboard, saved key, date formats, accent color |

## Credits

Video work is done by [FFmpeg](https://ffmpeg.org). See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

ZipClip is not affiliated with or endorsed by NVIDIA. NVIDIA and ShadowPlay are trademarks of NVIDIA Corporation.
