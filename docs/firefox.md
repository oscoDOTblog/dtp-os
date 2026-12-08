# Firefox: one-time setup for an unlisted (self-distributed) build

Release Firefox only keeps **signed** add-ons installed. An **unlisted** add-on is signed by Mozilla but never appears on addons.mozilla.org (AMO): you get a `.xpi` file and install it yourself. Review is automated, so signing normally takes seconds to a couple of minutes.

For quick testing without signing, see [Firefox in the README](../README.md#firefox) (`about:debugging` temporary load or `npx web-ext run`).

## Prerequisites

- Firefox 140 or newer (the manifest's `strict_min_version`)
- Node.js with `npx` (for Mozilla's [`web-ext`](https://github.com/mozilla/web-ext) CLI; nothing gets added to the repo)

## One-time setup

### 1. Create an AMO developer account

1. Go to <https://addons.mozilla.org/developers/> and sign in with a Mozilla account (or create one).
2. Accept the developer agreement when prompted the first time you open the Developer Hub.

### 2. Create API credentials

1. Open <https://addons.mozilla.org/developers/addon/api/key/> (**Developer Hub → Tools → Manage API Keys**).
2. Click **Generate new credentials**.
3. Copy both values:
   - **JWT issuer** → your API key (looks like `user:12345678:123`)
   - **JWT secret** → your API secret (a long hex string; shown once)

### 3. Store the credentials outside the repo

Never commit these. Add them to your shell profile (e.g. `~/.zshrc`) or a password manager:

```sh
export WEB_EXT_API_KEY="user:12345678:123"
export WEB_EXT_API_SECRET="…"
```

`web-ext` reads these variables automatically, so they never need to be typed on the command line. Reload your shell (`source ~/.zshrc`) afterwards.

### 4. (Optional) Lint before the first upload

From the repo root:

```sh
npx web-ext lint
```

Warnings (e.g. the Chrome-only `offscreen` permission, `innerHTML` use) are fine for an unlisted build. **Errors** must be fixed before AMO will sign.

## Sign and install

From the repo root:

```sh
npx web-ext sign --channel=unlisted
```

- `web-ext` packages the folder (skipping the dev files listed in `web-ext-config.mjs`), uploads it, waits for the automated review, and downloads the signed file to `web-ext-artifacts/` (git-ignored).
- The **first** upload registers the add-on ID `dtp-os@dtp-os` (from `browser_specific_settings.gecko.id` in `manifest.json`) to your AMO account. Keep that ID unchanged forever, or Firefox will treat future builds as a different add-on.

Install the result:

1. Drag the `.xpi` from `web-ext-artifacts/` onto a Firefox window, **or** open `about:addons` → gear icon → **Install Add-on From File…**.
2. Approve the permissions prompt.
3. Open a new tab and choose **Keep changes** so the dtp-os new-tab page applies.
4. In `about:addons` → **dtp-os** → **Permissions**, confirm access to all websites is on (needed for Copy Section, Emoji Autocomplete, Bandcamp, Twitch, and YouTube tools).

## Releasing updates

1. Bump `version` in `manifest.json` (e.g. `1.2.0` → `1.2.1`). AMO rejects any version number it has already seen, even one that failed review.
2. Commit, then run `npx web-ext sign --channel=unlisted` again.
3. Install the new `.xpi` the same way. Firefox upgrades in place and keeps your settings and wallpapers.

Unlisted builds don't auto-update unless you host an update manifest and add `browser_specific_settings.gecko.update_url`. For a personal install, reinstalling by hand is simpler.

## Troubleshooting

| Symptom | Fix |
|---|---|
| `sign` times out or says the version is **awaiting review** | A submission was flagged for manual review (most likely trigger: the vendored Twitch ad-block engine). Wait for the email from AMO, or download the signed file later from the Developer Hub. The command can be re-run once approved. |
| `Version … already exists` | Bump `version` in `manifest.json`. |
| `Duplicate add-on ID found` | The `gecko.id` is registered to another account. Change it once (e.g. `dtp-os@<your-handle>`) and keep it from then on. |
| Missing `data_collection_permissions` error | Already set in `manifest.json` (`required: ["none"]`). Revisit before any public listing. |
| Unauthorized / 401 | Check that `WEB_EXT_API_KEY` / `WEB_EXT_API_SECRET` are exported in the current shell, or generate fresh credentials. |
| "This add-on could not be installed because it has not been verified" | You installed an unsigned zip from `web-ext build`. Use the signed `.xpi` from `web-ext sign`, or use Developer Edition / Nightly with `xpinstall.signatures.required = false`. |

## How the Firefox build differs from Chrome

The same folder serves both browsers. See the commit that added Firefox support for details:

- **Background:** Chrome reads `background.service_worker`; Firefox reads `background.scripts` (a DOM-backed event page).
- **Bandcamp MP3 tagging / album ZIP:** Chrome uses an offscreen document; Firefox loads `bandcamp-download.html` in a hidden iframe on the background page (`js/lib/bandcampDownload.js`).
- **Optional cookies permission:** requested synchronously from the click so Firefox keeps the user gesture (`js/lib/videodlCookieSync.js`).
