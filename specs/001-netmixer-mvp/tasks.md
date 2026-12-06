# Tasks: NetMixer MVP

- [x] Initialize Spec Kit structure and project constitution
- [ ] Implement `engine` (Rust):
  - [ ] `limiter.rs`: TokenBucket, SmartPause (`2048 B/s`), per-process rules & unit tests
  - [ ] `ipc.rs`: Named Pipe server + JSON-RPC request/response types & unit tests
  - [ ] `process_map.rs`: Windows IP Helper (`GetExtendedTcpTable` / `GetExtendedUdpTable`) PID & exe name resolver
  - [ ] `windivert.rs`: WinDivert packet interception & shaping loop (with clean fallback/mock mode when driver not loaded)
  - [ ] `main.rs`: Engine runtime tying shaper, stats sampler, and Named Pipe IPC together
- [ ] Implement `ui` (C# .NET 8 WPF):
  - [ ] `NetMixer.UI`: System Tray icon + borderless Windows 11 dark flyout positioned above taskbar
  - [ ] Named Pipe IPC client + live polling (`500ms`) + demo-mode fallback when engine isn't elevated
  - [ ] App row with real `.exe` icon extraction, live DL/UL speed, 0–100% slider, and Smart Pause button
  - [ ] `NetMixer.UI.Tests`: xUnit tests for ViewModel & IPC client
- [ ] Verify `cargo test`, `cargo build --release`, `dotnet test`, `dotnet build -c Release`
- [ ] Author viral `README.md`, `.gitignore`, `LICENSE` (MIT), and `LAUNCH_PLAYBOOK.md`
