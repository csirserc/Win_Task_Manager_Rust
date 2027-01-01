# Rust Task Manager

[![Release](https://img.shields.io/github/v/release/csirserc/Win_Task_Manager_Rust?style=flat-square&color=4cc2ff)](https://github.com/csirserc/Win_Task_Manager_Rust/releases/latest)
[![Version](https://img.shields.io/badge/version-v2.0.0-4cc2ff?style=flat-square)](CHANGELOG.md)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011%20x64-38bdf8?style=flat-square)](#requirements)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust%201.95%2B-f74c00?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org)
[![License](https://img.shields.io/badge/license-Proprietary%20%C2%B7%20CSIR--SERC-7c3aed?style=flat-square)](LICENSE.md)

A standalone, pure-Rust Windows task manager and performance monitor with a
calm, soft-surface interface, live gauges and charts — shipped as **one
self-contained portable executable**. No installer, no runtime, no DLLs.

> **Owner:** CSIR-SERC (Council of Scientific and Industrial Research – Structural
> Engineering Research Centre) is the sole and exclusive owner of Rust Task
> Manager. See [License, ownership & EULA](#license-ownership--eula).

![Rust Task Manager — Overview](docs/screenshots/overview.png)

## Download

Grab the latest build from **[Releases → v2.0.0](https://github.com/csirserc/Win_Task_Manager_Rust/releases/tag/v2.0.0)**:

| Release asset | Description |
| --- | --- |
| [`RustTaskManager-2.0.0-windows-x64.exe`](https://github.com/csirserc/Win_Task_Manager_Rust/releases/download/v2.0.0/RustTaskManager-2.0.0-windows-x64.exe) | **Single-file portable app** — copy anywhere and run. Recommended. |
| [`RustTaskManager-2.0.0-windows-x64-portable.zip`](https://github.com/csirserc/Win_Task_Manager_Rust/releases/download/v2.0.0/RustTaskManager-2.0.0-windows-x64-portable.zip) | The exe plus `README.md`, `LICENSE.md`, `EULA.md` and `THIRD_PARTY_NOTICES.md`. |
| [`SHA256SUMS.txt`](https://github.com/csirserc/Win_Task_Manager_Rust/releases/download/v2.0.0/SHA256SUMS.txt) | SHA-256 checksums for both downloads. |

- Everything is inside the ~13.7 MB executable: Noto Sans / Noto Sans Mono
  fonts, the app icon, version resources and the DPI-aware manifest.
- The build is not code-signed yet, so Windows SmartScreen may ask you to
  confirm the first launch (*More info → Run anyway*).
- Portable means portable: the only files it writes are
  `%APPDATA%\RustTaskManager\settings.json` when you change a setting, and the
  optional per-user sign-in entry described below.

<a id="requirements"></a>
**Requirements:** Windows 11 x64 (primary target) or Windows 10 22H2 x64
(best-effort). A Direct3D 12 / Vulkan capable GPU driver is needed by the
`wgpu` renderer.

## Screenshots

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/screenshots/processes.png" alt="Processes list with details pane"><br><b>Processes</b> — sortable list and tree view, live filtering, and a details pane with per-process sparklines, priority, efficiency mode and actions.</td>
    <td width="50%" valign="top"><img src="docs/screenshots/performance.png" alt="Performance — CPU"><br><b>Performance</b> — CPU, Memory, GPU, Disk and Network views with 1/5/15-minute history, per-core mini charts and hover crosshairs.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/screenshots/services.png" alt="Services"><br><b>Services</b> — searchable service list with start type, PID and start / stop / restart controls (elevation required for changes).</td>
    <td width="50%" valign="top"><img src="docs/screenshots/startup.png" alt="Startup apps"><br><b>Startup apps</b> — per-user and machine-wide sign-in entries from Registry Run keys and Startup folders, toggled on or off.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/screenshots/users.png" alt="Users and sessions"><br><b>Users</b> — signed-in sessions and accounts with per-session resource totals.</td>
    <td width="50%" valign="top"><img src="docs/screenshots/settings.png" alt="Settings"><br><b>Settings</b> — Start with Windows, theme, accent colour, sampling interval, elevation and about information.</td>
  </tr>
  <tr>
    <td width="50%" valign="top"><img src="docs/screenshots/overview-dark.png" alt="Overview in the dark theme"><br><b>Dark theme</b> — follow Windows or pin Dark / Light in Settings; five accent colours.</td>
    <td width="50%" valign="top"></td>
  </tr>
</table>

## Highlights

- **Soft, organized interface** — flat surfaces, pastel data colours and one
  consistent spacing grid: a solid navigation panel, white cards on a soft
  paper canvas, gentle shadows and eased hover/selection animations. Dark and
  light themes, five accent colours.
- **Bundled Noto typography** — Noto Sans (Regular / Medium / SemiBold / Bold)
  and Noto Sans Mono (Regular / Medium) are compiled into the executable, so
  text looks identical on every PC without depending on system fonts.
- **Event-driven rendering** — background collectors wake the UI only when a
  new sample or action result arrives; an idle window does no continuous
  repainting, and the Processes table caches its tree, sort and filter work.
- **Complete task-manager pages** — Overview, Processes, Performance (CPU /
  Memory / GPU / Disk / Network), Services, Startup apps, Users and Settings.
- **Real process management** — end task / end task tree, efficiency mode,
  priority, CPU affinity, properties dialog and *Open file location*.
- **Start with Windows** — a one-click switch in **Settings → Startup** that
  registers the current executable in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
  It needs no administrator rights, works wherever the portable exe lives,
  repairs stale entries after the exe is moved, and re-enables entries that
  were switched off in Windows' Startup Apps page.
- **Least privilege by default** — starts as a standard user; a *Run as
  administrator* button in the sidebar relaunches through UAC only when needed.
- **Private by design** — no telemetry, ads or network features. All readings
  are computed locally from Win32, `NtQuerySystemInformation`, PDH and DXGI.

## Requirements

- Windows 11 x64 or Windows 10 22H2 x64.
- No runtime, no installer and no administrator rights to run the app.
- Administrator rights (via UAC) are only needed for actions on protected
  processes, service state changes and machine-wide startup items.

## Using Rust Task Manager

| Page | What you can do |
| --- | --- |
| **Overview** | CPU / Memory / GPU / Disk / Network gauges, CPU activity chart, system identity, storage volumes and the busiest processes at a glance. |
| **Processes** | Filter by name, PID or user; sort by any column; switch between **List** and **Tree**; select a row for quick actions and the details pane. |
| **Performance** | Detailed CPU, Memory, GPU, Disk and Network views with 1, 5 and 15-minute history. Hover any chart for a crosshair readout. |
| **Services** | Search and filter services, inspect binary path and PID, and start, stop or restart them. |
| **Startup apps** | Review sign-in items from the Registry Run keys and Startup folders and toggle them on or off. |
| **Users** | Sessions and signed-in accounts with per-session resource totals. |
| **Settings** | Start with Windows, theme, accent colour, sampling interval (1 s / 2 s / 5 s), elevation and about information. |

**Autostart:** open **Settings → Startup** and turn on *Start with Windows*.
The status strip shows the exact command stored in the Run key. Turning the
switch off removes the value and clears its `StartupApproved` state. This starts
the app at sign-in, the standard per-user mechanism; it does not install a
service or scheduled task.

### Automation flags

Handy for screenshots, smoke tests and scripted demos:

```text
--page <overview|processes|performance|services|startup|users|settings>
--tab <cpu|memory|gpu|disk|network>
--select <text>          pre-select the first matching process or service
--tree                   open Processes in tree view
--dialog <properties|affinity|end|endtree>
--scroll-bottom          keep the Settings page scrolled to the bottom
--help
```

## Build from source

Prerequisites: Rust 1.95+ (stable) with the MSVC toolchain and the Windows
10/11 SDK. On Windows 11 x64:

```powershell
cargo test --workspace
cargo build --release -p tm-app
```

The release binary is `target\release\rust-task-manager.exe`; the icon, version
resources and the PerMonitorV2 DPI-aware manifest (`asInvoker`) are embedded by
`crates/tm-app/build.rs`.

### Packaging the portable build

```powershell
.\package.ps1
```

This builds the optimised release profile (fat LTO, single codegen unit,
stripped, `panic = "abort"`) and stages the release assets in `dist\`:

| File | Purpose |
| --- | --- |
| `RustTaskManager.exe` | Plain portable exe, same bits as the versioned copy. |
| `RustTaskManager-2.0.0-windows-x64.exe` | Versioned exe attached to the GitHub Release. |
| `RustTaskManager-2.0.0-windows-x64-portable.zip` | Exe + README, LICENSE, EULA and third-party notices. |
| `SHA256SUMS.txt` | Checksums for the two versioned assets. |

Use `-SkipBuild` to re-stage an existing release build.

## Releases and CI

- **`.github/workflows/ci.yml`** runs `cargo test --workspace` and
  `package.ps1` on every push to `main` and every pull request, uploading the
  staged assets as a build artifact.
- **`.github/workflows/release.yml`** runs when a tag matching `v*` is pushed.
  It tests, builds the portable assets with `package.ps1`, extracts the
  matching section from [CHANGELOG.md](CHANGELOG.md) as release notes, and
  publishes a GitHub Release with the versioned exe, portable zip and
  `SHA256SUMS.txt` attached. Manual runs (`workflow_dispatch`) upload the same
  assets as a workflow artifact without creating a release.

To cut a new release:

1. Bump `version` in the workspace `Cargo.toml` and add a section to
   [CHANGELOG.md](CHANGELOG.md).
2. Commit, then tag and push:

   ```powershell
   git tag -a vX.Y.Z -m "Rust Task Manager vX.Y.Z"
   git push origin main --follow-tags
   ```

3. Wait for the **Release** workflow to finish; the new release appears under
   [Releases](https://github.com/csirserc/Win_Task_Manager_Rust/releases).

## Project layout

| Crate | Purpose |
| --- | --- |
| `tm-core` | Domain model, snapshot math, history buffers, process tree, formatting. No Windows dependencies. |
| `tm-platform` | All Win32 FFI: collectors (CPU, memory, GPU via DXGI, disk, network, processes), actions, services, startup apps and the autostart registry helper. |
| `tm-ui` | egui/eframe 0.38 interface: soft theme, widgets, charts, pages, bundled fonts. |
| `tm-app` | Binary wiring: collector/worker threads, repaint wake-ups, window icon, manifest and version resources. |

More detail: [CHANGELOG.md](CHANGELOG.md) · [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)

## License, ownership & EULA

**Copyright © 2026 CSIR-SERC. All rights reserved.**

Rust Task Manager is proprietary software. **CSIR-SERC is the sole and
exclusive owner** of the software, its source code, object code, user
interface and documentation. No part of it may be copied, modified,
distributed, sublicensed or otherwise used except as expressly permitted in
writing by CSIR-SERC or under the End User License Agreement. The source is
published for transparency and release distribution only.

- **License:** [LICENSE.md](LICENSE.md)
- **End User License Agreement:** [EULA.md](EULA.md) — hosted at
  <https://github.com/csirserc/Win_Task_Manager_Rust/blob/main/EULA.md> and
  linked in the app under **Settings → About → EULA** and in the bottom
  status bar of every page. The EULA text is a draft pending CSIR-SERC's
  legal approval; the hosted copy governs use once finalised.
- **Third-party components:** [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
  lists the open-source Rust crates used to build the executable. Bundled Noto
  Sans and Noto Sans Mono fonts are © The Noto Project Authors and licensed
  under the SIL Open Font License 1.1 — see
  [`crates/tm-ui/assets/fonts/OFL.txt`](crates/tm-ui/assets/fonts/OFL.txt).

For licensing enquiries, including commercial or institutional use, please
contact CSIR-SERC through its official channels.
