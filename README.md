# dtp-os
Desktop App for Various Cool Things

Built with [Tauri v2](https://v2.tauri.app), React and TypeScript.

## Features

### Rename photos and videos by date

Pick a folder, check the new names, then rename. Photos become
`IMG_YYYYMMDD_HHMMSS` and videos become `VID_YYYYMMDD_HHMMSS`. Extensions stay
as they are.

| Before | After |
| --- | --- |
| `DSC_0412.JPG` | `IMG_20260704_183012.JPG` |
| `MVI_0413.MP4` | `VID_20260704_183145.MP4` |

The date comes from the first of these that exists, and the preview shows which
one was used for each file:

1. The date taken, stored in the file by the camera
2. A date in the old file name, such as `Screenshot_20260704-183012.png`
3. The file's modified date, which can be wrong if the file was copied or edited

Good to know:

- Files taken in the same second are numbered: `_1`, `_2` and so on.
- Existing files are never replaced.
- Files already named this way are skipped, so running it again is safe.
- Subfolders, hidden files and other file types are left alone. That includes
  `.xmp` and `.aae` sidecar files, which keep their old names.
- There is no undo yet.

## Development

You need [Node.js](https://nodejs.org), [Rust](https://rustup.rs) and the
[Tauri system dependencies](https://v2.tauri.app/start/prerequisites/) for your
platform.

```sh
npm install
npm run tauri dev      # run the app
npm run tauri build    # build an installer

cd src-tauri && cargo test
```
