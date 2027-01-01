# Changelog

All notable changes to Rust Task Manager are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and this project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [v2.0.0] - 2026-12-31

Second release: **Rust Task Manager v2** (Windows x64 portable) — soft-surface
UI redesign with persistent CSIR-SERC licensing.

### Added

- **CSIR-SERC licensing footer**: a persistent ownership block pinned to the
  bottom of the navigation drawer and a status strip under the content area
  showing the product version, `© 2026 CSIR-SERC. All rights reserved.` and a
  clickable **EULA** link on every page. A dedicated **License & ownership**
  section in Settings → About carries the owner, license classification and a
  filled EULA button. All licensing copy now lives in one `license` module.

### Changed

- **Soft-surface redesign**: the floating glass sidebar and ambient glow
  backdrop are replaced by a flat, calm layout — a solid navigation panel,
  white cards on a soft paper canvas, pastel data series and one consistent
  24/16/20 dp spacing grid. The sidebar footer is anchored with a bottom-up
  layout whose blocks are painter-drawn, so the live status, account card
  and licensing block can never overlap or render out of order. Buttons,
  segmented controls, switches, dialogs and toasts all follow the same soft
  shapes (10–16 dp radii, muted tints, gentle shadows). The Network KPI now
  draws painted up/down arrows instead of unicode glyphs that rendered as
  boxes, and KPI cards share one fixed height and padding.

- **Material Design 3 interface**: the palette now exposes M3 colour roles
  (`primaryContainer`, `secondaryContainer`, `surfaceContainer`, `outlineVariant`,
  `errorContainer`, `inverseSurface`, `scrim`…), the M3 type scale and shape
  scale (4 / 8 / 12 / 16 / 28 dp + full pills), 48 dp touch targets and M3
  state layers. Navigation became a drawer with indicator pills, buttons are
  full-rounded filled / tonal / outlined / text styles, segmented controls are
  joined M3 segmented buttons, switches use the M3 52×32 track with a growing
  check thumb, dialogs use the 28 dp extra-large radius and toasts are M3
  snackbars. Minimum window height raised to `1020 × 720` for the taller chrome.

### Fixed

- **Sidebar layout**: the brand, section captions, navigation icons, labels,
  counts and active pill now share one padding grid inside the floating slab
  instead of spilling past its top-left corner. The footer (live status and
  account card) is pinned with a nested bottom panel instead of a hard-coded
  height reserve, and the navigation is compact enough that it never collides
  with the footer at the minimum window size (`1020 × 660`).
- **Users icon** is now a two-person silhouette instead of a circle-and-arc
  glyph that read as a smiley at 17 px.

## [v1.0.0] - 2026-12-29

First tagged release: **Rust Task Manager v1** (Windows x64 portable).

### Added

- **Single-file portable executable** (`RustTaskManager.exe`) with embedded
  Noto Sans / Noto Sans Mono fonts, application icon, version metadata and a
  PerMonitorV2 DPI-aware `asInvoker` manifest. No installer, runtime or DLLs.
- **Glassmorphism interface**: ambient accent-tinted backdrop, floating frosted
  sidebar, translucent cards with hairline rims, top-edge highlights and soft
  shadows; opaque high-contrast surfaces for modals, tooltips and toasts.
- **Bundled Noto typography** with Medium / SemiBold / Bold weight hierarchy
  for titles, headers, buttons, navigation and gauge values.
- **Fluid motion**: eased hover/selection transitions on navigation items,
  buttons, segmented controls and switches; event-driven “fresh sample” pulse
  on the Live pill and sidebar status.
- **Start with Windows** (Settings → Startup): per-user `HKCU\...\Run`
  registration with live status, registered command display, stale-path repair
  and re-enable of entries disabled in Windows Startup Apps.
- **All core pages**: Overview, Processes (list and tree view, filtering,
  sorting, details pane, properties, CPU affinity, priority, efficiency mode,
  end task / end task tree), Performance (CPU, Memory, GPU, Disk, Network),
  Services, Startup apps, Users and Settings.
- **Hardware monitoring** via Win32, `NtQuerySystemInformation`, PDH and DXGI
  with 15 minutes of history and 1 s / 2 s / 5 s sampling intervals.
- **GitHub release automation**: pushing a `v*` tag builds, tests and
  publishes the versioned exe, portable zip and `SHA256SUMS.txt` as a GitHub
  Release; manual runs upload build artifacts.
- Licence, EULA draft, third-party notices and README with screenshots.

### Changed

- UI repaint is now fully event-driven: collector and worker threads wake the
  window when a snapshot or action result arrives, so an idle window does not
  poll at 200 ms intervals.
- Processes page caches its tree, filtered/sorted row list and collapse state.
- Chart rendering was tuned: shared fill mesh, no per-frame copies for
  non-stacked series, binary-search hover and auto-sized Y-axis gutter so large
  values such as “400.0 GiB” are never clipped.
- Licensed as proprietary software owned solely by **CSIR-SERC**
  (see `LICENSE.md` and `EULA.md`).

### Fixed

- Font-metric dependent chart axis labels clipping after switching to Noto.
- Selection and collapsed-state bookkeeping now runs when snapshots arrive
  rather than on every frame.
