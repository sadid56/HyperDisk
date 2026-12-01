# HyperDisk

HyperDisk is a fast, cross-platform desktop disk usage analyzer and storage cleaner built with **Tauri 2**, **Rust**, and **React**. Inspect local SSDs, HDDs, and removable drives, explore directories with an interactive Sunburst chart, and safely reclaim disk space across **macOS**, **Windows 10/11**, and **Linux**.

---

## Screenshots

### Overview & Dashboard
![HyperDisk Home Screen](public/hyperdisk-home.png)

### Disk Analyzer
![HyperDisk Analyzer Screen](public/hyperdisk-analyzer.png)

---

## Features

- **Overview Dashboard**: Live primary volume usage gauge, drag-and-drop folder/drive scanning, one-click Home Folder scan, Recent Scans history, and quick access to standard user folders.
- **Interactive Disk Analyzer**: High-speed parallel directory traversal (`rayon`) with real-time streaming updates, a Canvas Sunburst visualization (semantic file colors + parent-tinted rings), breadcrumb navigation, hidden dot-file toggle, and a context menu to reveal items, copy paths, open in Terminal, or move to Trash.
- **Multi-Drive & Volumes View**: Detects internal HDDs/SSDs, secondary mounted partitions, external USB/Thunderbolt SSDs, and removable pendrives across macOS (`/Volumes/*`), Windows drive letters (`C:`, `D:`, etc.), and Linux (`/media/`, `/run/media/`, `/mnt/`, secondary mounts), along with filesystem metadata and SMART health status (macOS/Windows).
- **Large Files Finder**: Surfaces the largest files in your Downloads/Documents/Desktop or any selected folder with instant filtering by category and search query.
- **Duplicate Files Finder**: Content-verified duplicate detection (file size grouping -> partial head/mid/tail hash -> full content verification) with one-click cleanup while keeping a primary copy.
- **Applications & Leftovers**: Lists installed applications alongside their associated support/cache data, detects orphaned leftover folders from uninstalled apps, checks running processes and shared system runtimes before removal, and surfaces Safe / Caution / Risk guidance.
- **Smart Cleanup & Heavy Folders**:
  - **System Junk**: Trash / Recycle Bin, auto-discovered Chromium & Gecko browser caches, app/temp caches, GPU & game shader caches (DirectX, NVIDIA, AMD, Mesa, Steam), developer/package caches, logs, crash reports, and old installers in Downloads.
  - **Heavy Folders**: Scans for large regenerable folders across projects and user apps (build/dependency folders, creative media caches, and app/shader caches).
- **Quick Search (`Cmd+K` / `Ctrl+K`)**: Search across an active scanned directory index or common system directories.
- **System Safety & Background Monitor**: Guards critical OS and top-level user directories against accidental deletion, unlinks symlinks safely without touching targets, runs optional tray/low-disk alerts, and includes built-in release update checks.

---

## Tech Stack

- **Backend**: Rust, Tauri `2.2`, Rayon, Sysinfo, Tokio, `trash`
- **Frontend**: React `19`, TypeScript, Vite `8`, Tailwind CSS `4`, TanStack React Query `5`, Lucide Icons

---

## Installation

### Download Prebuilt Releases

Prebuilt installers for **macOS** (`.dmg`), **Windows 10/11** (`.exe` / `.msi`), and **Linux** (`.deb`, `.rpm`, `.AppImage`) are available on the [GitHub Releases](https://github.com/sadid56/HyperDisk/releases/latest) page.

### Linux and macOS (One-line installer)

You can install, update, or uninstall HyperDisk on Linux or macOS with a single command:

* **Install / Update to latest version:**
  ```bash
  curl -fsSL https://raw.githubusercontent.com/sadid56/HyperDisk/main/install.sh | bash
  ```
* **Uninstall:**
  ```bash
  curl -fsSL https://raw.githubusercontent.com/sadid56/HyperDisk/main/install.sh | bash -s -- --uninstall
  ```

> [!NOTE]
> **macOS Users**: The one-line installer automatically clears quarantine attributes so permissions persist. You still need to grant **Full Disk Access** in System Settings for complete scan coverage (see the [macOS Installation & Permission Guide](INSTALL.md) for step-by-step details).

---

## Run HyperDisk Locally

Follow these steps to build and run HyperDisk from source.

### 1. Install Rust
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### 2. Install System Dependencies (Linux only)

#### Arch Linux
```bash
sudo pacman -S --needed base-devel curl wget file openssl appmenu-gtk-module libappindicator-gtk3 librsvg webkit2gtk
```

#### Debian / Ubuntu
```bash
sudo apt-get update
sudo apt-get install -y libsoup-3.0-dev webkit2gtk-4.1-dev build-essential curl wget file libssl-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev
```

#### Fedora
```bash
sudo dnf groupinstall "Development Tools"
sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget file libappindicator-gtk3-devel librsvg2-devel
```

### 3. Install pnpm & Dependencies
```bash
npm install -g pnpm
pnpm install
```

### 4. Development & Build Commands
```bash
# Run desktop app in development mode
pnpm tauri dev

# Build production desktop installers
pnpm tauri build

# Frontend type-check and bundle check
pnpm build

# Full lint check (TypeScript + Cargo Clippy)
pnpm lint

# Run backend Rust test suite
cargo test --manifest-path src-tauri/Cargo.toml
```

---

## Contributing

1. Fork the repository and create a feature branch.
2. Run `pnpm build`, `pnpm lint`, and `cargo test --manifest-path src-tauri/Cargo.toml` before submitting changes.
3. Open a pull request with a clear summary, or report bugs via [GitHub Issues](https://github.com/sadid56/HyperDisk/issues).

---

## License

[MIT](LICENSE) © Sadid
