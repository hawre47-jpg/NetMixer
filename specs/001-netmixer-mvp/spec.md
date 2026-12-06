# Feature Specification: NetMixer MVP

## Problem
Many Windows applications (game launchers, updaters, browsers, background sync tools) lack a pause button or bandwidth cap. Users can only choose between full-speed saturation or cancelling downloads completely.

## Solution
A Windows 10/11 System Tray utility that mirrors the Windows Volume Mixer experience for internet bandwidth:
- Click the tray icon to open a compact flyout above the taskbar.
- See active network-consuming apps with their icon, name, and live download/upload speed.
- Drag a **0%–100% slider** per app (mapped to a configurable max line speed, e.g., 100 Mbps).
- Toggle **Smart Pause** per app to drop its speed to a `2 KB/s` keep-alive floor without breaking active TCP downloads.

## Functional Requirements
- **FR-1**: `netmixer-engine` tracks per-process download/upload throughput in real time via WinDivert + Windows IP Helper (`GetExtendedTcpTable` / `GetExtendedUdpTable`).
- **FR-2**: `netmixer-engine` enforces per-process rate limits using a dual Token Bucket shaper (download & upload) and supports `SmartPause` (`2048 B/s` floor).
- **FR-3**: `netmixer-engine` exposes a Named Pipe (`\\.\pipe\netmixer-ipc`) JSON-lines protocol (`get_stats`, `set_limit`, `set_pause`, `set_max_bandwidth`, `ping`).
- **FR-4**: `NetMixer.UI` runs in the Windows System Tray, launches or connects to `netmixer-engine`, extracts `.exe` icons, and renders a dark Windows 11-styled flyout with per-app sliders and Pause toggles.
- **FR-5**: Rules persist locally in `%APPDATA%\NetMixer\rules.json` (or engine config) by executable name/path.

## Non-Goals (MVP)
- Cross-platform Linux/macOS support (Windows 10/11 only for MVP).
- Deep packet inspection or firewall blocking UI.
