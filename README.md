<p align="center">
  <img src="assets/atunnercode-icon.png" alt="ATunnerCode Icon" width="96" />
</p>

<h1 align="center">ATunnerCode</h1>

<p align="center">
  <strong>Windows Hardware & RAM Performance Engineering Utility</strong><br/>
  Ringan • Transparan • Tanpa Bloatware • Tanpa Driver Kernel Ring-0 Tersembunyi
</p>

---

**ATunnerCode** adalah utilitas tuning performa, daya, pembersih RAM native, dan audit kesehatan perangkat keras untuk laptop Windows — terkalibrasi penuh untuk **Lenovo ThinkPad T480s (Intel Core i7-8650U + UHD 620)** serta mendukung **berbagai kelas prosesor Intel U/P/H & AMD** melalui mesin **3-Layer Adaptive TDP/EPP**.

Untuk rancangan jangka panjang menuju *Universal Open-Source Laptop Tuner + AI Advisor*, lihat [ROADMAP.md](ROADMAP.md).

---

## Status Pengembangan (Pilar F)

| Fase | Status | Cakupan Utama |
|---|---|---|
| **Fase 1** | **Selesai** | Tuning ThinkPad T480s, engine native `WinMemoryCleaner`, integrasi ThrottleStop 9.6, Notifikasi Background, & Audit Transparansi |
| **Fase 2** | **Selesai** | **3-Layer Adaptive TDP/EPP Engine** (Intel U/P/H & AMD), **Preset Editor**, **Kalibrasi Pendingin 15 Detik**, **Battery Charge Threshold (ThinkPad `PWRMGRV` / OEM Smart Care)**, **Pitwall Telemetry UI**, & **Video Showcase (Remotion)** |
| **Fase 3** | **Selesai** | **Privacy-First Screen Time Engine** (`GetForegroundWindow` + `GetLastInputInfo` lokal 5 detik, kategorisasi otomatis, & tab **Activity & Insights**) |
| **Fase 4** | **Selesai** | **Gemini AI Advisor (BYOK + DPAPI + Safety Guardrails)**, **In-App GitHub Release Notifier**, **CI GitHub Actions**, [CONTRIBUTING.md](CONTRIBUTING.md), & **Lisensi MIT** ([LICENSE](LICENSE)) |
| **v2.2.0 (Rust)** | **Selesai** | **Migrasi Windows ke Pure Rust (`Iced` + Native Win32/COM/IOCTL/PDH)**, **0 Background CLI** (`powercfg`/`sc`/`schtasks`/`netsh` dihilangkan), **AMD RyzenAdj Tier-2 Adapter**, & **Single Portable `ATunnerCode.exe`** |

---

## Fitur Utama (Hingga Fase 2)

- **Pitwall Telemetry UI (Acid Volt Dark) & Ramah Pemula**
  - **68px Icon Rail** yang lega, font modern `Segoe UI Variable Text`, dan *tabular numerals*.
  - **Tour Guide Highlight Mode (Spotlight 5 Langkah)** otomatis saat pertama kali dibuka (atau lewat tombol **`? Panduan`**) + **Tooltip bahasa awam** + tombol **Auto-Setup Aman (1-Klik Pemula)** untuk pengguna baru.
  - **CPU & Thermal Oscilloscope ala Windows Task Manager:** Grid 2D penuh (*Load %*, *Dynamic Clock GHz* via `% Processor Performance`, dan *Suhu °C* 2-Layer `MSAcpi_ThermalZoneTemperature` + `Win32_PerfFormattedData_Counters_ThermalZoneInformation`).
- **3-Layer Adaptive TDP/EPP & Editable Presets**
  - Deteksi otomatis profil hardware (`HardwareProfiler`): model laptop, CPU (Intel & AMD Tier-1 Universal), core/thread, GPU, kecepatan RAM (MHz), `BaselineTdpWatts`, dan `MaxTurboGhz`.
  - 4 Mode Performa: **Hemat Baterai (Quiet)**, **Harian Seimbang (Sweet)**, **Performa / Gaming**, dan **Overclock Performa (Cooler Optimal)** — seluruh nilai **PL1, PL2, SpeedShift Min/Max, dan EPP** dapat dikustomisasi lewat **Preset Editor** sesuai *sweet spot* laptop Anda.
  - **Kalibrasi Pendingin 15 Detik** untuk menguji batas aman termal (*Thermal Ceiling*) sebelum tuning agresif.
- **Native RAM & Cache Optimizer (7 Area Memori Windows)**
  - Membersihkan *Working Set*, *Standby List*, *Standby List Low Priority*, *Modified Page List*, *Combined Page List*, *System File Cache*, *Modified File Cache*, dan *Registry Cache*.
  - **Auto-Clean Background** dengan **Safe Auto-Clean SSD Mode** (mencegah *write amplification* berlebihan pada SSD).
  - **Fullscreen-Aware Toast & Custom Sound:** Saat user bermain game/menonton di mode fullscreen, popup Toast otomatis disembunyikan dan hanya memutar suara notifikasi custom tertanam (`notify.mp3`).
- **Integrasi Tier-2 Opsional: Intel ThrottleStop & AMD RyzenAdj (Tanpa Driver Ring-0 Bawaan)**
  - **Intel (`ThrottleStop.exe`):** Mengatur **Long Power PL1**, **Short Power PL2**, **Sync MMIO**, **SpeedShift Min/Max**, dan **EPP** langsung ke `ThrottleStop.ini` (backup `.bak`, tautan unduhan resmi terverifikasi).
  - **AMD Ryzen (`ryzenadj.exe`):** Mengatur batas daya/termal **`STAPM` / `FAST` / `SLOW` PPT** & **`TCTL` Temp Limit** dengan *hardware-clamped safety bounds* dan eksekusi bersih (`CREATE_NO_WINDOW` + Win32 Job Object). Tanpa alat eksternal, Tier-1 Windows Power & EPP tetap berjalan penuh.
- **Battery Charge Threshold & Smart Care (ThinkPad / OEM)**
  - **ThinkPad Native (`PWRMGRV` / Lenovo WMI):** Mengatur batas *Start/Stop Charge Threshold* (mis. `40% – 80%`) langsung ke Lenovo Power Management Driver (otomatis disembunyikan di UI jika laptop tidak mendukung kontrol hardware).
  - **Universal OEM Smart Battery Alert:** Memantau persentase baterai di background dan memberi notifikasi Toast saat baterai mencapai batas cas atas atau batas aman bawah.
- **Kesehatan Perangkat, Diagnostik Repasta/Debu & Audit Transparansi**
  - **Health Score (`0–100`)** & **Diagnostik Repasta/Debu 3-Tingkat (`OPTIMAL` / `HANGAT` / `DISARANKAN BERSIH DEBU / REPASTA`)** berbasis rata-rata suhu idle, *thermal stress* `>= 88°C`, **Event ID 37**, dan *AC Clock-Drop*.
  - Laporan **BatteryReport**, **SSD & SMART**, **Folder Temp Cleaner**, serta **Audit Service 2-Kolom**.
- **Video Showcase (Remotion)**
  - Proyek animasi showcase Full HD (`1920×1080`, 30 fps) tersedia di folder [showcase-video](showcase-video/README.md) (`ATunnerCodeShowcase`).
- **Privacy-First Screen Time Engine (Tab *Activity & Insights*)**
  - Pelacak aktivitas lokal ringan setiap 5 detik menggunakan `GetForegroundWindow`, `GetWindowThreadProcessId`, dan `GetLastInputInfo` — **tanpa keylogger, tanpa screenshot, dan tanpa membaca URL/judul tab**.
  - Mengelompokkan aktivitas otomatis (*Work / Coding*, *Gaming / 3D*, *Media / Browsing*, *Idle*, *System*) beserta rasio pemakaian **AC vs Baterai**, daftar aplikasi teratas hari ini, serta ringkasan 7 hari di `ATunnerCode.screentime.json`.
- **Gemini AI Smart Preset Advisor (BYOK • Terenkripsi DPAPI)**
  - Menggunakan **Gemini Interactions API** dengan *Structured Output* untuk menganalisis profil hardware + ringkasan Screen Time lokal 7 hari, lalu memberi saran preset aman (`ClampToSafeBounds`) yang bisa diterapkan 1-klik.
  - API key pengguna disimpan terenkripsi menggunakan **Windows DPAPI (`ProtectedData`)**.
- **In-App GitHub Release Notifier & Open-Source CI**
  - Cek rilis terbaru di `AryaaaRpl/ATunnerCode` maksimal 1×/24 jam dan menampilkan banner download langsung jika ada versi baru.
  - Dilengkapi workflow CI GitHub Actions ([build.yml](.github/workflows/build.yml)), panduan kontribusi ([CONTRIBUTING.md](CONTRIBUTING.md)), dan lisensi **MIT** ([LICENSE](LICENSE)).

---

## Cara Build dari Source

> [!NOTE]
> File binary hasil kompilasi (`ATunnerCode.exe` dan `ATunnerCode.app`) tidak disertakan di repository Git. Setelah `git clone` atau `git pull`, **jalankan skrip build terlebih dahulu** sesuai sistem operasi Anda untuk menghasilkan aplikasi versi terbaru (atau unduh rilisan siap pakai di halaman **GitHub Releases**).

### Windows (`Rust 1.92+` • Pure Rust `Iced` + Native Win32/COM)

Membutuhkan **Rust stable toolchain (`1.92+`)** dengan target `x86_64-pc-windows-msvc` (CI GitHub Actions juga menghasilkan portable `ATunnerCode.exe` + `SHA256SUMS.txt` otomatis pada setiap push ke `main`):

```powershell
cargo build --workspace --release
```

Output binary portable tunggal (dengan ikon `assets/windows/app.ico`, manifest UAC `requireAdministrator` + `PerMonitorV2`, dan audio tertanam):

```powershell
.\target\release\ATunnerCode.exe
```

Verifikasi kualitas lokal:

```powershell
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### macOS (`Sequoia / Ventura+` • SwiftUI Native)

Membutuhkan **macOS 13+** dengan Xcode Command Line Tools (`swift`) — tanpa perlu instalasi `.NET SDK`:

```bash
./ATunnerCode-macOS/build_macos.sh
open ATunnerCode.app
```

### Argumen CLI Opsional

- `ATunnerCode.exe --self-test` (atau `ATunnerCode.app/Contents/MacOS/ATunnerCode --self-test`) — Menampilkan hasil deteksi hardware, konsumsi daya (Watt), power mode aktif, dan status RAM.
- `ATunnerCode.exe --clean` (atau `ATunnerCode.app/Contents/MacOS/ATunnerCode --clean`) — Menjalankan pembersihan cache RAM cepat via CLI.

---

## Transparansi Sistem, Hak Akses & Batasan Teknis

ATunnerCode dirancang dengan prinsip transparansi penuh agar pengguna dan penguji memahami cara kerjanya:

- **Mengapa Meminta Izin Administrator (`UAC`):**
  1. Memanggil `NtSetSystemInformation` dan mengaktifkan privilege memori (`SeProfileSingleProcessPrivilege`, `SeIncreaseQuotaPrivilege`, `SeDebugPrivilege`) untuk membersihkan cache RAM Windows.
  2. Membaca/mengatur skema daya lewat native Win32 `PowerProf` API (tanpa spawn `powercfg.exe`), mengatur Charge Threshold ThinkPad (`PWRMGRV`), menonaktifkan service opsional (`DiagTrack`, `SysMain`) via SCM API, dan membaca metrik kesehatan baterai/SSD (`IOCTL` / `MSFT_StorageReliabilityCounter`).
- **Apa yang TIDAK Dilakukan Aplikasi:**
  - Tidak memasang driver kernel Ring-0 pihak ketiga secara diam-diam.
  - Tidak mengirim data telemetri, tidak ada keylogger, dan tidak ada pengambilan layar.
  - Seluruh pengaturan sistem dan jaringan dapat dikembalikan 1-klik lewat tombol **Kembalikan ke Default Windows**.
- **Batasan Sensor Suhu & Voltase (Hasil Inspeksi `HWMonitor.exe`):**
  - Aplikasi pemantau hardware seperti CPUID HWMonitor menggunakan driver kernel Ring-0 (`CreateServiceW` + `DeviceIoControl` + `SetThreadAffinityMask`) untuk membaca MSR suhu per-core dan voltase VID langsung dari CPU.
  - Karena ATunnerCode menjaga keamanan tanpa memasang driver kernel sendiri, pemantauan termal menggunakan metode native berlapis: **Windows Event Log `Kernel-Processor-Power` (Event ID 37)**, **Context-Aware Clock-Drop Detector** (hanya aktif saat AC & bukan mode Hemat Baterai), serta **ACPI Thermal Zone** bila diekspos oleh BIOS.
