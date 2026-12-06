<div align="center">

# 🎚️ NetMixer

### **Windows Volume Mixer, but for your Internet.**

**Throttle any app from `100%` to `1%` or hit Smart Pause (`2 KB/s` keep-alive) straight from your Windows 11 System Tray — without killing your downloads.**

[![License: MIT](https://img.shields.io/badge/License-MIT-0EA5E9.svg?style=for-the-badge)](LICENSE)
[![Windows 10/11](https://img.shields.io/badge/Windows-10%20%2F%2011-2563EB.svg?style=for-the-badge&logo=windows)](https://github.com)
[![Rust Engine](https://img.shields.io/badge/Engine-Rust%20%2B%20WinDivert-F97316.svg?style=for-the-badge&logo=rust)](#architecture)
[![.NET 8 WPF](https://img.shields.io/badge/UI-.NET%208%20Fluent%20Dark-6366F1.svg?style=for-the-badge&logo=dotnet)](#architecture)

<br/>

<img src="assets/demo.gif" alt="NetMixer Live Demo" width="760" />

<br/>

**[⬇️ Download Latest Release (`v0.1.0`)](../../releases/latest)** · **[🚀 Quick Start](#-quick-start)** · **[🧠 How It Works](#-architecture)**

</div>

---

## 🔥 Why NetMixer Exists

Every Windows user knows this pain:
A game update, browser download, or sync tool starts eating **100% of your bandwidth** — and it has **no pause button** and **no speed limiter**. Your only choices are:
1. Suffer through lag and broken video calls, or
2. **Cancel the entire download** and lose gigabytes of progress.

Existing bandwidth tools look like 2005 sysadmin firewall spreadsheets and charge a subscription.

**NetMixer fixes this the way Windows should have built it:**
Click one icon next to your clock → drag any app's slider → done.

---

## ⚡ Features That Hit Different

- 🎚️ **EarTrumpet-Style Tray Flyout** — Native Windows 11 Fluent Dark UI right above your taskbar. Real app icons, zero clutter.
- ⏸️ **Smart Pause (`2 KB/s` Keep-Alive)** — Throttles paused apps to a tiny keep-alive trickle (or instant native Windows Firewall block) so you reclaim 99.9% of your connection immediately.
- 📈 **Auto-Peak Line Speed Detection** — Automatically learns your real internet peak speed (`Auto (59M)`) so `10%` on the slider actually means `10%` of *your* line.
- 🧹 **Clean App List + Collapsible System Section** — Automatically separates noisy OS, driver, and background services (`svchost`, `NVIDIA`, `postgres`, `python`, `Nahimic`) into a collapsible `System & Background Apps` drawer.
- 🦀 **Zero-GC Rust Packet Engine** — Handles IPv4 + IPv6 TCP/UDP traffic with a Dual Token Bucket shaper and instant cache-miss port attribution.
- 🛡️ **Zero Telemetry. 100% Open Source (MIT).** — Auto-cleans firewall rules on exit, persists your speed limits, and supports `Start with Windows`.

---

## 🆚 NetMixer vs. Traditional Tools

| | Traditional Limiters | **NetMixer** |
| :--- | :---: | :---: |
| **UX** | Clunky sysadmin tables & modals | **1-click Volume Mixer flyout** |
| **Per-App Control** | Manually type `500 KB/s` | **Live `0%–100%` slider + Instant Pause** |
| **Auto Line Speed** | Manual setup | **Auto-Peak Detection (`Auto`)** |
| **Background Noise** | Dumps 80 system processes in your face | **Auto-collapsed `System & Background Apps`** |
| **Engine** | Heavy / closed-source / telemetry | **Rust + .NET 8 · Open Source (MIT)** |
| **Price** | Paid / nagware | **Free forever** |

---

## 🚀 Quick Start

### Option 1: Download Pre-Built Release (Fastest)
1. Download **`NetMixer-v0.1.0-win-x64.zip`** from [**Releases**](../../releases/latest) and extract it.
2. Run **`NetMixer.exe`** — instant 1-click **Pause / Resume** works out of the box via native Windows Firewall.
3. *(Optional for live `0%–100%` speed sliders)* Drop `WinDivert.dll` + `WinDivert64.sys` (`x64` from [WinDivert 2.2.2](https://reqrypt.org/windivert.html)) into the same folder and restart NetMixer.

### Option 2: Build from Source
```powershell
# 1. Build Rust Packet Engine
cd engine
cargo build --release

# 2. Build Windows 11 Tray UI (.NET 8)
cd ..\ui\NetMixer.UI
dotnet build -c Release
```

---

## 🧠 Architecture

```text
┌───────────────────────────────┐     Named Pipe JSON-RPC      ┌──────────────────────────────────┐
│    NetMixer.UI (.NET 8 WPF)   │ ◄──────────────────────────► │      netmixer-engine (Rust)      │
│  • Fluent Dark Tray Flyout    │   \\.\pipe\netmixer-ipc      │  • WinDivert IPv4/IPv6 Shaper    │
│  • Real Icons & 0-100% Slider │                              │  • Dual Token Bucket + Auto-Peak │
│  • Collapsible System Drawer  │                              │  • Native Windows Firewall Mode  │
└───────────────────────────────┘                              └──────────────────────────────────┘
```

---

## 🧪 Tests

```powershell
cd engine && cargo test               # 8/8 Rust unit tests
cd ui\NetMixer.UI.Tests && dotnet test # 18/18 .NET unit tests
```

---

## ⭐ Support the Project

If you've ever wished Windows had a **Volume Mixer for your Internet**, drop a **Star ⭐** on this repo — it helps more people discover NetMixer!

## 📄 License
[MIT](LICENSE)
