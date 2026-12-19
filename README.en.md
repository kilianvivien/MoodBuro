<p align="center">
  <img src="assets/app-icon.png" width="112" alt="MoodBuro" />
</p>
<h1 align="center">MoodBuro</h1>
<p align="center">
  <a href="README.md">Français</a> · <strong>English</strong>
</p>
<p align="center">
  Your Moodle courses, deadlines and files in one Mac app.
</p>
<p align="center">
  <a href="https://github.com/kilianvivien/MoodBuro/releases/latest"><strong>Download for macOS</strong></a> ·
  <a href="https://github.com/kilianvivien/MoodBuro/releases">Release notes</a> ·
  <a href=".github/HISTORY.en.md">Release history</a>
</p>

MoodBuro brings your organisation’s Moodle site to macOS. Open a pinned course from the Dock, find an activity with Spotlight or read a saved document offline. You can add multiple organisations and use the app in English or French.

## Install and sign in

The universal DMG includes **Apple Silicon and Intel** builds. The configured minimum is **macOS 12**.

1. Download the `.dmg` and `SHA256SUMS.txt` from the [latest stable release](https://github.com/kilianvivien/MoodBuro/releases/latest).
2. In your download folder, run `shasum -a 256 MoodBuro_*_universal.dmg`. Check that the result matches the entry for that filename in `SHA256SUMS.txt`.
3. Open the DMG and drag **MoodBuro** into **Applications**. If you’re replacing an older version, quit it first with ⌘Q.
4. Launch MoodBuro, enter your organisation’s Moodle URL and sign in on its usual login page.

> [!IMPORTANT]
> MoodBuro is ad hoc signed and has not been notarised by Apple. On first launch, macOS may ask you to allow it in **System Settings → Privacy & Security**.

In-app updates are available under **Settings → General** from version 0.2.0 onwards. In the current version, choose **MoodBuro → Check for Updates** to check manually.

## Everyday use

| Task | How to do it |
| --- | --- |
| Find a course | Press ⌘K to search for a course or activity. Bookmark the current page with ⌘D. |
| Plan your week | Review deadlines in Agenda, enable local reminders or export events as ICS. Reminders are off by default. |
| Catch up on notifications | Open a Moodle notification or mark it as read from macOS. The Dock and menu bar show unread counts. |
| Work offline | Save selected course files and refresh them manually. MoodBuro preserves local edits and previous versions. |
| Prepare an assignment | Select a file in Finder and use the **Services** menu to prepare a draft. You decide when to submit it. |

**For INSP Moodle users**, choose **Open as Timetable** on an InspCal-compatible PDF. Pick your group, review the sessions and save the week. You can then view it offline or sync it with Apple Calendar.

## Useful shortcuts

| Action | Shortcut |
| --- | --- |
| Quick Open | ⌘K |
| Bookmark this page | ⌘D |
| AI assistant | ⇧⌘A |
| Notifications · Courses · Agenda | ⌘1 · ⌘2 · ⌘3 |
| Settings | ⌘, |
| Quit | ⌘Q |

Closing the window hides it while notification polling and reminders keep running. **Quit** stops the app. If Moodle temporarily limits automatic sign-in after a restart, the toolbar explains the wait and shows the next retry time.

## Privacy and optional AI

- **Sign-in.** You enter your password on your organisation’s login page. MoodBuro stores tokens and API keys in macOS Keychain. On macOS 14 and later, each organisation has a separate persistent WebKit profile.
- **Local data.** Spotlight indexes cached titles only, excluding file contents. Removing an organisation clears its credentials and metadata. Downloads stay on your Mac by default. Shared SSO sessions may persist on older macOS versions.
- **Optional assistant.** Bring your own Albert API or Mistral AI key. If you attach Moodle context, your provider receives the data the assistant retrieves. MoodBuro keeps the conversation in memory until you quit and asks before changing data or saving a file.
- **Mistral web search.** Only the search query goes to the search service. When Moodle context is attached, you approve each query before it is sent.

## Development

On a Mac, install the Xcode command line tools, Node.js ≥ 22.12.0, pnpm 9.15.9, Python 3 and Rust via rustup. The Rust version is pinned in [rust-toolchain.toml](rust-toolchain.toml).

```sh
git clone https://github.com/kilianvivien/MoodBuro.git
cd MoodBuro
pnpm install --frozen-lockfile
python3 scripts/prepare-inspcal-pdfium.py
pnpm tauri dev
```

`pnpm dev` runs the frontend alone. Real authentication and secure storage require Tauri. The demo at `http://127.0.0.1:1420/?mac&demo` uses fictional in-memory data without a real Moodle session.

<details>
<summary>Local checks</summary>

```sh
pnpm lint
pnpm format:check
pnpm test
pnpm build
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
python3 scripts/check-security.py
```

</details>

## Architecture

`apps/shell` contains React, TypeScript, Vite and Zustand. `src-tauri` owns native windows, menus and IPC. The Rust crates cover Moodle protocol/HTTP (`md-moodle`), OS credentials (`md-secrets`), SQLite metadata (`md-store`), AI providers and controlled tools (`md-assistant`), native InspCal/PDFium timetable reading (`md-inspcal`), polling decisions (`md-notifier`) and system/file operations (`md-os`).

## Compatibility and next steps

The current distribution targets macOS. Full macOS-version, Intel runtime, SSO, native notification and accessibility qualification remains open, alongside installed update qualification. Developer ID signing and notarization are not planned. Windows and Linux remain later targets.

The native PDF Save adapter uses a private WebKit callback and requires macOS compatibility qualification. MoodBuro is generic: no organisation is preconfigured. This project is independent of Moodle HQ.

## License

[MIT](LICENSE) — © 2026 Kilian Vivien.

## Update releases (maintainers)

Build and sign releases locally on a Mac. Install the project’s Node/pnpm and Rust toolchains, Xcode command-line tools, Python 3.11 or newer, GitHub CLI and Minisign. Install both Rust targets with `rustup target add aarch64-apple-darwin x86_64-apple-darwin` and install Minisign with `brew install minisign`.

Use MoodBuro’s **existing** updater key pair. The script reads `.env.updater.key` and `.env.updater.key.pub` by default. You can also set `TAURI_SIGNING_PRIVATE_KEY` to the private key’s path and `MOODBURO_UPDATE_PUBLIC_KEY` to the public key’s contents. Set `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if the private key has a password. Keep the private key backed up and outside version control.

1. Align the Cargo workspace version, Tauri config and both package manifests, refresh lockfiles, and add release notes in `.github/release-notes/vVERSION.md`. Commit these changes before building a publishable release.
2. Run `scripts/release.sh`. It builds the universal app, verifies the DMG and updater signature, and stages the assets in `target/releases/vVERSION/`. Later builds reuse Cargo’s local build cache.
3. Push the matching Git tag, then run `scripts/release.sh --upload`. GitHub CLI needs access to create releases and read the repository’s `MOODBURO_UPDATE_PUBLIC_KEY` variable. The script checks the remote tag and key and uploads the assets to a draft. Rerun this command to resume an interrupted upload.
4. Run `scripts/release.sh --publish` to verify the uploaded assets, publish the draft and advance its update feed. You can also publish a stable draft in GitHub and select **Set as the latest release**. For beta releases, use the script so it also updates `beta-feed/beta.json`.

Stable builds read `latest.json` from the latest public stable GitHub release. Tags ending in `-beta.N` stay on the separate beta feed. GitHub Actions still runs the project’s CI checks. Installed Intel/Apple Silicon update qualification remains open.
