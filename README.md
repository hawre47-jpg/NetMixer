# 🎚️ NetMixer

**Windows Volume Mixer, but for your Internet.**

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform: Windows 10/11](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6.svg)](#)
[![Engine: Rust + WinDivert](https://img.shields.io/badge/Engine-Rust%20%2B%20WinDivert-orange.svg)](#architecture)
[![UI: .NET 8 WPF](https://img.shields.io/badge/UI-.NET%208%20WPF-512BD4.svg)](#architecture)

> Ever had an app downloading a massive update with **no pause button** — forcing you to choose between **100% bandwidth saturation** or **cancelling the whole download**?
>
> **NetMixer** puts a familiar **Volume Mixer flyout** in your Windows System Tray: drag any app's slider from `100%` down to `10%`, or hit **Smart Pause** to freeze it at a `2 KB/s` keep-alive floor without breaking the connection.

---

<p align="center">
  <img src="assets/demo.gif" alt="NetMixer Demo" width="700" />
</p>

---

## ✨ Why NetMixer?

| Feature | Traditional Limiters | **NetMixer** |
| :--- | :--- | :--- |
| **UX** | Complex sysadmin tables & right-click modals | **1-click System Tray flyout** (Volume Mixer style) |
| **Control** | Type `500 KB/s` manually | **0% – 100% live slider** per app |
| **Smart Pause** | Drops packets → download times out | **2 KB/s keep-alive floor** → resumes cleanly |
| **Core** | Heavy runtime or telemetry | **Rust** packet shaper + native **.NET 8 WPF** UI |
| **Price** | Paid / nagware | **100% Free & Open Source (MIT)** |

---

## 🚀 Quick Start (Build from Source)

### Prerequisites
- Windows 10 / 11 (x64)
- [Rust (stable MSVC)](https://rustup.rs/)
- [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0)
- *(Optional for live packet shaping)* [WinDivert 2.2](https://reqrypt.org/windivert.html) (`WinDivert.dll` + `WinDivert64.sys` placed beside `netmixer-engine.exe`, run as Administrator).

### 1. Build the Rust Packet Engine
```powershell
cd engine
cargo build --release
```

### 2. Build & Run the Windows Tray UI
```powershell
cd ui\NetMixer.UI
dotnet build -c Release
```
Copy `engine\target\release\netmixer-engine.exe` into `ui\NetMixer.UI\bin\Release\net8.0-windows\` (alongside `WinDivert.dll` + `WinDivert64.sys` for full shaping), then launch **`NetMixer.exe`**.

---

## 🧠 Architecture

```text
┌─────────────────────────────┐      Named Pipe (JSON-RPC)      ┌──────────────────────────────┐
│   NetMixer.UI (.NET 8 WPF)  │ ◄─────────────────────────────► │   netmixer-engine (Rust)     │
│  • System Tray Flyout       │   \\.\pipe\netmixer-ipc         │  • WinDivert Packet Shaper   │
│  • App Icons & 0-100% Slider│                                 │  • Dual Token Bucket Limiter │
│  • Smart Pause (2 KB/s)     │                                 │  • IP Helper PID Mapper      │
└─────────────────────────────┘                                 └──────────────────────────────┘
```

---

## 🧪 Running Tests

```powershell
# Rust engine tests (Token Bucket, Smart Pause math, IPC, IPv4 parser)
cd engine && cargo test

# .NET UI tests (Speed formatting, clamping, IPC DTOs)
cd ui\NetMixer.UI.Tests && dotnet test
```

---

## 📄 License
[MIT](LICENSE)
