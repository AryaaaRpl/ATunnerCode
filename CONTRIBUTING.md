# Berkontribusi ke ATunnerCode

Terima kasih sudah tertarik berkontribusi ke **ATunnerCode**!

## 1. Persyaratan Build

### Windows (Rust 1.92+ Workspace)
- Windows 10 / 11 (x64) dengan **Rust stable toolchain (`1.92+`)** dan target `x86_64-pc-windows-msvc`.
- Tidak memerlukan Visual Studio IDE penuh atau .NET SDK (cukup MSVC Build Tools standar untuk target `msvc`).

```powershell
cargo build --workspace --release
```

Verifikasi kualitas sebelum membuat Pull Request:

```powershell
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### macOS (`ATunnerCode-macOS`)
- macOS 13+ dengan Xcode Command Line Tools (`swift`).

```bash
./ATunnerCode-macOS/build_macos.sh
```

## 2. Struktur Workspace & Aturan Kode
- **Struktur Cargo Workspace:**
  - `crates/atunner-core/` — logika inti platform-agnostic (`hardware`, `power`, `memory`, `telemetry`, `health`, `tweaks`, `battery_threshold`, `screentime`, `ai`, `updater`, `vendor/`).
  - `crates/atunner-sys-win/` — adapter native Win32, COM, WMI, IOCTL, PDH, DPAPI, dan IPC.
  - `crates/atunner-cli/` — handler CLI (`--self-test`, `--clean`).
  - `crates/atunner-app/` — aplikasi desktop `Iced 0.14`, system tray, dan audio notifikasi.
- **Kualitas & Keamanan:**
  - Hindari `.unwrap()` pada jalur produksi non-test dan pastikan `cargo clippy --workspace --all-targets -- -D warnings` lolos tanpa warning.
  - **Privacy & Safety Guardrails:**
    - Jangan menambahkan driver kernel Ring-0 tersembunyi, keylogger, atau pengambilan layar.
    - Semua rekomendasi tuning dan adapter hardware baru wajib melalui batas aman di `crates/atunner-core/src/power.rs`, `crates/atunner-core/src/ai.rs` (`clamp_to_safe_bounds`), serta `crates/atunner-core/src/vendor/` (`throttlestop.rs`, `ryzenadj.rs`).

## 3. Cara Menambah Dukungan Laptop / Vendor Baru
1. Tambahkan deteksi profil prosesor atau OEM di `crates/atunner-core/src/hardware.rs` dan `crates/atunner-sys-win/src/hardware_win.rs`.
2. Untuk kontrol Charge Threshold OEM baru (mis. ASUS/Dell/HP), tambahkan implementasi `BatteryThresholdBackend` di `crates/atunner-core/src/battery_threshold.rs` dan `crates/atunner-sys-win/src/battery_win.rs`.
3. Untuk adapter tuning Tier-2 baru, tambahkan modul di `crates/atunner-core/src/vendor/`.
4. Jalankan `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, dan `.\target\debug\ATunnerCode.exe --self-test` sebelum membuat Pull Request.
