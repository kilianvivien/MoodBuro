<p align="center"><img src="assets/app-icon.png" width="112" alt="MoodBuro icon" /></p>
<h1 align="center">MoodBuro</h1>
<p align="center"><strong>Your Moodle, at home on your Mac.</strong><br/>A lightweight desktop home for your organisation’s Moodle.</p>
<p align="center"><a href="README.md">Français</a> · English</p>

MoodBuro hosts the **real Moodle site** in a macOS application, keeping your organisations, courses and tools close at hand. Enter your organisation’s Moodle address and sign in on its own page.

## Download and install

**[Download the latest MoodBuro release for macOS](https://github.com/kilianvivien/MoodBuro/releases/latest)**

The universal DMG includes **Apple Silicon and Intel** binaries, with macOS 12 as the configured minimum. Download the DMG and `SHA256SUMS.txt`, verify the checksum, then drag MoodBuro into Applications. Quit the app before replacing it during an upgrade.

MoodBuro uses **ad hoc signing**. Because the app lacks notarization, macOS may require first-launch approval in System Settings → Privacy & Security. From version 0.2.0, check for the update in Settings → General. For a first installation or an earlier version, install the DMG manually.

## New in 0.6.0

- Follow downloads in the toolbar and Moodle popups, retry cancelled transfers and recover interrupted saves.
- Open courses from the Dock, find cached titles in Spotlight and prepare a draft from Finder’s Services menu.
- Choose optional download archiving in Settings → Files. When removing an organisation, you can archive downloads and offline files separately and export download history.
- Open or mark notifications as read from macOS, and export a redacted diagnostic report from Help.

## Fixes in 0.5.3

- Web search in the AI Assistant now works when Mistral 5 Flash or Mistral 5 Nano is the selected model. These models can’t search the web themselves, so MoodBuro runs the search with Mistral Small instead. As before, only the search query is sent.
- When a model can’t run web search, the answer now says so and suggests choosing another Mistral model in Settings, instead of reporting that web search is unavailable.

## Fixes in 0.5.1

- Timetable imports now offer a single group choice when an activity lists a separate session for each group. Choosing a group keeps its session in your agenda. Leaving the choice unanswered keeps every session.
- Negotiation simulations that list roles on separate rows now offer those roles as group choices, with the room and coaches for each role.

## What’s new in 0.5.0

- **Optional web search with Mistral AI.** Turn on **Search the web** in Settings › AI Assistant to let answers cite public web pages. MoodBuro sends only the search query, without your conversation, Moodle context or keys, and shows it under the answer. When Moodle context is attached, you approve each query first.
- The Mistral AI assistant now uses Mistral’s Conversations API. Conversations still stay in memory on your Mac and are not stored by Mistral.
- **Notification bursts.** MoodBuro now reads up to 100 new Moodle notifications between two checks instead of only the latest 20.
- **Lighter startup.** Secondary views load on first use, and requests to each site share one connection pool. Narrow windows and the French interface are tidier.

## Fixes in 0.4.3

- Moodle links in the timetable stay with their own session. In some weeks, a link could also appear, without a label, on every other session of the same module.
- Speaker lines that end with a colon, such as “Modération :” or “Table ronde :”, now appear with the name that follows instead of as a separate speaker.
- Role-play sessions that list each role on its own row now offer those roles under **Your group**. Choose yours to see the room and speakers for that role.

## Fixes in 0.4.2

- Separators set the next timetable session apart in the macOS menu bar.
- The upcoming sessions panel opens smoothly over the Moodle page.

## What’s new in 0.4.1

- **Session cards under the toolbar calendar**. The panel opens directly below the button and groups upcoming sessions by day. Select a card to open that session in Agenda › Timetable.
- **Shorter session titles in the macOS menu bar**. Select a session to see its full title, time and room in the timetable.
- **MoodBuro › Check for Updates** starts a manual check. With automatic checks enabled, MoodBuro sends a macOS notification when it finds a newer version at launch or during a scheduled check.

## What’s new in 0.4.0

- **Timetable sessions in Agenda › Upcoming** appear alongside Moodle deadlines and events. Select a session to open its saved week.
- **Next session in the window toolbar and menu bar icon** shows the current or next class. The toolbar menu lists up to four sessions over the next seven days.
- **Open as Timetable** is available on eligible course files before they’re saved and in the native PDF reader on supported sites.

## Fixes in 0.3.5

- Workshops with paired subgroups, such as `Groupe 1A & 1B`, offer one choice per pair and show the room and instructor printed for that pair.
- When a workshop and independent study run in complementary time slots, choosing your workshop group keeps the independent-study slot assigned to that group.

## What’s new in 0.3.4

- **One group choice for repeated sessions**: when several sessions of the same course offer the same groups in a week, the session panel offers to apply your group to the others (“Apply “Groupe 2” to the 2 Other Sessions”). Answers you already gave are never changed, and Friday rotation workshops keep their single shared choice.
- Timetable reading follows InspCal 2.3: in weeks read or edited from now on, outdated links to the former ENA Moodle’s resource pages are no longer listed under speakers. Direct biography files are kept. Saving an earlier week again may show those sessions as changed once.
- **Open as Timetable on saved course files**: a saved copy of a timetable PDF in a course’s files opens straight into Agenda › Timetable, as in Downloads.

## What’s new in 0.3.2

- **The AI assistant reads your timetable**: ask questions such as “What are my classes today, and where?”. It answers from the weeks saved in MoodBuro, with Paris times, rooms and speakers. Access is read-only, and the assistant only offers it for organisations with InspCal timetables when Moodle context is attached.
- **Session cards in answers**: each cited session appears under the answer with its day, times, room, and whether it is remote or tentative. Choosing a card opens that week in Agenda › Timetable.
- With Moodle context sharing on, the sessions the assistant looks up (title, times, room and speakers) are sent to the AI provider along with the rest of the context.
- Timetable reading: support for the 16–20 November week (half-cohort headings, groups that wrap across lines, the vote end-time rule).

## Fixes in 0.3.1

- Participation choices remain readable in narrow panels, including French labels.
- Returning to Agenda no longer replays an already handled timetable request, avoiding a misleading “page changed” error.
- Sessions keep their identities after a group choice, preventing disappearing events when saving and incorrect “outside your week” entries. ICS exports preserve those identities too; saves now reject duplicate IDs instead of overwriting a session.

If a session disappeared from a week saved with 0.3.0, reopen its choices and save them again after updating to restore it.

## What’s new in 0.3.0

- **InspCal timetables for INSP’s Moodle**: open a supported PDF from the Moodle context menu or Downloads, then find saved weeks in Agenda, even offline.
- **Week and list views**, with rooms, speakers, links and group or attendance choices. Review changes before saving a corrected week.
- **Calendar sync** to a dedicated “Emploi du temps” calendar, plus ICS export. InspCal settings let you choose the cohort, event prefix and exported reminders.

## Your courses, at home on the Mac

- **Multiple Moodle organisations**, each with its own account, editable abbreviation and, on macOS 14+, a separate persistent WebKit profile.
- **Quiet native chrome**, real window controls, native menus, a compact toolbar and remembered window size and position.
- **French and English**, automatic or explicit language selection, automatic/light/dark appearance, and contrast and motion preferences.
- **Quick Open with ⌘K**, to find courses, activities, organisations and local views over the current page.

| Feature | What you can do |
| --- | --- |
| Bookmarks | Save a Moodle page with ⌘D, rename it and choose from eight icons. Five bookmarks appear in the sidebar; additional entries use a native overflow menu. |
| Notifications | Read the inbox, manage read state and see counts in the sidebar, Dock and menu bar. |
| Courses and agenda | Find courses, activities and deadlines, pin courses and export the agenda as ICS. |
| Reminders | Enable local reminders per organisation or choose a reminder for a deadline. Reminders default off. |
| Downloads | Track transfers, search history, open files or reveal them in Finder, with organisation/course routing when the course is identified. |
| Offline files | Select course files to keep on the Mac and refresh them manually, preserving local edits and previous versions. |
| Document readers | View supported PDF and Office documents in native reader windows. |
| Optional AI assistant | Use Albert API or Mistral AI with your own key, attach Moodle context explicitly, follow sources and confirm proposed actions. With Mistral AI, optionally search the public web. |

The assistant can find courses, activities, notifications, files and deadlines, as well as sessions from saved timetable weeks. Actions that change data or save a file require confirmation. With web search on, each query is shown under the answer, and is confirmed first when Moodle context is attached. Conversations stay in memory until quit.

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

## Credentials and local data

MoodBuro never draws a Moodle password form. Tokens and API keys stay in Rust and the OS credential store, never in SQLite or the local UI. On macOS they share one Keychain item and one startup read. The first migration can still prompt for each old item.

Remote Moodle and login pages have no privileged IPC access. Downloads are restricted to the allowed HTTPS origin. Bookmarks are local and account-bound; removing or replacing the account clears them.

Removing an organisation deletes its credentials and metadata and requests isolated-profile removal. Downloaded files remain. WebKit deletion is asynchronous; some shared browser data and SSO sessions can remain on older macOS versions.

## Develop and verify

Install Node 22+, pnpm 9.15.9, Rust and Xcode tools. The Rust compiler is pinned in `rust-toolchain.toml`.

```sh
git clone https://github.com/kilianvivien/MoodBuro.git
cd MoodBuro
pnpm install --frozen-lockfile
pnpm tauri dev
```

`pnpm dev` runs the frontend alone. Real authentication and secure storage require Tauri. The demo at `http://127.0.0.1:1420/?mac&demo` uses fictional in-memory data without a real Moodle session.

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

Version 0.1.0 passed **109 frontend and 112 Rust tests**, plus formatting, builds, Clippy and IPC permission checks. Automated tests and synthetic HTTP contracts do not replace real-account and platform qualification.

GitHub runs CI automatically for pull requests. After pushing a commit directly to a branch, you can run CI from the Actions tab.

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
