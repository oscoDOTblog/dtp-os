# dtp-os
Desktop App for Various Cool Things

Built with [Tauri v2](https://v2.tauri.app), React and TypeScript.

## Features

### Rename photos and videos by date

Pick a folder, check the new names, then rename. Photos and videos become
`YYYYMMDD_HHMMSS`, and extensions stay as they are.

<img src="docs/start.png" width="720" alt="Start screen titled Rename by date, with a Choose a folder button and example names">

<img src="docs/preview.png" width="720" alt="Preview of a folder with a tick box, old name, new name and date source for each file, and a Rename 11 files button">

**Dates.** The date comes from the first of these that exists, and the preview
shows which one was used:

1. The date taken, stored in the file by the camera
2. A date in the old file name, such as `Screenshot_20260704-183012.png`
3. The file's modified date. This is often the day a file was copied or
   downloaded, so these files start unticked. The app can't read the date
   taken from `.avi`, `.wmv` and `.mts` videos, so most of them end up here.

**Files that belong together** get the same name: the photo and video of a Live
Photo, a RAW and its JPEG, and `.xmp` or `.aae` files that hold a photo's edits.
They need to share their old name and be taken within 5 seconds of each other. If
one has no date taken, it follows the other. Any other files from the same second are numbered `_1`, `_2` and so on.

**Videos from another time zone.** Most cameras save a video's time in UTC. If
the folder has any of these, the app asks where they were taken and works out
the local time. The answer applies to the whole folder.

**Undo.** The start screen lists your last 10 renames, and you can undo them even
after closing the app.

Good to know:

- Existing files are never replaced.
- Files already named this way are skipped, so running it again is safe.
- Subfolders, hidden files and other file types are left alone.
- Files that can't be read are listed and left as they are.
- Don't use it on folders managed by Lightroom, Capture One or a similar app.
  They lose track of files that are renamed outside the app.

## Run it on macOS

1. Install Apple's command line tools:

   ```sh
   xcode-select --install
   ```

2. Install [Node.js](https://nodejs.org) 22.12 or newer and
   [Rust](https://rustup.rs). If you already have Rust, run `rustup update`.

3. Get the code and start the app. The first start takes a few minutes while
   Rust compiles.

   ```sh
   git clone https://github.com/oscoDOTblog/dtp-os
   cd dtp-os
   npm install
   npm run tauri dev
   ```

To install it like any other app, build it and copy it to Applications:

```sh
npm run tauri build -- --bundles app
cp -R src-tauri/target/release/bundle/macos/dtp-os.app /Applications/
```

macOS may ask for permission the first time you pick a folder in Desktop,
Documents or Downloads.

The app isn't signed or notarized with an Apple developer account. That's fine
on the Mac that built it, but macOS will block a copy downloaded on another Mac.

## Development

On Windows or Linux, install the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) first.

```sh
npm install
npm run tauri dev      # run the app
npm run tauri build    # build an installer

cd src-tauri && cargo test
```

The look follows the `sao-motion-lab-web` skill from
[osco-skills](https://github.com/oscoDOTblog/osco-skills). Its colors and fonts are
in `src/motion-lab-tokens.css`.
