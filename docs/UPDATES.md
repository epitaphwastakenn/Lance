# Releases and automatic updates

Lance 1.0.0 and later update themselves from the GitHub releases of this repository. This document describes what users see, how the updater works, how to publish a release, the `deps-1` dependency mirror and the security model.

The engine side lives in `crates/lance-core/src/updater.rs` and `updater/` (`release.rs`, `download.rs`, `hash.rs`, `apply.rs`, `state.rs`), with HTTP in `winhttp.rs`. The installer is `installer/LanceSetup`. The IPC methods and fields (`getUpdate`, `checkUpdates`, `installUpdate`, `updateChanged`, `UpdateInfo`) are in [`IPC.md`](IPC.md#updates).

## Contents

- [What users see](#what-users-see)
- [How it works](#how-it-works)
- [Versions and the changelog](#versions-and-the-changelog)
- [Publishing a release](#publishing-a-release)
- [The deps-1 mirror](#the-deps-1-mirror)
- [Fixing or pulling a release](#fixing-or-pulling-a-release)
- [Security model](#security-model)
- [Testing updates](#testing-updates)
- [Files and logs](#files-and-logs)

## What users see

- **Settings > General > Updates** shows the current version, the last check and the update state, with **Check for updates**, **Update now**, **Skip this version**, **What's new in this version** and **Release page** where they apply.
  - **Check for new versions** (on by default): with it off, Lance makes no update requests at all.
  - **Automatic updates** (on by default): downloads new versions in the background and installs them the next time Lance starts. With it off, Lance only announces a new version; **Update now** still downloads and installs it.
- When a version is available, downloading, ready or failed, the window shows an update notice, and the tray menu gets **Update to x.y.z**.
- **What's new** (bottom of the sidebar) shows the changes of every version from the `CHANGELOG.md` built into `Lance.exe`, in English or, when the interface is in Portuguese, the `### pt-BR` text where a version has one. It opens by itself once after Lance was updated to a newer version, and it has **Update now** when a newer version is available.
- An update never installs while a recording is running, a clip is being saved, or the voice test or wake word calibration is on. Downloads pause during those too.
- Settings, clips, recordings and hotkeys are kept. The installed copy keeps its shortcuts and start-with-Windows choice; a portable copy is updated in its own folder without shortcuts or registry entries.

## How it works

### Install mode

The engine decides at start what it may do, from the files next to `lance-core.exe`:

| Mode | Detected by | Can install updates |
|---|---|---|
| `installed` | `Uninstall Lance.exe` (or the legacy `Desinstalar Lance.exe`) | yes |
| `portable` | `Uninstall.cmd` or `uninstall.ps1` (or the legacy `Desinstalar.cmd` / `desinstalar.ps1`) | yes, with `/PORTABLE` |
| `dev` | anything else, and every debug build | no: it checks and reports, but never downloads or installs |

### Checking

- The engine calls `GET https://api.github.com/repos/epitaphwastakenn/Lance/releases/latest`, unauthenticated, with the `User-Agent` `Lance-Updater` and the previous `ETag` (`If-None-Match`), so an unchanged answer is a `304`.
- The first check is 60 seconds after the engine starts, or later if the last check was less than 30 minutes ago. Then it checks every 6 hours, with ±10% jitter. **Check for updates** checks at once (at most once a minute).
- Network errors back off 15 minutes, then 1 hour, then the normal interval. A GitHub rate limit (`403`/`429`) waits until the reset time GitHub reports, or the `Retry-After` value.
- A release is used only if it is not a draft or prerelease, its tag is exactly `v<major>.<minor>.<patch>`, its version is newer than the running one and not the skipped one, and it has uploaded `Lance-Setup.exe` and `SHA256SUMS.txt` assets. Otherwise it is ignored. `releases/latest` never returns drafts or prereleases.
- The engine downloads `SHA256SUMS.txt` (at most 64 KB) and takes the SHA-256 listed for `Lance-Setup.exe`. When GitHub also reports a `digest` for the asset, the two must agree, or the release is rejected until it changes.
- The release body (at most 16 KB) becomes the notes shown for a version that is not installed yet.
- If the latest release disappears or turns into a prerelease or draft, any download of it is deleted.

### Downloading

- With **Automatic updates** on, the installer downloads into `%LOCALAPPDATA%\Lance\updates\Lance-Setup-<version>.exe`, paced at 4 MiB/s. **Update now** downloads without pacing.
- The download needs the installer size plus 512 MB of free space. An interrupted download resumes with an HTTP `Range` request; a partial file is kept for up to 14 days.
- The file must have exactly the size in the release and the SHA-256 from `SHA256SUMS.txt`, or it is deleted. A version that fails the check is downloaded at most 3 times per UTC day.
- Before the installer runs, its SHA-256 is checked again.

### Installing

Two triggers:

- **At start.** When the engine starts without the Lance window open (for example from the start-with-Windows entry at sign-in), and a verified installer for a newer version is ready, it starts the installer and exits before the tray, hotkeys and capture start. Both **Check for new versions** and **Automatic updates** must be on. Automatic installs of one version are limited to 2 attempts, at least 24 hours apart.
- **Update now** (window, What's new, tray). It downloads first if needed, then installs. It resets the attempt count for that version. If the window is open, it closes without the close-to-tray prompt and opens again after the update.

In both cases the engine starts the installer, detached from itself, with:

```
Lance-Setup.exe /UPDATE /WAITPID=<engine pid> /RELAUNCH=core[,ui] /RESULT=%LOCALAPPDATA%\Lance\updates\result-<id>.json [/PORTABLE] /D=<program folder>
```

Once an install has started, new clips, recordings, voice tests and calibrations are refused, and the engine exits after any clip or recording already in progress has finished (at most 10 minutes). If the updates folder is inside the program folder, the installer is first copied to `%TEMP%\Lance-Update-<id>.exe`.

The installer then:

1. waits up to 660 seconds for the engine to exit, and gives up with "busy" (exit code 4) without touching anything if it does not;
2. checks that the folder holds Lance and refuses a version that is older than or the same as the installed one;
3. verifies the SHA-256 of its own embedded payload;
4. closes any Lance still running from the folder (and fails with "busy" if it cannot), moves the old folder aside, extracts the new one and carries over files that are not part of the package;
5. recreates the Start menu and desktop shortcuts and the start-with-Windows entry only if they already pointed at that folder, and refreshes the Apps entry (none of this for `/PORTABLE`, which keeps the portable uninstall scripts instead);
6. on any error, restores the old folder, shortcuts and registry values;
7. writes the result file and starts `lance-core.exe --background`, or `lance-core.exe --open-ui` when the window was open.

The next engine start reads the result. Success shows "Updated to x.y.z" in the tray tooltip and in Settings for 24 hours, and deletes the installer. A result whose version is not the one that was being installed counts as a failure and is not retried. A failure keeps the downloaded installer for **Update now** to retry. An engine that starts while the installer is still running (from the Start menu, the Run entry or the window) waits up to 5 seconds and otherwise exits, and the window does not start an engine while the installer's mutex exists.

Installer exit codes: `0` ok, `1` failed, `2` cancelled, `3` partial (uninstall), `4` busy, `5` wrong target, older or same version, `6` another installer is running, `7` bad arguments, `9` test environment error. The installer log is `%TEMP%\Lance-Setup.log`.

There is no health check after the new version starts. If a new version installs correctly but then does not work, install the previous `Lance-Setup.exe` from the Releases page by hand (the installer refuses downgrades only in `/UPDATE` mode), and publish a fixed newer version.

### Cleanup

At start the engine forgets downloads and attempts for versions up to the running one, and deletes installers it no longer needs, partial files for other versions, and result files older than 30 days.

## Versions and the changelog

- The version of Lance is `version` in `[workspace.package]` of the root `Cargo.toml`. Every crate inherits it, `ui/Lance/Lance.csproj` and the installer project read it from `Cargo.toml` at build time, and `lance-core.exe --version` prints it. Tags are `v<x.y.z>`; versions have exactly three numbers, without suffixes.
- `CHANGELOG.md` at the repository root is the only changelog. Each version is a `## [x.y.z] - YYYY-MM-DD` section of English bullets, optionally followed by a `### pt-BR` subsection with the Portuguese text. New changes go under `## [Unreleased]`, which is never shown to users.
- The same file is embedded in `Lance.exe` for What's new, copied into the package, and turned into the release notes by `tools/release-notes.ps1`.

## Publishing a release

Releases are made only by the `release` workflow (`.github/workflows/release.yml`). It uses only the workflow's own `GITHUB_TOKEN`.

1. Make sure `## [Unreleased]` in `CHANGELOG.md` lists the changes, in English, with an optional `### pt-BR` subsection.
2. Set the version:

   ```powershell
   powershell -ExecutionPolicy Bypass -File tools\set-version.ps1 1.1.0
   ```

   It writes the version into `Cargo.toml` and the workspace entries of `Cargo.lock`, and inserts `## [1.1.0] - <today>` under `## [Unreleased]`, so the unreleased entries become the new version's. It refuses a version that is not greater than the current one (unless `-force`), an empty `[Unreleased]` section and an existing section for that version, and it restores the files if `cargo metadata --locked` fails afterwards. `-date YYYY-MM-DD` sets another date.
3. Review the changelog, commit and push.
4. Tag and push the tag:

   ```powershell
   git tag v1.1.0
   git push origin v1.1.0
   ```

The workflow then, on a Windows runner:

1. runs `tools/release-notes.ps1`, which fails unless `Cargo.toml`, every workspace entry in `Cargo.lock` and the tag agree, `Lance.csproj` does not hard-code a version, and `CHANGELOG.md` has a non-empty section with bullets for that version;
2. downloads the dependencies with `tools/fetch-deps.ps1` (mirror first, SHA-256 checked) and makes sure the `deps-1` mirror is complete;
3. runs the tests that do not need a GPU: `lance-ipc`, the updater and i18n unit tests of `lance-core`, the `update` integration test and the `lance-voice` parser tests;
4. builds the package and the installer with `tools/package.ps1 -installer`;
5. creates `Lance-Setup.exe`, `Lance-<x.y.z>-portable.zip` and `SHA256SUMS.txt` with `tools/release-assets.ps1`, which also checks that `Lance.exe` and `Lance-Setup.exe` carry the release version;
6. creates a draft release titled `Lance <x.y.z>` with those notes, uploads the three files and publishes it. It is marked as the latest release only when its tag is the highest `v*` tag;
7. checks the size and state of each published asset, downloads `Lance-Setup.exe` and `SHA256SUMS.txt` back and compares their SHA-256.

Installed copies find the release at their next check, so within about 6 hours for copies that are running.

Do not create or publish the release by hand before the workflow. If a run fails, fix the cause and run the workflow again from **Actions > release > Run workflow** with the tag. A release that is already published with assets is only replaced when **force** is ticked. Replacing assets changes the published SHA-256, so copies that had downloaded the old file discard it and download the new one.

## The deps-1 mirror

`tools/fetch-deps.ps1` downloads four pinned archives: the FFmpeg LGPL build, the Vosk runtime, `vosk-model-small-pt-0.3` and `vosk-model-small-en-us-0.15`. For each one it tries `https://github.com/epitaphwastakenn/Lance/releases/download/deps-1/<file>` first and then the original URL, and keeps a file only if its SHA-256 matches the hash pinned in the script. `-noMirror` skips the mirror, and `-mirror <url>` points at another one.

`deps-1` is a prerelease of this repository titled "Build dependencies (mirror)". It is not a Lance release, `releases/latest` never returns it, and the updater ignores it. The release workflow keeps it complete: after `fetch-deps.ps1 -stage <folder>` has gathered the verified files, the workflow creates `deps-1` if it does not exist, or uploads the files it is missing. The workflow also caches `third_party/_downloads` between runs.

The mirror matters because dated FFmpeg builds disappear upstream after a few weeks. The workflow can only fill the mirror while the original URL still works, or from its cache. When an upstream file is already gone and the mirror lacks it, a maintainer can upload it once from a copy whose hash was verified (for example `third_party\_downloads` of a clone that ran `fetch-deps.ps1` earlier):

```powershell
powershell -ExecutionPolicy Bypass -File tools\fetch-deps.ps1 -stage C:\deps-1
gh release upload deps-1 (Get-ChildItem C:\deps-1 -File).FullName --clobber
```

To change a dependency, update its URL and SHA-256 in `tools/fetch-deps.ps1` (and `third_party/licenses/ffmpeg/build.json` for FFmpeg). The new file name is added to `deps-1` by the next release run.

## Fixing or pulling a release

- **A bad release.** Publish a fixed, higher version. Clients never downgrade.
- **Stopping a release from spreading.** Delete the release or mark it as a prerelease. `releases/latest` then returns the previous release, which is not newer than what updated copies run, so they stay where they are; copies that had downloaded the pulled version delete the download. Copies that already installed it stay on it until a higher version is published.
- **Replacing the files of a release.** Use the workflow with **force**. Do not edit assets by hand: `Lance-Setup.exe` and `SHA256SUMS.txt` must come from the same run.
- **Skipping a version** is up to each user (Settings > General > Updates > **Skip this version**).

## Security model

What an update has to pass before it runs:

| Check | Protects against |
|---|---|
| HTTPS only, certificate validated by Windows (WinHTTP) | Tampering in transit and impostor servers |
| Allowed hosts: `https://api.github.com`, `https://github.com` and `*.githubusercontent.com` on port 443; every redirect (at most 5) is checked against the same list | Being redirected to another site |
| Release filter: not a draft or prerelease, tag `vX.Y.Z`, newer than the running version | Downgrades and unfinished releases |
| `SHA256SUMS.txt` from the same release, plus GitHub's asset digest when present, plus the exact size | Corrupted or swapped downloads, and assets changed after the sums were published |
| SHA-256 checked again right before the installer starts | Changes to the file in the updates folder after the download |
| The installer verifies the SHA-256 of its embedded payload | A damaged installer |
| The installer refuses older and same versions in update mode | Downgrades through the update path |

The trust boundary is therefore **the GitHub account and repository, GitHub's TLS, and SHA-256**:

- Anyone who can publish releases in this repository (or take over the account) can ship an update. `SHA256SUMS.txt` comes from the same release as the installer, so it proves the download is the file that was published, not who published it.
- **The binaries are not code-signed** (no Authenticode). Windows SmartScreen may warn about them, and the updater does not check any signature or pinned key.
- Requests are unauthenticated and carry no identifiers beyond the `Lance-Updater` user agent and the computer's IP address. GitHub limits unauthenticated API requests per IP address; the engine respects the limit and tries again later.
- Everything runs as the current user. The installer never asks for administrator rights and writes only to the program folder, the user's shortcuts and `HKCU`.
- Updates depend on GitHub being reachable. With **Check for new versions** off, Lance makes no network requests.

Not covered: code signing, signed update metadata or key pinning, reproducible builds, and automatic rollback when a new version fails after it was installed.

## Testing updates

- Unit tests: `cargo test --release -p lance-core --lib updater` and `cargo test --release -p lance-ipc`.
- Integration test against a local fake release server: `cargo test --release -p lance-core --test update`.
- End to end: `tools\test-update.ps1` installs a packaged build into a test folder, serves a fake GitHub release on `127.0.0.1` and checks the whole flow with real `lance-core.exe` and `Lance-Setup.exe` processes.

  ```powershell
  powershell -ExecutionPolicy Bypass -File tools\test-update.ps1 -dist <folder with Lance\ and Lance-Setup.exe> -scenario success,startup,fail,hash,resume,ratelimit,portable
  ```

  Without `-scenario` it runs all of them. `-newDist <folder>` uses a second, newer package as the update instead of a version override, `-keep` keeps the work folder and `-skipBuild` reuses the test helpers. The script uses its own data folder (`LANCE_HOME`, `LANCE_DATA`), its own pipe (`LANCE_PIPE`), installer test mode (`LANCE_SETUP_TEST`) and test-named registry values, which it deletes afterwards, and refuses work folders that overlap a real Lance folder.

The update overrides are honored only when `LANCE_HOME` is set: `LANCE_UPDATE_URL` (API base; only that origin is then allowed, and plain `http` only on loopback), `LANCE_UPDATE_DELAY` (first check, seconds), `LANCE_UPDATE_INTERVAL` (seconds) and `LANCE_VERSION_OVERRIDE` (`x.y.z`, not passed on to the installer).

## Files and logs

| File | Content |
|---|---|
| `%LOCALAPPDATA%\Lance\updates\state.json` | Latest known release, download, attempts, install in progress (a corrupt file is moved to `.bak`) |
| `%LOCALAPPDATA%\Lance\updates\Lance-Setup-<version>.exe` | Verified installer waiting to be installed (`.part` while downloading) |
| `%LOCALAPPDATA%\Lance\updates\result-<id>.json` | Result written by the installer |
| `%LOCALAPPDATA%\Lance\logs\core.log` | One `update:` line per check, download, install and result |
| `%TEMP%\Lance-Setup.log` | Installer log |

The uninstaller deletes the updates folder along with the buffer, logs and cache.
