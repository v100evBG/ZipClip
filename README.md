# ZipClip

A small Windows app for looking after NVIDIA ShadowPlay (NVIDIA App) recordings and screenshots. It is made for people who just want to find a clip, tidy up and share.

> ZipClip is in development. There is no installer to download yet.

## What it does

- **Library:** finds videos and screenshots in your ShadowPlay folder. Sort, filter and group by date, game, size, length, resolution or video format.
- **Keep or delete:** go through a month, a game or a size group one file at a time and swipe to decide. Nothing is deleted until the end.
- **Free up space:** the biggest files first, with a preview.
- **Favorites:** protected from every kind of cleanup.
- **Rename**, English and Bulgarian, light and dark mode, and your Windows accent color.

Deleted files go to the Recycle Bin, and originals are never edited.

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

## How it is put together

| Folder | What is in it |
| --- | --- |
| `src/` | The screens (Svelte and TypeScript) |
| `src-tauri/src/library.rs` | The file index, scanning, favorites, renaming |
| `src-tauri/src/media.rs` | Everything that runs FFmpeg |
| `src-tauri/src/jxr.rs` | HDR screenshots, using Windows' own decoder |
| `src-tauri/src/win.rs` | Recycle Bin, date formats, accent color |

## Credits

Video work is done by [FFmpeg](https://ffmpeg.org). See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

ZipClip is not affiliated with or endorsed by NVIDIA. NVIDIA and ShadowPlay are trademarks of NVIDIA Corporation.
