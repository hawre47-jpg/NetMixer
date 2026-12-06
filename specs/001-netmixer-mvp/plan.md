# Architecture & Implementation Plan: NetMixer MVP

## Repository Layout
```text
NetMixer/
├── engine/                 # Rust workspace (netmixer-engine)
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs         # CLI / service entrypoint + IPC loop
│       ├── limiter.rs      # TokenBucket & BandwidthManager (unit-tested)
│       ├── process_map.rs  # Windows TCP/UDP socket -> PID -> ProcessInfo
│       ├── ipc.rs          # Named Pipe JSON-RPC protocol & framing
│       └── windivert.rs    # WinDivert packet loop (Windows feature-gated)
├── ui/                     # C# .NET 8 WPF Tray Flyout (NetMixer.UI)
│   ├── NetMixer.slnx / NetMixer.UI.csproj
│   ├── NetMixer.UI.Tests/  # xUnit tests for ViewModels & IPC client
│   └── ...
├── assets/                 # Banner / demo placeholders & icon
├── README.md               # Viral-ready GitHub README
└── LAUNCH_PLAYBOOK.md      # X/Twitter, Show HN, Reddit launch kit
```

## IPC Contract (`\\.\pipe\netmixer-ipc`, newline-delimited JSON)
- Request: `{"id":1,"method":"get_stats"}` -> Response: `{"id":1,"ok":true,"result":{"max_bps":12500000,"apps":[...]}}`
- Request: `{"id":2,"method":"set_limit","params":{"process":"chrome.exe","percent":10,"paused":false}}`
- Request: `{"id":3,"method":"set_max_bandwidth","params":{"mbps":100}}`

## Verification Strategy
1. `cargo test` in `engine/` covering Token Bucket math, Smart Pause floor (`2048 B/s`), percent-to-bps conversion, and IPC JSON serialization.
2. `dotnet test` in `ui/` covering speed formatting (`KB/s`, `MB/s`), slider percent clamping, and IPC payload serialization.
3. `cargo build --release` + `dotnet build -c Release` clean compilation.
