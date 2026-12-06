# 🚀 NetMixer Viral Launch Playbook (GitHub Trending + X/Twitter)

## 1. Before You Hit "Public" (Checklist)
- [ ] Record a **15-second crisp MP4/GIF** (1920x1080 or cropped to bottom-right taskbar):
  - Show a real download saturating your connection (e.g., Steam/Chrome).
  - Click NetMixer tray icon → drag slider from `100%` to `10%` → click `Pause`.
  - Save to `assets/demo.gif` and embed it at the top of `README.md`.
- [ ] Create a **GitHub Release (`v0.1.0`)** with a pre-built `.zip` containing `NetMixer.exe` + `netmixer-engine.exe` + `WinDivert.dll` + `WinDivert64.sys` so non-developers can run it in 10 seconds.
- [ ] Add GitHub **Topics**: `windows`, `windows-11`, `bandwidth-limiter`, `network-monitor`, `rust`, `dotnet`, `wpf`, `windivert`, `open-source`, `system-tray`.
- [ ] Launch Window: **Tuesday – Thursday, 13:00 – 16:00 UTC**.

---

## 2. X (Twitter) Launch Thread (Copy-Paste Ready)

**Tweet 1 (Attach native MP4 video — NO external link in main tweet!):**
> I got tired of Windows apps downloading massive files with no pause button — forcing you to choose between 100% lag or cancelling the download.
>
> So I built **NetMixer**:
>
> **Windows Volume Mixer, but for your Internet.** 🎚️
>
> • Per-app 0–100% bandwidth sliders in your System Tray
> • Smart Pause (keeps downloads alive at 2 KB/s)
> • Rust + WinDivert engine, native .NET 8 UI
> • 100% free & open source (MIT)
>
> Link in reply 👇

**Reply 1 (Immediately under Tweet 1):**
> GitHub repo + Windows release:
> https://github.com/<YOUR_USERNAME>/NetMixer
>
> Star ⭐ if you've ever wished Windows had this built in!

**Reply 2 (Technical credibility):**
> How Smart Pause works without killing your download:
>
> Dropping 100% of packets causes TCP timeouts and lost progress. Instead, NetMixer's Rust Token Bucket throttles paused apps to a 2 KB/s keep-alive floor — so the server keeps the socket open and resumes at full speed the second you unpause.

---

## 3. Hacker News (`Show HN`)
- **Title:** `Show HN: NetMixer – Windows Volume Mixer, but for your internet (Rust + .NET)`
- **First Comment:** Explain *why* you built it (EarTrumpet-style UX instead of NetLimiter sysadmin tables) and the `2 KB/s` Smart Pause keep-alive trick.

---

## 4. Reddit Posts
- **`r/opensource`** / **`r/windows11`** / **`r/software`**:
  - Title: `I built an open-source "Volume Mixer for your Internet" on Windows (per-app speed sliders + Smart Pause)`
  - Include the 15s GIF directly in the post + GitHub link in comments/body per subreddit rules.
