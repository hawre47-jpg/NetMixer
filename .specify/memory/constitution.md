# NetMixer Constitution

## Core Principles
1. **Volume Mixer UX First**: NetMixer is a Windows System Tray flyout, not a sysadmin table. Every feature must feel as effortless as Windows Volume Mixer / EarTrumpet.
2. **Engine / UI Separation**:
   - `netmixer-engine` (Rust): Zero-GC packet interception, process-to-socket attribution, Token Bucket rate limiting, and local Named Pipe JSON-RPC server.
   - `NetMixer.UI` (C# / .NET 8 WPF): Native Windows 11 System Tray flyout with real app icons, live speeds, 0%–100% sliders, and Smart Pause.
3. **Smart Pause (Never Kill Downloads)**: Pausing an app throttles it to a minimal keep-alive floor (`2 KB/s`) rather than dropping 100% of packets, preventing connection timeouts and lost download progress.
4. **Minimal & Verifiable**: No telemetry, no bloat, no external runtime dependencies beyond standard Windows + WinDivert driver. Every core algorithm (Token Bucket, IPC protocol, Percentage-to-Bps math) must have automated unit tests.
