# Third-party software

## FFmpeg

The ZipClip installer includes FFmpeg as separate programs (`ffmpeg.exe`, `ffprobe.exe` and their DLLs). ZipClip starts them as external processes and does not link to them.

- Licence: GNU General Public License, version 3. The full text is installed next to the programs as `LICENSE.txt`.
- Build: `ffmpeg-n8.1-latest-win64-gpl-shared-8.1`, unmodified, from <https://github.com/FFmpeg-Builds/FFmpeg-Builds>
- Source code: <https://github.com/FFmpeg/FFmpeg> (branch `release/8.1`). The build scripts are in the build repository above.

FFmpeg is a trademark of Fabrice Bellard, originator of the FFmpeg project.

## Libraries

ZipClip is built with Tauri, Svelte, Lucide icons, SQLite and other open-source packages. Exact versions are listed in `src-tauri/Cargo.lock`, `installer/Cargo.lock` and `pnpm-lock.yaml`.
