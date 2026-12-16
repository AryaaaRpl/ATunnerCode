# Roadmap & Rancangan Arsitektur Open-Source (Universal Laptop Tuner + AI Advisor)

Dokumen ini merangkum rancangan pengembangan jangka panjang dari **ThinkPad T480s Tuner** menjadi aplikasi Windows **open-source universal** yang dapat mendeteksi perangkat keras laptop apa pun secara otomatis, memahami konteks aktivitas pengguna melalui *screen time* lokal, dan memberikan rekomendasi tuning cerdas menggunakan **Gemini API**.

---

## 1. Visi & Prinsip Desain Open-Source

- **Privacy-First & Local-First:** Data aktivitas (*screen time*) dan profil hardware diproses serta disimpan secara lokal (SQLite/JSON). Tidak ada pengiriman data tanpa izin eksplisit pengguna, tidak ada *keylogger*, dan tidak ada *screenshot*.
- **BYOK (Bring Your Own Key) untuk Gemini API:** Pengguna memasukkan API key Gemini mereka sendiri (tersimpan terenkripsi via Windows DPAPI `ProtectedData`), sehingga proyek open-source tidak menanggung biaya server pusat.
- **Safety Guardrails (Anti-Brick):** AI hanya boleh merekomendasikan preset dan parameter yang sudah divalidasi oleh batas aman hardware (*hardware capability profile*) — bukan mengeksekusi nilai bebas ke MSR/registry secara mentah.
- **Modular Vendor Providers:** Setiap keluarga CPU/GPU/OEM diisolasi dalam adapter terpisah agar kontributor komunitas mudah menambahkan dukungan laptop baru.

---

## 2. Empat Pilar Arsitektur Masa Depan

```
┌────────────────────────────────────────────────────────────────────┐
│                        WPF Fluent Desktop UI                       │
│  Dashboard • Hardware Info • Screen Time Insights • AI Advisor     │
└───────────────────────────────┬────────────────────────────────────┘
                                │
        ┌───────────────────────┼───────────────────────┐
        ▼                       ▼                       ▼
┌───────────────┐      ┌────────────────┐      ┌─────────────────────┐
│   Hardware    │      │  Screen Time   │      │  Gemini AI Advisor  │
│  Auto-Detect  │      │ Context Engine │      │  (Interactions API) │
└───────┬───────┘      └───────┬────────┘      └──────────┬──────────┘
        │                      │                          │
        └──────────────────────┼──────────────────────────┘
                               ▼
┌────────────────────────────────────────────────────────────────────┐
│                    Unified Tuning Engine Layer                     │
│  • MemoryEngine (Win32 NT Native)                                  │
│  • PowerPlanProvider (powercfg / EPP / Turbo / iGPU)               │
│  • VendorAdapter: Intel | AMD Ryzen | NVIDIA/AMD dGPU | OEM EC     │
└────────────────────────────────────────────────────────────────────┘
```

### Pilar A — Universal Hardware Auto-Detection Engine
Saat ini fondasi awal sudah dibangun di [hardware.rs](crates/atunner-core/src/hardware.rs) dan [hardware_win.rs](crates/atunner-sys-win/src/hardware_win.rs) (migrasi dari modul legacy `HardwareProfiler.cs`). Pada versi universal, modul ini diperluas menjadi `HardwareCapabilityProfile`:
1. **CPU Fingerprinting (CPUID / WMI / Registry):**
   - Mendeteksi vendor & generasi: *Intel Core 6th–14th Gen / Core Ultra*, *AMD Ryzen 3000–8000 / AI 300*.
   - Menentukan kapabilitas tuning otomatis:
     - Apakah mendukung *Undervolt FIVR* atau terkunci *Plundervolt*?
     - Apakah mendukung kontrol TDP (*Intel PL1/PL2* via ThrottleStop/MMIO atau *AMD STAPM/PPT* via `RyzenAdj`)?
     - Apakah mendukung *SpeedShift EPP* vs *AMD CPPC*.
2. **GPU & Display Detection:**
   - Mendeteksi iGPU (*Intel UHD/Iris Xe/Arc*, *AMD Radeon*) dan dGPU (*NVIDIA RTX/GTX*, *AMD RX*).
   - Mengaktifkan opsi spesifik vendor secara dinamis (mis. *Intel DPST* hanya muncul jika ada Intel iGPU; *NVIDIA PowerMizer* muncul jika ada dGPU NVIDIA).
3. **Cooling & Power Headroom Awareness:**
   - Membaca kapasitas RAM, kecepatan RAM (MHz), status baterai/AC, dan profil termal dasar laptop (ultrabook tipis 15W vs laptop gaming 45W+).

### Pilar B — Privacy-First Screen Time & Activity Context Tracker
Mengapa *screen time* penting? Karena kebutuhan laptop saat **mengetik dokumen/coding** berbeda jauh dengan saat **gaming 3D** atau **rendering video**.
1. **Cara Kerja Teknis (Ringan & Tanpa Invasi Privasi):**
   - Menggunakan Win32 `GetForegroundWindow()` + `GetWindowThreadProcessId()` + `GetLastInputInfo()` setiap 5 detik (beban CPU < 0.1%).
   - **Hanya mencatat:** nama proses (`Code.exe`, `valorant.exe`, `chrome.exe`), durasi aktif, status AC/Baterai, dan kategori — **bukan** isi teks, URL penuh, atau isi layar.
2. **Kategori Aktivitas Otomatis (Rule-Based Lokal):**
   - `Work / Coding`: IDE (`Code`, `devenv`, `idea64`), Office, Terminal, Figma.
   - `Gaming / 3D`: Game launcher & engine (`DirectX`/`Vulkan` fullscreen processes).
   - `Media / Browsing`: Browser, video player, meeting app (`Zoom`, `Teams`, `Discord`).
   - `Idle`: Tidak ada input mouse/keyboard > 3 menit.
3. **Agregasi Harian/Mingguan:**
   - Disimpan ke database lokal (`SQLite` / JSON ringkas) berupa ringkasan harian, misalnya:
     `"7 hari terakhir: 62% Work/Coding (rata-rata di baterai), 28% Gaming (malam hari di charger), 10% Browsing"`.

### Pilar C — Integrasi Gemini API (Smart Preset Advisor)
Menggunakan **Gemini Interactions API** (`POST https://generativelanguage.googleapis.com/v1beta/interactions`) dengan **Structured Output (`response_format`)** agar jawaban AI selalu terstruktur, aman, dan bisa langsung diterapkan ke tombol UI:

1. **Input Konteks ke Gemini (Ringkas & Hemat Token):**
   - Profil Hardware terdeteksi (Model laptop, CPU, GPU, RAM, status AC/Baterai).
   - Ringkasan *Screen Time* 7 hari terakhir + aktivitas dominan saat ini.
   - Kondisi sistem terkini (RAM Usage %, suhu/power limit aktif).
2. **Konfigurasi Request (`response_format` JSON Schema):**
   ```json
   {
     "model": "gemini-3.8-flash",
     "input": "...",
     "response_format": {
       "type": "text",
       "mime_type": "application/json",
       "schema": {
         "type": "object",
         "properties": {
           "recommended_mode": { "type": "string" },
           "suggested_pl1_watts": { "type": "integer" },
           "suggested_pl2_watts": { "type": "integer" },
           "suggested_epp": { "type": "integer" },
           "ram_auto_clean_threshold_pct": { "type": "integer" },
           "reasoning_id": { "type": "string" },
           "safety_notes": { "type": "array", "items": { "type": "string" } }
         }
       }
     }
   }
   ```
3. **Contoh Output Terstruktur:**
   ```json
   {
     "recommended_mode": "BalancedDaily",
     "suggested_pl1_watts": 25,
     "suggested_pl2_watts": 44,
     "suggested_epp": 35,
     "ram_auto_clean_threshold_pct": 75,
     "reasoning_id": "Aktivitas Anda didominasi coding (62%) dan sering berpindah ke mode baterai. Mode Balanced 25W/44W dengan EPP 35 menjaga kompilasi cepat tanpa mengorbankan suhu dan baterai.",
     "safety_notes": [
       "Pastikan charger terhubung jika ingin beralih ke mode Overclock 44W/51W."
     ]
   }
   ```
3. **Mode Penggunaan AI:**
   - **On-Demand Advisor:** Tombol *"Minta Rekomendasi AI"* yang menampilkan penjelasan alasan dan tombol *"Terapkan Saran AI"*.
   - **Auto-Switch Opsional:** Jika pengguna mengizinkan, aplikasi dapat berpindah profil otomatis ketika mendeteksi transisi pola (mis. saat masuk sesi gaming di charger vs kembali bekerja di baterai).

### Pilar D — Evolusi ke "ATunnerCode Hardware & Battery Suite" (Setara Lenovo Vantage)
Mengubah ATunnerCode dari sekadar alat *CPU/RAM tuning* menjadi pusat manajemen perangkat keras lengkap layaknya **Lenovo Vantage** (tetapi ringan, bebas bloatware, dan terbuka untuk brand lain):

1. **Battery Health & Charge Threshold (Batas Pengisian Baterai):**
   - **ThinkPad (T480s & seri ThinkPad lain):** Mengatur *Start/Stop Charge Threshold* (contoh: mulai cas di `40%`, berhenti di `80%`) untuk memperpanjang umur baterai saat laptop sering dicolok charger — menggunakan interface resmi **ThinkPad Power Manager (`PWRMGRV` / ACPI `BCTG`/`BCSG`)** atau **WMI `Lenovo_BiosSetting`**.
   - **Universal Laptop Lain:** *Conservation Mode* untuk Lenovo IdeaPad/Legion, *ASUS Battery Health Charging*, *Dell Power Manager* WMI, serta laporan kesehatan baterai global via `IOCTL_BATTERY_QUERY_INFORMATION` (*Design Capacity vs Full Charge Capacity*, *Wear Level %*, *Cycle Count*).
2. **ThinkPad Hardware & Input Controls (BIOS WMI):**
   - Mengakses namespace `root\WMI` (`Lenovo_BiosSetting`, `Lenovo_SetBiosSetting`, `Lenovo_SaveBiosSettings`) untuk toggle langsung **Fn & Ctrl Swap**, **FnLock**, **Always On USB**, **Keyboard Backlight**, dan **Wake on AC** tanpa perlu masuk menu BIOS saat boot.
3. **Thermal & Fan Telemetry Dashboard:**
   - Pembacaan sensor suhu CPU/GPU, kecepatan kipas RPM (bila diekspos EC/ACPI atau HWiNFO shared memory), dan mode *Intelligent Cooling* (*Cool & Quiet* / *Balanced* / *Performance*).

---

### Pilar E — Strategi Distribusi & Auto-Update (Maintenance Aplikasi)
Bagaimana cara terbaik memberitahu dan mendistribusikan pembaruan aplikasi kepada pengguna?
- **Model Terpilih: Hybrid In-App Update Notifier + GitHub Releases (dengan Verifikasi SHA-256):**
  1. **Cek Versi Otomatis (Non-Intrusive):** Saat aplikasi dibuka (maksimal 1x/24 jam, bisa dinonaktifkan di Pengaturan), ATunnerCode mengecek endpoint publik `https://api.github.com/repos/AryaaaRpl/ATunnerCode/releases/latest` (tanpa API key).
  2. **Notifikasi Dalam Aplikasi:** Jika `tag_name` lebih baru dari versi terpasang, tampilkan banner halus di atas Dashboard berisi *Changelog ringkas* (*"Apa yang baru di v2.x"*) dan tombol **"Download Update dari GitHub Releases"**.
  3. **Mengapa Diarahkan ke GitHub Releases / Verifikasi SHA-256 (bukan silent auto-replace)?**
     - Karena ATunnerCode berjalan dengan hak akses **Administrator (`UAC`)**, menimpa file `.exe` secara diam-diam tanpa *Code Signing Certificate* berbayar berisiko memicu **Windows Defender SmartScreen**.
     - Mengarahkan pengguna ke **GitHub Releases** resmi (disertai `SHA256SUMS.txt` untuk verifikasi integritas) menjaga transparansi, keamanan, dan kepercayaan komunitas open-source.

---

### Pilar F — Rencana Rilis Open-Source
1. **Fase 1 (Selesai):** Tuning **ThinkPad T480s (i7-8650U)** + engine native **WinMemoryCleaner** + **ThrottleStop 9.6** + Notifikasi Background + **Hardware Health & Transparency**.
2. **Fase 2 (Selesai):** **3-Layer Adaptive TDP/EPP Engine** (`BaselineTdp × Rasio` untuk Intel U/P/H & AMD + *Kalibrasi Pendingin 15 Detik* + *Preset Editor*) + modul **Battery Charge Threshold & Smart Care** ThinkPad/OEM (`BatteryChargeThreshold.cs`) + **Pitwall Telemetry UI**.
3. **Fase 3 (Selesai):** **Privacy-First Screen Time Engine** (`ScreenTimeEngine.cs`: `GetForegroundWindow` + `GetLastInputInfo` lokal setiap 5 detik, penyimpanan `ATunnerCode.screentime.json`) + tab **Activity & Insights**.
4. **Fase 4 (Selesai — Gemini API Advisor & Rilis GitHub Publik):** Integrasi Gemini Interactions API (BYOK terenkripsi DPAPI + Safety Guardrails di `GeminiAdvisor.cs`), In-App GitHub Release Notifier (`UpdateChecker.cs`), CI GitHub Actions (`.github/workflows/build.yml`), `CONTRIBUTING.md`, dan lisensi **MIT** (`LICENSE`).
