# ZipClip

A small Windows app for looking after NVIDIA ShadowPlay (NVIDIA App) and SteelSeries Moments recordings and screenshots. It is made for people who just want to find a clip, tidy up and share.

## Install

1. Download [ZipClip-Setup.exe](https://github.com/v100evBG/ZipClip/releases/latest/download/ZipClip-Setup.exe).
2. Open it. It downloads the newest version, installs it and opens ZipClip.

While it works, Setup shows how much space FFmpeg (the video tools) and ZipClip itself will take on your PC.

Windows may warn about an unknown publisher, because ZipClip isn't signed with a paid certificate. Press **More info**, then **Run anyway**. No administrator password is needed.

ZipClip tells you when there is a new version, and **Update now** installs it. Usually only the parts that changed are downloaded. After an update, a pop-up shows what is new, and the full change log is under Settings.

## What it does

- **Library:** move the mouse over a video to skim through it, click its name to rename it, and use the buttons under it to show it in its folder or delete it. It finds videos and screenshots in your ShadowPlay folder, and you can add your SteelSeries Moments folder or any other in Settings. Search by name, game, date or tag, show only recordings or only your clips, and sort, filter and group by date, game, size, length, resolution or video format.
- **Watch:** skip back and forward, change the speed from 0.25× to 4×, step frame by frame, and go through your files without leaving full screen.
- **Trim:** drag the handles on the timeline, with the loudness of the game and microphone shown below. The handles stay where you left them. A quick cut keeps the exact quality, an exact cut starts on the very frame you chose.
- **Highlights:** the loudest moment of the game is marked on the timeline as a suggestion. If nothing clearly stands out, nothing is marked. For SteelSeries Moments clips it can use the moment that Moments saved.
- **Draw on a video:** add text, arrows, boxes and blur, and choose when each one appears. They are saved with the video in ZipClip and only drawn into the copies you make, so the original stays untouched.
- **Tags:** put your own colored tags on videos and pictures, see them in the library and filter by them.
- **Make it fit:** pick Discord's free limit or any size, and the result always stays under it. Separate sound levels for the game, the microphone and voice chat, video format, resolution, frame rate and audio tracks are there if you need them. Saved clips have the sound tracks combined into one unless you choose otherwise.
- **Share:** drag any file into Discord or copy it and paste, with no smaller copy needed if it already fits. Or get a link from [filebin.net](https://filebin.net) (no size limit, about a week), [tmpfiles.org](https://tmpfiles.org) (up to 100 MB, 10 minutes to 2 days) or [uguu.me](https://uguu.me) (up to 128 MB, 3 hours). Anyone with the link can download the file, and on filebin also delete it. **Shared links** lets you copy a link, open it in your browser, download the file again or delete a filebin upload, and keeps the expired and deleted ones apart.
- **Save a frame** as a picture, and turn HDR screenshots into normal ones.
- **Keep or delete:** go through a year, a month, a game or a size group one file at a time and swipe to decide. Nothing is deleted until the end.
- **Free up space:** the biggest files first, with a preview and the free space on your disk. Double-click one to open it.
- **Shrink old recordings:** converts them to HEVC or AV1 instead of deleting them, and can lower the resolution too. It shows roughly how many Mbps each quality gives. This lowers the quality somewhat, and the originals go to the Recycle Bin.
- **Several at once:** select files in the library to favorite, delete or make them smaller together.
- **GIF, MP3 and OGG:** save a short part as a GIF, or just the sound.
- **Stats:** space, hours of footage and your most recorded games.
- **Export to clipboard:** clips, GIFs, sound and pictures can be made just for pasting into a chat, without adding a file to your clips.
- **Favorites:** protected from every kind of cleanup.
- **Your own servers:** in Settings you can upload to another filebin server and check another GitHub repository for updates.
- **Rename** in the library, while watching or in Keep or delete, English and Bulgarian, light and dark mode, and your Windows accent color.

Deleted files go to the Recycle Bin and **Undo** brings them back. Originals are only replaced when you ask for it, and even then the old file goes to the Recycle Bin. New clips are saved in `Videos\ZipClip` unless you choose another folder. Your files never leave your PC unless you press **Get a link**. The app can also ask GitHub if there is a new version, which you can turn off in Settings.

It reads H.264, HEVC and AV1 recordings, including HDR and separate microphone tracks, and PNG, JPEG, JPEG XR and EXR screenshots. Videos that Windows can't play are converted while you watch. On the first start ZipClip checks for H.264, H.265 and AV1 support and links to downloads for anything missing.

## Keys while watching

| Key | What it does |
| --- | --- |
| Space or K | Play and pause |
| ← → | 5 seconds back or forward |
| J L | 10 seconds back or forward |
| , . | One frame back or forward |
| < > | Slower or faster |
| ↑ ↓, M | Volume, sound off |
| 0 to 9, Home, End | Jump to a part of the video |
| F, F11 or double-click | Full screen |
| I, O | Start or end the clip here |
| Page Up, Page Down | Previous or next file |

In **Keep or delete** the arrows decide, so there they only move through the video in full screen. In **Free up space** the arrows, numbers, Home and End also work only in full screen.

## Requirements

- Windows 10 or 11 (64-bit)
- An NVIDIA graphics card is used when present. Without one, the processor does the work.

## Building it yourself

You need [Node.js](https://nodejs.org), [pnpm](https://pnpm.io), [Rust](https://rustup.rs) and the Visual Studio **Desktop development with C++** workload.

```powershell
pnpm install
powershell -ExecutionPolicy Bypass -File scripts/get-ffmpeg.ps1
pnpm tauri dev      # run it
```

Checks:

```powershell
pnpm check
cd src-tauri; cargo test
```

In debug builds, set `ZIPCLIP_DATA` to an empty folder to use a throwaway profile.

## Installer and updates

`installer/` is a small program, `ZipClip-Setup.exe`. It asks GitHub for the newest release, replaces itself first if that release has a newer Setup, then downloads the ZipClip package and installs it. When ZipClip is already installed, it asks whether to update it or install it again, and keeps your settings and marks either way. An update compares the installed files with the list in the release (`ZipClip_*_files.json`) and downloads only the ones that changed. If that isn't possible, it gets the whole package. It only installs files signed with ZipClip's own key. **Update now** in the app starts the same program.

To publish a version:

1. Set the same new version in `src-tauri/Cargo.toml` and `installer/Cargo.toml`.
2. Commit and push.
3. Run `powershell -ExecutionPolicy Bypass -File scripts/release.ps1 -Publish`. Without `-Publish` it only builds the files in `release/`.

The script needs the private signing key in `%USERPROFILE%\.zipclip\update.key`. Keep a backup somewhere safe and never publish it. Without it, installed copies can't be updated.

Settings can check another GitHub repository for new versions, but only files signed with ZipClip's key are installed. For a fork, change `HOME` in `installer/src/release.rs`, `PUBLIC_KEY` in `installer/src/main.rs` and `$repo` in `scripts/release.ps1`. Settings can also point to a private repository, and its key is kept in Windows Credential Manager.

## How it is put together

| Folder | What is in it |
| --- | --- |
| `src/` | The screens (Svelte and TypeScript) |
| `src-tauri/src/library.rs` | The file index, scanning, favorites, tags, renaming |
| `src-tauri/src/moments.rs` | Reading SteelSeries Moments folders, names and details |
| `src-tauri/src/media.rs` | Everything that runs FFmpeg |
| `src-tauri/src/codecs.rs` | Checking which video formats Windows can play |
| `src-tauri/src/export.rs` | Trimming, compressing, drawing and saving frames |
| `src-tauri/src/share.rs` | Uploading and downloading shared files |
| `src-tauri/src/jxr.rs` | HDR screenshots, using Windows' own decoder |
| `installer/` | ZipClip Setup, and the code that finds new versions |
| `scripts/` | Getting FFmpeg and publishing a version |
| `src-tauri/src/win.rs` | Recycle Bin, clipboard, saved key, date formats, accent color |

## Credits

Video work is done by [FFmpeg](https://ffmpeg.org). See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

ZipClip is not affiliated with or endorsed by NVIDIA or SteelSeries. NVIDIA and ShadowPlay are trademarks of NVIDIA Corporation. SteelSeries and Moments belong to SteelSeries ApS.
