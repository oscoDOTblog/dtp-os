# dtp-os
Desktop App for Various Cool Things

Built with [Tauri v2](https://v2.tauri.app), React and TypeScript.

## Features

### Rename photos and videos by date

Pick a folder, check the new names, then rename. Photos and videos become
`YYYYMMDD_HHMMSS`, and extensions stay as they are.

<img src="docs/start.png" width="720" alt="Start screen with example names: DSC_0412.JPG becomes 20260704_183012.JPG">

<img src="docs/preview.png" width="720" alt="Preview listing each file's old name, new name and where its date came from, with a Rename 11 files button">

The date comes from the first of these that exists, and the preview shows which
one was used for each file:

1. The date taken, stored in the file by the camera
2. A date in the old file name, such as `Screenshot_20260704-183012.png`
3. The file's modified date, which can be wrong if the file was copied or edited

Good to know:

- Files that would get the same name are numbered: `_1`, `_2` and so on.
- Existing files are never replaced.
- Files already named this way are skipped, so running it again is safe.
- Subfolders, hidden files and other file types are left alone. That includes
  `.xmp` and `.aae` sidecar files, which keep their old names.
- There is no undo yet.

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
