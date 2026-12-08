<p align="center">
  <img src=".github/assets/banner.png" alt="FreeMyMac: reclaim gigabytes without the risk" width="100%">
</p>

<p align="center">
  <b>The free, open-source Mac cleaner that shows you everything before it touches anything.</b><br>
  See what fills your disk, uninstall apps with their leftovers and clear the junk you don't need,<br>
  with a preview, a simulation mode and the Trash as a safety net.
</p>

<p align="center">
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-blue?style=flat-square"></a>
  <img alt="macOS 13+" src="https://img.shields.io/badge/macOS-13%2B-000000?style=flat-square&logo=apple&logoColor=white">
  <img alt="100% local" src="https://img.shields.io/badge/100%25-local-2ea44f?style=flat-square">
  <img alt="No telemetry" src="https://img.shields.io/badge/telemetry-none-2ea44f?style=flat-square">
  <img alt="Built with Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-backend-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="React 19" src="https://img.shields.io/badge/React-19-61DAFB?style=flat-square&logo=react&logoColor=black">
</p>

<p align="center">
  <a href="#-features">Features</a> ·
  <a href="#-safety-first">Safety</a> ·
  <a href="#-get-started">Get started</a> ·
  <a href="#-faq">FAQ</a> ·
  <a href="#-development">Development</a>
</p>

<br>

<p align="center">
  <img src=".github/assets/tour.webp" alt="A tour of FreeMyMac: the home dashboard with its KPIs and shortcuts, then the applications library" width="100%">
</p>

## ✨ Why FreeMyMac?

Most Mac cleaners ask you to trust a big **Clean** button. FreeMyMac does the opposite: it shows its work.

|                                  | Typical cleaner                  | **FreeMyMac**                                                    |
| -------------------------------- | -------------------------------- | ---------------------------------------------------------------- |
| What gets deleted                | A total and a progress bar       | **Every file, its size and why it's listed**, before anything runs |
| First run                        | Deletes for real                 | **Simulation mode is on by default**: nothing moves             |
| Where files go                   | Often erased straight away       | **The Trash**, so you can put them back                          |
| Settings files (`.plist`)        | Gone                             | **Backed up** before they're changed or moved                    |
| Your data                        | Accounts, analytics, upsells     | **No account, no telemetry, no network connection**              |
| Uncertain matches                | Ticked "to be thorough"          | **Never ticked**: you decide                                     |

## 🚀 Features

### Your Mac at a glance

Home opens on what matters: how much space you can safely get back, and where it comes from. Below it, a dashboard keeps the key numbers in view: **free space**, **installed apps**, **apps you probably don't need** and **active startup items**. Shortcuts take you straight to the next step: review suggestions, clean up, scan the disk, uninstall apps, manage startup items or read the log.

<p align="center">
  <img src=".github/assets/dashboard.webp" alt="The home dashboard: KPIs for free space, apps, unneeded apps and startup items, with shortcuts to every action" width="100%">
</p>

### Uninstall apps, leftovers included

Pick an app and FreeMyMac finds what it left behind: caches, preferences, containers, saved state, logs, launch agents and helpers. Each leftover gets a confidence level, and only exact matches are ticked. Homebrew apps are removed with `brew uninstall --cask`, and Steam and Epic games are handed back to their launcher.

<p align="center">
  <img src=".github/assets/uninstall.webp" alt="Uninstalling two apps with their leftovers in simulation mode" width="100%">
</p>

### See where every gigabyte goes

A full-disk explorer in the spirit of *System Settings › Storage*, but one that actually lets you dig in. You get a breakdown bar, clear categories (Developer, App data, System Data and more) and a tree sorted from largest to smallest. Select anything that isn't protected and send it to the Trash, with a preview first.

<p align="center">
  <img src=".github/assets/disk.webp" alt="Scanning the disk and drilling down to Xcode's DerivedData" width="100%">
</p>

### Clean up the safe stuff

Everything is grouped into three sections, with every file listed before anything moves:

- **System**: app caches, logs, old installers in Downloads and the Trash.
- **Developer space**: Xcode build data, simulators whose iOS version is gone, `node_modules` and Rust `target` folders of your projects (pre-selected only when the project has been idle for 30 days), and the caches of Homebrew, npm, Yarn, pnpm, Cargo, pip, Go, CocoaPods and Gradle. Docker's virtual disk is shown with the `docker system prune` command to run yourself: FreeMyMac never touches it.
- **Your files**: large files over 100 MB with filters (over 500 MB, over 1 GB, not opened in a year, in Downloads); **duplicates**, compared byte by byte, with the newest copy of each group kept; and **leftovers of apps you already deleted**, found in `~/Library` only when no app from the same developer is still installed.

Only what's safe to regenerate is pre-selected. Your own files and the Trash never are, except the extra copies of an exact duplicate.

<p align="center">
  <img src=".github/assets/cleanup.webp" alt="The Cleanup screen: the Developer space section (Xcode, old simulators, project dependencies, package caches, Docker) and the Your files section (large files, duplicates, leftovers of deleted apps)" width="100%">
</p>

Duplicates are shown in groups: the copy that stays is named at the top of each group, and only the extra copies are ticked.

<p align="center">
  <img src=".github/assets/duplicates.webp" alt="Duplicate files grouped by the copy that is kept" width="100%">
</p>

### And more

- **Applications library**: every app from `/Applications`, Homebrew, `.pkg` installers, the App Store, Steam and Epic, with its size on disk, install date and last use. When the last use is unknown, the app says so instead of guessing.
- **Smart suggestions**: apps you probably don't need, each with the reason shown ("Last played 1 year ago", "Takes 137 GB").
- **Startup items**: login items, background agents and system services, turned off with `launchctl` and back on at any time. The file stays in place.
- **Activity log**: every scan, simulation and real action, newest first.
- **Full Disk Access, asked once**: the app walks you through it the first time, then never asks again. A button in Settings removes the permission whenever you want.
- **English and French**, switchable in Settings.
- **A sidebar that stays out of the way**: a floating glass rail with one icon per screen. Hover for the name, or jump with <kbd>⌘1</kbd>–<kbd>⌘7</kbd>.
- **A TV-style interface**: a dark, focus-driven UI inspired by Apple TV, fully keyboard-navigable.

## 🛡 Safety first

FreeMyMac was designed around one rule: **nothing is deleted without a preview and your confirmation.**

- **Simulation mode is on by default.** To turn it off you type a confirmation phrase. Every simulated run is logged exactly like a real one.
- **The Trash, not `rm`.** Files are moved to the Trash. Only "Empty Trash" is permanent, and it asks first.
- **Backups.** Every `.plist` settings file is copied before it's changed or moved, to `~/Library/Application Support/app.freemymac/backups/<plan>/`.
- **One safety guard for every action.** macOS, iCloud Drive, Mail, Messages, keychains, drivers, shared runtimes, security software and FreeMyMac itself are refused, even if a plan asks for them. Paths are checked again after symlinks are resolved, so a link can't sneak around the guard.
- **The interface can't invent actions.** The Rust backend builds and checks every plan. The UI only sends back the plan's ID.
- **Admin rights only when needed**, in a single macOS password prompt for the whole plan.
- **Everything is logged** to `~/Library/Application Support/app.freemymac/journal.jsonl`.
- **Read-only scans.** Without Full Disk Access, folders protected by macOS are skipped instead of triggering a pile of permission pop-ups.

> [!WARNING]
> **Use at your own risk.** FreeMyMac moves and deletes files on your Mac. You decide what gets removed: always review what is selected before confirming, and keep a backup (Time Machine, for example). The authors and contributors are not responsible for any data loss, damage or other problem caused by using FreeMyMac. See the [License](#-license).

## 📦 Get started

### Download

Grab the `.dmg` from the [latest release](../../releases/latest). It runs on Apple Silicon and Intel Macs (macOS 13 or later). Open it and drag FreeMyMac onto **Applications**: double-clicking it inside the disk image only runs it from there.

FreeMyMac is not notarized by Apple yet, so macOS blocks the first launch. Open **System Settings → Privacy & Security** and click **Open Anyway**.

### Build from source

**Requirements:** macOS 13 or later, [Node.js](https://nodejs.org) and [Rust](https://rustup.rs).

Clone this repository (the green **Code** button at the top of this page), then:

```bash
cd FreeMyMac
npm install
npm run app
```

`npm run app` builds `FreeMyMac.app` and opens it. The app lands in `src-tauri/target/debug/bundle/macos/`: drag it to `/Applications` if you like.

To see your whole disk, FreeMyMac needs **Full Disk Access**. The app walks you through it: it opens the right page in System Settings and notices on its own when you flip the switch.

> [!TIP]
> Want to try the interface first? `npm run dev` opens it in your browser with **demo data**. Nothing on your Mac is read or changed.

## ❓ FAQ

<details>
<summary><b>Will it delete something important?</b></summary>
<br>
Not without you seeing it first. Simulation mode is on until you turn it off. Every action is previewed, files go to the Trash, settings files are backed up, and a safety guard refuses system and personal-data locations no matter what a plan asks for.
</details>

<details>
<summary><b>Why does it need Full Disk Access?</b></summary>
<br>
macOS hides Documents, Desktop, Downloads, iCloud and app containers from every app by default, which is close to half of a typical disk. FreeMyMac only reads them to measure sizes. No app can grant itself this permission, so you stay in control, and you can revoke it at any time.
</details>

<details>
<summary><b>Does it send any data anywhere?</b></summary>
<br>
No. There's no account, no analytics, no update check and no network request. Everything runs on your Mac.
</details>

<details>
<summary><b>Why isn't Full Disk Access detected when I run <code>npm run tauri dev</code>?</b></summary>
<br>
In development the app runs as a bare program, not as <code>FreeMyMac.app</code>, so macOS applies the permission of the terminal that launched it. Use <code>npm run app</code> to get the real app: it shows up in System Settings and keeps its permission between builds.
</details>

<details>
<summary><b>How are duplicates found, and which copy is kept?</b></summary>
<br>
Files of 1 MB or more with the same size are compared by a quick fingerprint of their start and end, then byte by byte. Only exact copies are listed. The newest copy of each group is kept. Files that only live in iCloud are skipped, so nothing gets downloaded, and so are dependency folders like <code>node_modules</code>.
</details>

<details>
<summary><b>What about apps installed with Homebrew, or games from Steam?</b></summary>
<br>
Homebrew casks are removed with <code>brew uninstall --cask</code> so Homebrew stays consistent. Steam and Epic games are left to their launcher, and FreeMyMac tells you where to uninstall them.
</details>

<details>
<summary><b>Why does the build need a signing certificate?</b></summary>
<br>
It doesn't. But macOS ties Full Disk Access to the app's signature. Unsigned builds lose the permission every time you rebuild. `npm run app` signs with your Apple Development certificate automatically when you have one in your keychain. To pick another one:

```bash
APPLE_SIGNING_IDENTITY="<your certificate>" npm run app
```
</details>

## 🧑‍💻 Development

```bash
npm run tauri dev        # the real app, with hot reload
npm run app              # builds and opens FreeMyMac.app (needed for Full Disk Access)
npm run dmg              # universal release build (Apple Silicon + Intel), as a .dmg
npm run dmg:public       # same .dmg, ad-hoc signed: no personal certificate, to publish
npm run dev              # the interface only, in a browser, with demo data
npm test                 # UI tests (Vitest)
npm run test:rust        # backend tests (cargo test), also regenerates src/bindings/
npm run lint             # oxlint
```

Real scans from the command line (read-only):

```bash
cd src-tauri
cargo run --example scan     # app inventory and cleanup categories
cargo run --example disk     # disk tree and categories
```

**Stack:** [Tauri 2](https://tauri.app) · Rust · React 19 · TypeScript · Tailwind CSS 4 · Framer Motion · Zustand. Shared types are generated from Rust to TypeScript with [`ts-rs`](https://github.com/Aleph-Alpha/ts-rs).

<details>
<summary><b>Project structure</b></summary>

```
src/                 React interface
  screens/           Home (dashboard), Applications, Disk, Cleanup, Startup, Log, Settings
  components/        sidebar, dashboard tiles, TV-style cards, sheets, disk explorer
  i18n/              English and French (French source text, English dictionary)
  lib/api.ts         typed client (Tauri, or demo data in a browser)
  bindings/          types generated from Rust
src-tauri/src/
  safety/            safety guard, protected list, executor, log, settings, backups
  inventory/         app inventory
  scan/              cleanup, developer space, duplicates, deleted-app leftovers, startup items, disk tree
  platform/          system access (real macOS, or a mock)
  commands/          commands called by the interface
  i18n.rs            backend translations
```
</details>

## 🤝 Contributing

Issues and pull requests are welcome. Before opening a PR, please run `npm test`, `npm run test:rust` and `npm run lint` (GitHub runs them too on every push and pull request). Any change that can delete files must go through the safety guard and come with a test.

## 📄 License

FreeMyMac is released under the [MIT License](LICENSE). Use it, fork it, ship it.

The software is provided **"as is", without warranty of any kind**. In no event shall the authors or contributors be liable for any claim, damages or other liability, including the loss of files or data, arising from the use of FreeMyMac.

<br>

<p align="center">
  <img src="design/app-icon.png" width="72" alt=""><br>
  <sub>Made for people who like their Mac clean <i>and</i> their files safe.</sub>
</p>
