# ATunnerCode

**ATunnerCode** adalah utilitas tuning performa, daya, dan optimasi RAM untuk laptop Windows — saat ini difokuskan dan terkalibrasi penuh untuk **Lenovo ThinkPad T480s (Intel Core i7-8650U + Intel UHD Graphics 620)** dengan visi berkembang menjadi **Universal Open-Source Laptop Tuner + AI Advisor** (lihat [ROADMAP.md](ROADMAP.md)).

---

## Fitur Saat Ini

- **Native RAM & Cache Optimizer (Terintegrasi dari Mesin WinMemoryCleaner)**
  - Membersihkan 7 area memori Windows (*Working Set*, *Standby List*, *Standby List Low Priority*, *Modified Page List*, *Combined Page List*, *System File Cache*, *Modified File Cache*, dan *Registry Cache*).
  - **Auto-Clean Background** berdasarkan interval waktu (menit) dan ambang batas pemakaian RAM (%).
  - **Sistem Notifikasi Background**: Popup Toast modern di pojok kanan bawah serta notifikasi System Tray Balloon yang dapat dikustomisasi (Auto-Clean, Manual, dan tombol Tes Notifikasi).
- **Tuning CPU i7-8650U & Intel UHD Graphics 620**
  - 4 Profil Cepat 1-Klik: **Hemat Baterai**, **Harian Seimbang**, **Performa / Gaming**, dan **Overclock Performa (Cooler Optimal)**.
  - Fine-tuning Turbo Boost Mode, SpeedShift EPP (`0–100`), Min/Max CPU State (%), UHD 620 Power Plan, Cooling Policy, serta toggle **Intel DPST** (menstabilkan kecerahan & kontras layar).
- **Integrasi ThrottleStop 9.6 (Format MSR `0x610` & SpeedShift)**
  - Mengatur **Long Power PL1**, **Short Power PL2**, **Sync MMIO**, **SpeedShift Min/Max Multiplier (`1–42x`)**, dan **EPP** langsung ke `ThrottleStop.ini` sambil mempertahankan konfigurasi lain.
  - Preset *Cool 15W/25W*, *Sweet Spot 25W/44W*, *Performa 35W/44W*, dan *Overclock Cooler 44W/51W*.
- **Optimasi Sistem & Latensi Jaringan**
  - Toggle *Telemetry (`DiagTrack`)*, *SysMain (Superfetch)*, *Windows Power Throttling*, *TCP Nagle (`TCPNoDelay` & `TcpAckFrequency`)*, dan *Windows Game Mode* — lengkap dengan tombol **Restore Defaults**.
- **Deteksi Hardware Otomatis (`HardwareProfiler`)**
  - Mendeteksi model perangkat, BIOS, CPU, core/thread, GPU, kapasitas & kecepatan RAM (MHz) secara otomatis.

---

## Cara Build dari Source

Membutuhkan Windows dengan **.NET Framework 4.0+ (`csc.exe` x64)** — tanpa perlu instalasi SDK tambahan:

```bat
cd T480sTuner
build.bat
```

Output akan dihasilkan di `ATunnerCode.exe` (dengan manifest Administrator/UAC dan ikon tertanam).

### Argumen CLI Opsional

- `ATunnerCode.exe --self-test` — Menampilkan hasil deteksi hardware, power scheme aktif, dan status RAM.
- `ATunnerCode.exe --clean` — Menjalankan pembersihan RAM cepat via CLI.

---

## Transparansi Sistem, Hak Akses & Batasan Teknis

ATunnerCode dirancang dengan prinsip transparansi penuh agar pengguna dan penguji memahami cara kerjanya:

- **Mengapa Meminta Izin Administrator (`UAC`):**
  1. Memanggil `NtSetSystemInformation` dan mengaktifkan privilege memori (`SeProfileSingleProcessPrivilege`, `SeIncreaseQuotaPrivilege`, `SeDebugPrivilege`) untuk membersihkan cache RAM Windows.
  2. Membaca/mengatur skema daya (`powercfg` / `PowerSchemes` Registry), menonaktifkan service opsional (`DiagTrack`, `SysMain`), dan membaca metrik kesehatan SSD (`MSFT_StorageReliabilityCounter`).
- **Apa yang TIDAK Dilakukan Aplikasi:**
  - Tidak memasang driver kernel Ring-0 pihak ketiga secara diam-diam.
  - Tidak mengirim data telemetri, tidak ada keylogger, dan tidak ada pengambilan layar.
  - Seluruh pengaturan sistem dan jaringan dapat dikembalikan 1-klik lewat tombol **Kembalikan ke Default Windows**.
- **Batasan Sensor Suhu & Voltase (Hasil Inspeksi `HWMonitor.exe`):**
  - Aplikasi pemantau hardware seperti CPUID HWMonitor menggunakan driver kernel Ring-0 (`CreateServiceW` + `DeviceIoControl` + `SetThreadAffinityMask`) untuk membaca MSR suhu per-core dan voltase VID langsung dari CPU.
  - Karena ATunnerCode menjaga keamanan tanpa memasang driver kernel sendiri, pemantauan termal menggunakan metode native berlapis: **Windows Event Log `Kernel-Processor-Power` (Event ID 37)**, **Context-Aware Clock-Drop Detector** (hanya aktif saat AC & bukan mode Hemat Baterai), serta **ACPI Thermal Zone** bila diekspos oleh BIOS.

---

## Rencana Pengembangan Selanjutnya

Lihat [ROADMAP.md](ROADMAP.md) untuk rancangan lengkap fase berikutnya:
1. Universal Hardware Auto-Detection (Intel, AMD Ryzen, NVIDIA/AMD dGPU).
2. Privacy-First Screen Time & Activity Context Tracker (lokal tanpa keylogger/screenshot).
3. Integrasi **Gemini Interactions API** (BYOK + Structured Output) sebagai AI Smart Preset Advisor.
4. Rilis penuh Open-Source (Lisensi MIT).
