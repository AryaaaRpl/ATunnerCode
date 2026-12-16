# Stage 1 Research Report: Audit Repo ATunnerCode & Rencana Migrasi Desktop App ke Rust

- **Repositori**: `https://github.com/AryaaaRpl/ATunnerCode.git` (branch `main`, HEAD `f53f653`)
- **Lingkup**: Audit menyeluruh codebase existing, klasifikasi total pemanggilan CLI/subprocess background, evaluasi stack Rust desktop, peta penyempurnaan kematangan, risiko migrasi, dan daftar keputusan untuk Stage 2 (Arsitektur).
- **Prinsip Kunci**: Paritas fitur penuh, lebih stabil & bersih, **eliminasi proses background command line** (ganti native Rust/OS API) kecuali yang benar-benar tak tergantikan.

---

## 1. Inventaris & Audit Repositori

### 1.1 Struktur & Tech Stack Saat Ini
Repositori saat ini memuat **dua aplikasi terpisah** (dual-codebase):

| Direktori | Platform | Tech Stack | Build & CI | Test Coverage |
|---|---|---|---|---|
| `ATunnerCode/` | **Windows (x64)** | C# 5 / **.NET Framework 4.0+ WPF** (100% code-behind, tanpa file `.xaml`, + `System.Windows.Forms` untuk Tray & Screen) | `ATunnerCode/build.bat` (panggil langsung `csc.exe` x64, tanpa `.csproj`/NuGet) + `.github/workflows/build.yml` | **0 unit test** |
| `ATunnerCode-macOS/` | **macOS 13+** | Swift 5.9 / **SwiftUI** (`Package.swift`, AppKit, IOKit, Security, AVFoundation) | `ATunnerCode-macOS/build_macos.sh` (`swift build -c release` → `ATunnerCode.app`) | **5 test suite Swift** (~238 KB di `ATunnerCode-macOS/Tests/ATunnerCodeTests/`) |

### 1.2 Inventaris Modul & Fitur End-to-End (Windows `ATunnerCode/`)

| Modul / File | Peran & Fitur Aktual | Interaksi OS / Eksternal |
|---|---|---|
| `ATunnerCode/Program.cs` | Entry point: CLI `--self-test`, `--clean`; single-instance `Mutex("ATunnerCode_SingleInstance_Mutex")`; launch WPF `MainWindow` (`ShutdownMode.OnExplicitShutdown`). | Win32 Mutex, Console stdout |
| `ATunnerCode/app.manifest` | `requireAdministrator` (UAC wajib saat start), PerMonitorV2 DPI awareness, Windows 10/11 compatibility. | UAC Manifest |
| `ATunnerCode/Core/NativeMethods.cs` | P/Invoke: `GlobalMemoryStatusEx`, `CallNtPowerInformation`, `GetSystemTimes`, `GetSystemPowerStatus`, `OpenProcessToken`/`LookupPrivilegeValue`/`AdjustTokenPrivileges`, `NtSetSystemInformation`, `EmptyWorkingSet`, `SetSystemFileCacheSize`, `CreateFile`/`FlushFileBuffers`, `DwmSetWindowAttribute`, `GetForegroundWindow`, `GetWindowThreadProcessId`, `GetLastInputInfo`, `GetWindowRect`, `SHQueryUserNotificationState`. | `kernel32`, `advapi32`, `ntdll`, `psapi`, `powrprof`, `dwmapi`, `user32`, `shell32` |
| `ATunnerCode/Core/HardwareProfiler.cs` | Deteksi Manufacturer, Model, BIOS, CPU, Core/Thread, MaxClock, GPU, RAM GB & MHz, klasifikasi chip Intel (U/G/P/H/HX) & AMD Ryzen (U/H/HS/HX) → `BaselineTdpWatts` & `MaxTurboMultiplier`. | Registry `HKLM\HARDWARE\DESCRIPTION\...`, WMI (`Win32_Processor`, `Win32_VideoController`, `Win32_PhysicalMemory`) |
| `ATunnerCode/Core/CpuMonitor.cs` | Sampling 1.5s: AC/Battery %, CPU Load % (`GetSystemTimes`), Frequency (`CallNtPowerInformation` + `PerformanceCounter("% Processor Performance")`), async 2s Thermal 2-layer (`MSAcpi_ThermalZoneTemperature` → `Win32_PerfFormattedData_Counters_ThermalZoneInformation`) + Battery Power Draw (`BatteryStatus` WMI, fallback estimasi beban). | Win32, PDH/PerfCounter, WMI (`root\WMI`, `root\CIMV2`) |
| `ATunnerCode/Core/PowerTuner.cs` | 4 preset adaptif (`BatteryEco`, `BalancedDaily`, `PerformanceGaming`, `OverclockSustained`) + Custom AC tuning + Preset Override + ThermalCeiling clamp + live state reader + toggle Intel DPST (`FeatureTestControl` bit `0x10`). | **`powercfg.exe`**, Registry `PowerSchemes` & Display Class `0000` |
| `ATunnerCode/Core/MemoryEngine.cs` | Pembersih RAM native 8 flag (`WorkingSet`, `StandbyList`, `StandbyListLowPriority`, `ModifiedPageList`, `CombinedPageList`, `SystemFileCache`, `ModifiedFileCache`, `RegistryCache`) + daftar exclusion proses + Safe Auto-Clean SSD Mode (skip WorkingSet <85%). | `NtSetSystemInformation`, `EmptyWorkingSet`, `SetSystemFileCacheSize`, `FlushFileBuffers` (`\\.\C:`), Privilege token |
| `ATunnerCode/Core/ThrottleStopHelper.cs` | Opsional Intel Tier-2: auto-detect lokasi `ThrottleStop.exe`, tulis hex MSR `0x610` (`POWERLIMITEAX`/`POWERLIMITEDX`, `SyncMMIO`, `SSTMin`/`SSTMax`, `EnPerfPref0..3`) ke `ThrottleStop.ini` (+ `.bak`), kill & relaunch `ThrottleStop.exe`, fallback buka halaman download TechPowerUp. | File I/O (`ThrottleStop.ini`), `Process.Start` / `Process.Kill` |
| `ATunnerCode/Core/SystemTweaks.cs` | Toggle `DiagTrack` (+ `AllowTelemetry=0`), `SysMain`, `PowerThrottlingOff`, TCP Nagle (`TcpAckFrequency`/`TCPNoDelay` + `netsh` autotuning), Game Mode, Auto-Run on Startup via Task Scheduler (`/RL HIGHEST`), dan `RestoreDefaults()`. | **`sc.exe`**, **`netsh.exe`**, **`schtasks.exe`**, `ServiceController`, Registry HKLM/HKCU |
| `ATunnerCode/Core/BatteryChargeThreshold.cs` | Deteksi & kontrol ThinkPad Charge Threshold (`PWRMGRV` Registry + restart service `IBMPMSVC`/`PowerMgr`) atau deteksi `Lenovo_BiosSetting` WMI; fallback Universal Smart Battery Care Alert (Toast). | Registry `HKLM\SOFTWARE\...\Lenovo\PWRMGRV\Data`, WMI `root\WMI`, `ServiceController` |
| `ATunnerCode/Core/HardwareHealthEngine.cs` | Health Score `0–100`, Battery Wear/Cycles, SSD SMART (`MSFT_StorageReliabilityCounter`), Thermal Event ID 37 (7 hari), AC Clock-Drop & High-Temp Stress `>=88°C`, Diagnostik Repasta/Debu 3-tingkat, OS Uptime & RebootRequired, `%TEMP%` + `Windows\Temp` cleaner, Audit 5 service/setting. | **`powercfg.exe /batteryreport`**, EventLog API, WMI Storage/CIMV2/WMI, Registry, File I/O |
| `ATunnerCode/Core/ScreenTimeEngine.cs` | Pelacak aktivitas lokal setiap 5 detik (`GetForegroundWindow` + `GetLastInputInfo`, threshold idle 180s), 5 kategori rule-based, simpan 14 hari ke `ATunnerCode.screentime.json`, ringkasan 7 hari & rasio AC/Baterai. | Win32 User32, JSON file di folder exe |
| `ATunnerCode/Core/GeminiAdvisor.cs` | BYOK Gemini Interactions API (`/v1beta/interactions`, model `gemini-2.5-flash`) + fallback `:generateContent`, enkripsi API key via Windows DPAPI (`ProtectedData`), Structured JSON Output + `ClampToSafeBounds()`. | HTTPS (`HttpClient`), DPAPI |
| `ATunnerCode/Core/UpdateChecker.cs` | Cek GitHub Releases API (`AryaaaRpl/ATunnerCode/releases/latest`) maks 1×/24 jam, tampilkan banner update. | HTTPS (`HttpClient`) |
| `ATunnerCode/Core/NotificationHelper.cs` | Deteksi fullscreen (`SHQueryUserNotificationState` + `GetWindowRect`), ekstrak & putar embedded `notify.mp3` via WPF `MediaPlayer`. | Win32 Shell32/User32, `%TEMP%\ATunnerCode_notify.mp3` |
| `ATunnerCode/Core/AppSettings.cs` | Konfigurasi aplikasi (`ATunnerCode.settings.json`, fallback baca legacy `T480sTuner.settings.json`) di `AppDomain.CurrentDomain.BaseDirectory`. | JSON (`JavaScriptSerializer`) |
| `ATunnerCode/UI/MainWindow.cs` (+ `ModernTheme.cs`, `PresetEditorWindow.cs`, `ToastWindow.cs`, `UiIcons.cs`) | **Monolith 3.912 baris (198 KB)**: 7 halaman navigasi (Dashboard, Pembersih RAM, CPU & iGPU, ThrottleStop, Optimasi Sistem, Kesehatan & Transparansi, Activity & AI), 2D Oscilloscope Canvas, 5-step Spotlight Tour Guide, 15s Thermal Calibration, 1-Click Safe Auto-Setup, Collapsible Log Drawer, System Tray (`NotifyIcon`), custom floating `ToastWindow`. | WPF + WinForms Tray + DWM Dark Titlebar |

---

### 1.3 Bug, Bottleneck & Technical Debt Terverifikasi di Kode Saat Ini

1. **Background CLI Loop setiap 4,5 detik (`PowerTuner.cs:145, 155-156` + `MainWindow.cs:3304`)**:
   `RefreshLivePowerStateAsync()` berjalan tiap 4,5 detik. Pada hampir semua instalasi Windows, nilai registry `FriendlyName` Power Scheme diawali `@` (mis. `@%SystemRoot%\system32\powrprof.dll,-235,Balanced`), sehingga kondisi `schemeName.StartsWith("@")` **selalu true** → aplikasi **men-spawn `powercfg.exe /getactivescheme` di background setiap 4,5 detik selama aplikasi hidup**.
2. **Spawn Massal 15 Proses `powercfg.exe` Sekaligus (`PowerTuner.cs:232-284, 341-350`)**:
   Setiap klik ganti profil menjalankan `7 × SetAcDc` (14 proses) + `1 × /setactive scheme_current` = **15 subprocess `powercfg.exe` berurutan**.
3. **Risiko Pipe Deadlock & Abai Timeout (`PowerTuner.cs:356-368`)**:
   `RedirectStandardOutput = true` dan `RedirectStandardError = true` aktif bersamaan, tetapi hanya `StandardOutput.ReadToEnd()` yang dibaca secara sinkron **sebelum** `WaitForExit(4000)`. `StandardError` tidak pernah di-drain (berisiko deadlock jika buffer penuh) dan `ReadToEnd()` mengabaikan timeout 4 detik.
4. **Polling WMI Berat setiap 2 Detik (`CpuMonitor.cs:147-236`)**:
   Membuat 3 `ManagementObjectSearcher` baru (`MSAcpi_ThermalZoneTemperature`, `Win32_PerfFormattedData_Counters_ThermalZoneInformation`, `BatteryStatus`) tiap 2 detik → memicu beban CPU/RAM `WmiPrvSE.exe` terus-menerus.
5. **Race Condition & Korupsi Delta CPU (`CpuMonitor.cs:35-37, 73-87, 196, 227-241` + `MainWindow.cs:2541, 3162`)**:
   - `RefreshLivePowerStateAsync()` dan `RequestAiRecommendationAsync()` memanggil `_cpuMonitor.Sample()` di luar jadwal timer 1,5 detik, merusak perhitungan delta `_prevIdle/_prevKernel/_prevUser` & `_perfCounter.NextValue()`.
   - Field `_cachedTempC`, `_cachedBattWatts`, `_cachedBattSource` diakses lintas UI thread & ThreadPool tanpa lock/atomic.
6. **Bug Fitur "Terapkan Saran AI" (`MainWindow.cs:2457-2467`)**:
   Tombol *"Terapkan Saran AI ke Sistem"* hanya menerapkan enum profil dasar (`ApplyPowerProfileAsync(prof)`) dan `RamAutoCleanThresholdPct`. Nilai `SuggestedPl1Watts`, `SuggestedPl2Watts`, dan `SuggestedEpp` dari Gemini **hanya dicatat di log dan tidak pernah diterapkan** ke preset/ThrottleStop!
7. **Bug `RestoreDefaults()` Tidak Lengkap (`SystemTweaks.cs:46-55`)**:
   Tidak memulihkan `AllowTelemetry` (baris 18), `AutoGameModeEnabled`/`AllowAutoGameMode` (baris 39–40), maupun `netsh int tcp set global autotuninglevel`.
8. **Bug Auto-Download ThrottleStop Selalu Gagal (`ThrottleStopHelper.cs:72-81`)**:
   `WebClient.DownloadData(OfficialDownloadPage)` mengunduh halaman HTML mirror selector TechPowerUp lalu memeriksa magic bytes ZIP (`0x50 0x4B`), sehingga selalu gagal dan fallback ke browser.
9. **Bug Hardcode Adapter Index Intel DPST (`PowerTuner.cs:304, 324`)**:
   Mengunci path registry display `\0000`. Pada laptop dual-GPU (Intel iGPU + NVIDIA/AMD dGPU), index `0000` bisa merujuk ke dGPU, bukan Intel iGPU.
10. **Bug CLI `--self-test` & `--clean` Bisu di Terminal (`Program.cs:26-49` + `build.bat:10`)**:
    Dikompilasi dengan `/target:winexe` tanpa `AttachConsole(ATTACH_PARENT_PROCESS)`, sehingga `Console.WriteLine` tidak muncul di `cmd`/PowerShell kecuali di-redirect.
11. **Penyimpanan Konfigurasi Rapuh & Non-Atomic (`AppSettings.cs:100, 127-135` + `ScreenTimeEngine.cs:83, 113-126`)**:
    Menulis langsung ke folder binary (`BaseDirectory`) tanpa atomic rename → gagal diam-diam (`catch {}`) jika dipasang di `C:\Program Files`, dan rentan corrupt JSON jika crash saat write.
12. **UI Thread Blocking saat Startup (`MainWindow.cs:1941`)**:
    `BuildTweaksPage()` memanggil `SystemTweaks.IsAutoStartEnabled()` (spawning `schtasks.exe /Query`) secara sinkron saat konstruksi window.
13. **Hardcode Threshold & Drift Versi/Naming**:
    - `HardwareHealthEngine.cs:110` mengunci threshold AC throttle `< 1.85 GHz` untuk semua CPU (false positive pada CPU base clock < 1.8 GHz).
    - Versi tidak sinkron: `UpdateChecker.cs:19` (`2.0.0`), `app.manifest:3` (`2.1.0.0`), `ThrottleStopHelper.cs:74` (`2.1`).
    - Residu legacy: namespace `T480sTuner`, enum `T480sProfile`, label UI `"Preset Cepat ThinkPad T480s"` (`MainWindow.cs:1761`), `Thread.Sleep(110..220)` buatan untuk animasi progress bar.
    - Monolith `MainWindow.cs` (3.912 baris) menyulitkan pemeliharaan dan pengujian.

---

## 2. Audit Background Command Line & Subprocess

### 2.1 Audit Lengkap Windows (`ATunnerCode/`)

Semua 6 kategori pemanggilan proses eksternal di codebase Windows telah dipetakan:

| # | Lokasi (`file:line`) | Perintah Saat Ini | Frekuensi / Trigger | Klasifikasi | Pengganti Native Rust / OS API & Alasan |
|---|---|---|---|---|---|
| 1 | `Core/PowerTuner.cs:145, 155-156` | `powercfg.exe /getactivescheme` | **Background loop tiap 4,5 detik** (jika `FriendlyName` diawali `@`) | **A. Ganti Native** | **`powrprof.dll` via crate `windows`** (`Win32::System::Power`): `PowerGetActiveScheme()` + `PowerReadFriendlyName()`. Nol subprocess, <1 ms. |
| 2 | `Core/PowerTuner.cs:282, 294, 343-349` | `powercfg.exe /setacvalueindex`, `/setdcvalueindex`, `/setactive scheme_current` | **15× per klik profil**, **7× per custom apply**, + auto-switch AC↔DC | **A. Ganti Native** | **`powrprof.dll` via crate `windows`**: `PowerWriteACValueIndex()`, `PowerWriteDCValueIndex()`, `PowerSetActiveScheme()`. Eliminasi 100% spawn `powercfg.exe`. *(Bonus: baca setting lewat `PowerReadACValueIndex`/`PowerReadDCValueIndex` alih-alih parse manual Registry).* |
| 3 | `Core/HardwareHealthEngine.cs:155-163` | `powercfg.exe /batteryreport /xml /output "%TEMP%\atunner_batt_report.xml"` | Startup + setiap klik *Pindai Ulang* di tab Health | **A. Ganti Native** | **SetupAPI + Battery IOCTL via crate `windows`**: `SetupDiGetClassDevsW(GUID_DEVCLASS_BATTERY)` → `CreateFileW` → `DeviceIoControl(IOCTL_BATTERY_QUERY_TAG)` → `DeviceIoControl(IOCTL_BATTERY_QUERY_INFORMATION)` (`BatteryInformation` memberi `DesignedCapacity`, `FullChargedCapacity`, `CycleCount`; `BatteryDeviceName` memberi ID baterai). Nol file XML sementara, nol subprocess. |
| 4 | `Core/SystemTweaks.cs:100` | `sc.exe config "<svc>" start= disabled\|auto` | Saat user apply tweaks / restore defaults | **A. Ganti Native** | **Win32 Service Control Manager via crate `windows`** (`Win32::System::Services`): `OpenSCManagerW` → `OpenServiceW` → `ChangeServiceConfigW(..., SERVICE_DISABLED / SERVICE_AUTO_START, ...)` + `ControlService(SERVICE_CONTROL_STOP)` / `StartServiceW`. |
| 5 | `Core/SystemTweaks.cs:160, 188, 195` | `schtasks.exe /Query`, `/Create /SC ONLOGON /RL HIGHEST /F`, `/Delete /F` | **Startup UI thread** (`MainWindow.cs:1941`) + setiap toggle Auto-Start | **A. Ganti Native** | **Windows Task Scheduler 2.0 COM API via crate `windows`** (`Win32::System::TaskScheduler`): `CoCreateInstance(CLSID_TaskScheduler)` → `ITaskService::Connect` → `GetFolder("\\")` → `GetTask` / `RegisterTaskDefinition` (`TASK_RUNLEVEL_HIGHEST`, `TASK_TRIGGER_LOGON`) / `DeleteTask`. Nol spawn `schtasks.exe`. |
| 6 | `Core/SystemTweaks.cs:34, 137` | `netsh.exe int tcp set global autotuninglevel=normal` | Saat apply Network TCP tweak | **A. Ganti Native** | **WMI/CIM COM API (`root\StandardCimv2` → `MSFT_NetTCPSetting`) via crate `windows`** (`IWbemServices::ExecQuery` + `PutInstance` pada properti `AutoTuningLevelLocal = 4` untuk `normal`, dan backup nilai awal sebelumnya untuk restore). Tidak ada Win32 C-export publik selain WMI CIM ini. |
| 7 | `Core/ThrottleStopHelper.cs:223-233` | `ThrottleStop.exe` (kill & restart) | Opsional saat user Intel menerapkan PL1/PL2 atau kalibrasi | **B. Pertahankan (Opsional External App)** | **Wajib tetap eksternal**: kontrol MSR `0x610` & MMIO PL1/PL2 di Intel memerlukan driver kernel Ring-0 (`ThrottleStop.sys`/`WinRing0`). ATunnerCode berkomitmen **tanpa driver Ring-0 internal** demi keamanan, SmartScreen, dan kepatuhan anti-cheat. |
| 8 | `Core/ThrottleStopHelper.cs:118`, `UI/MainWindow.cs:872` | `Process.Start(url)` (buka browser) | Aksi eksplisit user (Download ThrottleStop / GitHub Releases) | **B. Pertahankan (OS Shell Open)** | Bukan background CLI; gunakan `ShellExecuteW` / crate `open` dengan allowlist skema `https://` & domain resmi saja. |

> **Catatan Bonus Optimasi IPC Non-CLI (WMI & PerfCounter di `CpuMonitor.cs`)**:
> - `CpuMonitor.cs:203` (WMI `BatteryStatus` tiap 2 detik) → **ganti ke `DeviceIoControl(IOCTL_BATTERY_QUERY_STATUS)`** (mengembalikan `Rate` dalam mW + state `BATTERY_DISCHARGING`/`BATTERY_CHARGING` secara native tanpa membangunkan `WmiPrvSE.exe`!).
> - `CpuMonitor.cs:133` (`PerformanceCounter`) → **ganti ke Win32 PDH API** (`PdhOpenQueryW` + `PdhAddEnglishCounterW("\\Processor Information(_Total)\\% Processor Performance")` + `PdhCollectQueryData` via `windows::Win32::System::Performance`).
> - `CpuMonitor.cs:157, 178` (`MSAcpi_ThermalZoneTemperature`) & `HardwareHealthEngine.cs:210` (`MSFT_StorageReliabilityCounter`) → tetap via COM WMI (`wmi` crate atau `windows` `IWbemServices`), tetapi **gunakan 1 koneksi persisten** pada dedicated background thread dan naikkan interval thermal poll menjadi adaptif (2–3s saat jendela aktif, pause/10s saat minimized ke tray kecuali sedang kalibrasi/stress monitoring).

**Ringkasan Dampak Windows**: **100% perintah background CLI (`powercfg`, `sc`, `schtasks`, `netsh`) dapat dieliminasi total** menjadi panggilan native Rust/Win32/COM. Satu-satunya proses eksternal yang tersisa hanyalah `ThrottleStop.exe` (opsional, atas izin user Intel).

---

### 2.2 Audit Ringkas macOS (`ATunnerCode-macOS/`) — Jika Migrasi Mencakup Cross-Platform

| Lokasi (`ATunnerCode-macOS/Sources/...`) | Subprocess Saat Ini | Klasifikasi | Pengganti Native / Alasan |
|---|---|---|---|
| `Core/PowerTuner.swift:673-674` | `/usr/bin/caffeinate` | **A. Ganti Native** | IOKit `IOPMAssertionCreateWithName(kIOPMAssertionTypePreventUserIdleSystemSleep)` — nol child process. |
| `Core/HardwareHealthEngine.swift:67` | `/usr/sbin/system_profiler SPPowerDataType` | **A. Ganti Native** | IOKit `AppleSmartBattery` (sudah dibaca di `PowerWattMonitor.swift:805`) menyediakan `CycleCount`, `MaxCapacity`, `DesignCapacity`, `PermanentFailureStatus`. |
| `Core/HardwareProfiler.swift:41` | `/usr/sbin/system_profiler SPDisplaysDataType` | **A. Ganti Native** | Metal `MTLCopyAllDevices()` (`MTLDevice.name`) / IOKit `IOPCIDevice`. |
| `Core/NotificationHelper.swift:18` | `/usr/bin/osascript display notification` | **A. Ganti Native** | `UNUserNotificationCenter` (UserNotifications framework sudah di-link di `Package.swift:25`). |
| `Core/CpuMonitor.swift:208` | `/usr/bin/pmset -g batt` (fallback) | **A. Ganti Native** | `IOPSCopyPowerSourcesInfo` sudah jadi jalur primer; fallback `pmset` hampir tak pernah dibutuhkan. |
| `Core/PowerTuner.swift:17, 180, 428, 438` | `/usr/bin/pmset` (`-g cap/custom`, `-c`, `-b`) | **B. Pertahankan CLI (Write)** | Read sebagian bisa lewat `IOPMCopyPMSetting` / `sysctl`, tetapi write Low Power Mode/PowerNap membutuhkan root privilege (`pmset` atau privileged helper `SMAppService`). |
| `Core/MemoryEngine.swift:91` | `/usr/sbin/purge` (via `osascript`) | **B. Pertahankan CLI** | Tidak ada public non-root syscall macOS untuk flush buffer cache kernel. |
| `Core/PowerWattMonitor.swift:183, 777, 908` | `/usr/bin/powermetrics` (via elevated FIFO wrapper) | **B. Pertahankan CLI** | Membaca CPU Package Power pada Intel/Apple Silicon membutuhkan privilege root (`powermetrics` atau private `IOReport` SPI). Pola hardened FIFO + PID/lstart verification di `PowerWattMonitor.swift` sudah sangat solid dan layak dipertahankan jika macOS ikut dimigrasi. |

---

### 2.3 Standar Eksekusi Bersih untuk External Binary / CLI yang Dipertahankan
Untuk `ThrottleStop.exe` (dan fallback CLI apa pun jika diperlukan):
1. **Tanpa Console Flash**: Set flag `creation_flags(CREATE_NO_WINDOW)` (`0x08000000`) via `std::os::windows::process::CommandExt`.
2. **Anti-Shell Injection & Anti-PATH Hijacking**: Selalu pakai `Command::new(abs_path).args([...])` (tidak pernah `cmd /C` atau string concatenation). Untuk system binary fallback, resolve eksplisit dari `GetSystemDirectoryW`.
3. **Anti-Deadlock Pipe**: Drain `stdout` dan `stderr` secara konkuren (async `tokio::process` atau 2 reader thread terpisah) dengan batas ukuran buffer (mis. 512 KB).
4. **Timeout, Cancellation & Ownership**: Terapkan hard timeout + `CancellationToken`; di Windows ikat proses helper ke Win32 **Job Object** (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) agar tidak ada orphan process saat aplikasi crash.
5. **Graceful Restart `ThrottleStop.exe`**: Kirim `WM_CLOSE` ke top-level window milik PID ThrottleStop + tunggu 1,5 detik sebelum fallback `TerminateProcess`; validasi file berada di path yang diizinkan user.

---

## 3. Evaluasi & Rekomendasi Stack Rust Desktop

### 3.1 Matriks Perbandingan Framework Desktop Rust

Konteks krusial ATunnerCode: **Utilitas RAM & Hardware Optimizer** (*"Ringan • Transparan • Tanpa Bloatware"*), berjalan lama di **System Tray**, membutuhkan **UAC Administrator** di Windows, memiliki **grafik 2D real-time (oscilloscope)**, **Spotlight Tour Overlay**, **custom Toast notification**, dan berlisensi **MIT** (`LICENSE`).

| Kriteria | **Iced (0.13 / 0.14)** | **Tauri v2** | **egui / eframe** | **Slint** | **Native Win32 (`windows-rs`)** |
|---|---|---|---|---|---|
| **Paradigma & Renderer** | Elm retained-mode, `wgpu` + `tiny-skia` CPU fallback | WebView2 (Edge) / WKWebView (HTML/CSS/TS) | Immediate-mode, `wgpu`/OpenGL | Declarative `.slint` DSL, Skia/FemtoVG/Software | Imperative Win32 / Direct2D |
| **RAM Idle (Jendela Terbuka)** | **~20–35 MB** | ~60–150+ MB (5–7 proses `msedgewebview2.exe`) | ~20–40 MB | **~15–30 MB** | **~5–15 MB** |
| **RAM di System Tray (Hidden)** | **~6–12 MB** (`iced::daemon` tutup window) | ~15–25 MB (jika webview dihancurkan; cold-start saat buka lagi) | ~8–15 MB | ~8–15 MB | **~4–8 MB** |
| **Ukuran Binary Release (x64)** | ~8–14 MB (single `.exe`, nol runtime eksternal) | ~10–18 MB (+ dependensi WebView2 runtime) | ~5–10 MB (single `.exe`) | ~4–9 MB (single `.exe`) | ~2–4 MB (single `.exe`) |
| **Kompatibilitas Lisensi MIT** | **MIT (100% kompatibel)** | **MIT / Apache-2.0 (100%)** | **MIT / Apache-2.0 (100%)** | **GPLv3 / Royalty-Free dgn atribusi** (kurang ideal untuk distribusi MIT murni) | **MIT / Apache-2.0 (100%)** |
| **Kompatibilitas UAC (`requireAdministrator`)** | **Sangat Baik** (pure native, nol isu WebView2) | **Bermasalah**: WebView2 elevated rawan issue `UserDataFolder`, sandbox & risiko keamanan menjalankan browser engine sebagai Admin | **Sangat Baik** | **Sangat Baik** | **Sangat Baik** |
| **Kualitas UI Modern & Custom Canvas** | **Tinggi**: layout fleksibel, dark theme rapi, `Canvas` vector untuk oscilloscope & tour overlay | **Tertinggi**: CSS/SVG/Tailwind/Charting paling cepat dibangun | **Sedang**: cepat untuk dev-tools (`egui_plot`), lebih sulit dipoles sehalus Clean Slate UI | **Tinggi**: deklaratif, ringan, animasi halus | **Rendah (biaya tinggi)**: boilerplate ribuan baris untuk modern dark UI & custom controls |
| **System Tray & Multi-Window** | **Baik**: `iced::daemon` native multi-window + crate `tray-icon` + `muda` | **Built-in First-Class** (tray, menu, notif, updater) | **Baik**: via `tray-icon` + viewport multi-window | **Cukup–Baik**: via `tray-icon` + event loop hook | Manual `Shell_NotifyIconW` & `CreateWindowExW` |
| **Cross-Platform (Win + macOS)** | Ya (Windows, macOS, Linux) | Ya (Windows, macOS, Linux) | Ya (Windows, macOS, Linux) | Ya (Windows, macOS, Linux) | **Tidak** (Windows-only) |
| **Maintainability & Ecosystem** | Tinggi (aktif dipakai System76 COSMIC; catatan: minor API churn antar 0.13→0.14) | Tinggi (tapi dual-language Rust + TS/JS + Node toolchain) | Tinggi (100% Rust, stabil) | Sedang–Tinggi (bahasa DSL `.slint` tambahan) | Rendah (terlalu low-level) |

### 3.2 Rekomendasi Utama

#### 1) Fondasi Arsitektur (Wajib, Independen dari UI): Cargo Workspace Modular
```text
atunner-rust/
├── crates/
│   ├── atunner-core/        # Domain models, adaptive TDP/EPP, health scoring, screen-time, Gemini client, safety guardrails (100% unit-testable)
│   ├── atunner-sys-win/     # Native Win32/NT/COM/IOCTL/PDH/DPAPI/SCM/TaskScheduler/PowerProf backend (nol background CLI)
│   ├── atunner-sys-macos/   # (Opsional jika cross-platform) Native IOKit/Mach/sysctl/UNUserNotificationCenter backend
│   ├── atunner-cli/         # Mode --self-test & --clean (dengan AttachConsole fix)
│   └── atunner-app/         # Desktop GUI + System Tray + Toast
```

#### 2) Rekomendasi UI Stack Utama: **Iced (`0.13` / `0.14` `iced::daemon`) + `tray-icon` + `muda`**
**Alasan berbasis bukti repo ATunnerCode:**
1. **Selaras dengan DNA "RAM Cleaner Ringan Tanpa Bloatware" (`README.md:9`)**: Menjalankan WebView2 (60–150+ MB RAM, 5–7 proses `msedgewebview2.exe`) untuk aplikasi pembersih RAM sangat kontradiktif bagi pengguna laptop RAM 8–16 GB (seperti target ThinkPad T480s). Dengan `iced::daemon`, saat minimized ke tray jendela dapat ditutup/disembunyikan dengan footprint ~6–12 MB RAM saja.
2. **Bebas Masalah UAC + WebView2**: `ATunnerCode/app.manifest` membutuhkan `requireAdministrator` untuk `NtSetSystemInformation` & `powrprof`/`SCM`. Pure Rust UI (Iced) berjalan bersih tanpa perlu merender engine browser Chromium sebagai Administrator.
3. **100% MIT License & Single Static Binary**: Tidak ada konflik lisensi seperti Slint (GPLv3/Royalty-Free) dan tidak butuh Node.js/npm build pipeline seperti Tauri.
4. **Dukungan Penuh Fitur Visual ATunnerCode**:
   - **CPU/Thermal 2D Oscilloscope** → widget `iced::widget::Canvas` (hardware-accelerated `wgpu`, dengan `tiny-skia` software fallback untuk iGPU lama).
   - **Spotlight Tour Guide 5-Langkah** → custom overlay layer di atas root container.
   - **Preset Editor** → in-app modal dialog (lebih bersih daripada window Win32 terpisah).
   - **Fullscreen-Aware Toast** → `iced::daemon` secondary borderless window ATAU native Windows Toast (`winrt-toast-reborn`) + audio `rodio` (memutar embedded `notify.mp3` dari `include_bytes!()` tanpa ekstrak file ke `%TEMP%`!).
   - **Clean Slate Modern Theme** → `iced::Theme::custom` memetakan langsung palet hex `ModernTheme.cs:11-26` (`#11151C`, `#151B24`, `#19202B`, `#3B82F6`, `#F43F5E`, `#10B981`, `#F59E0B`).

#### Alternatif #2 (Hanya Jika Prioritas Utama Adalah Kecepatan UI Web): **Tauri v2 (dengan Privilege Separation)**
Jika user lebih mengutamakan estetika HTML/CSS/Tailwind yang sangat cepat diiterasi, Tauri v2 hanya direkomendasikan **apabila** dipasangkan dengan pemisahan hak akses (**non-elevated Tauri UI** ↔ **elevated Rust Windows Service/helper** via Named Pipe dengan ACL ketat), bukan menjalankan WebView2 sebagai Administrator.

---

## 4. Peta Penyempurnaan Kematangan & Risiko Migrasi

### 4.1 Peningkatan Kematangan Versi Rust (Parity+)

| Area | Kondisi Sekarang (C# WPF) | Target Matang (Rust) |
|---|---|---|
| **Error Handling & Observability** | Banyak `catch {}` kosong (`AppSettings.cs:123`, `PowerTuner.cs:370`, `CpuMonitor.cs:61`); log hanya di TextBox UI (hilang saat tutup). | `thiserror` typed errors di `atunner-core`, zero silent swallow; `tracing` + `tracing-appender` daily rotating log di `%LOCALAPPDATA%\ATunnerCode\logs` + live ring-buffer ke UI Log Drawer. |
| **Config & State Persistence** | Menulis ke `BaseDirectory` secara non-atomic (`File.WriteAllText`). Gagal di `Program Files`. | Simpan di `%APPDATA%\ATunnerCode\` (`directories` crate); tulis atomik (`write .tmp` → `fsync` → `rename`); **auto-migrate** config lama dari `ATunnerCode.settings.json` & `T480sTuner.settings.json` jika ada; schema versioning (`version: 2`). |
| **System Snapshot & Rollback** | `SystemTweaks.RestoreDefaults()` tidak memulihkan semua perubahan; tidak ada snapshot kondisi awal Windows sebelum tweak. | Adopsi & perluas pola `PowerSettingsSnapshot` dari `ATunnerCode-macOS`: sebelum mutasi pertama, simpan snapshot JSON nilai asli (Power Plan GUID & AC/DC indices, `DiagTrack`/`SysMain` start type, `AllowTelemetry`, `PowerThrottlingOff`, `GameBar`, `TcpAckFrequency`/`TCPNoDelay`, `AutoTuningLevelLocal`, `FeatureTestControl` DPST) sehingga *"Kembalikan ke Default Windows"* benar-benar 100% reversibel. |
| **Security & Secret Storage** | DPAPI tanpa entropy disimpan di file settings umum; `HttpClient` baru per request; URL launch tanpa validasi. | DPAPI `CryptProtectData` dengan entropy spesifik aplikasi (atau Windows Credential Manager via `keyring` crate); single shared `reqwest::Client` (TLS 1.2+, rustls, timeout eksplisit); strict `https://` domain allowlist untuk link eksternal; validasi & clamping terpusat (termasuk perbaikan tombol **Apply AI Recommendation** agar benar-benar menerapkan `PL1/PL2/EPP` dalam batas aman). |
| **Telemetry & Background Efficiency** | WMI 2s + `powercfg` 4.5s + `PerformanceCounter`; UI polling tetap jalan penuh saat di tray. | 100% native Win32/IOCTL/PDH; pisahkan `TelemetryEngine` di background thread (`crossbeam`/`tokio::sync::watch`) dengan **adaptive cadence** (1.5s saat jendela terlihat, hemat daya saat minimized ke tray); hapus `Thread.Sleep` artifisial. |
| **Single Instance & CLI UX** | Mutex hanya munculkan `MessageBox`; CLI `--self-test` bisu di terminal karena `/target:winexe`. | Named Pipe / Win32 Event untuk memunculkan & memfokuskan jendela existing dari tray; panggil `AttachConsole(ATTACH_PARENT_PROCESS)` saat ada argumen CLI (`--self-test`, `--clean`) sehingga stdout tampil bersih di terminal. |
| **Hardware Accuracy** | DPST hardcode `\0000`; AC throttle hardcode `< 1.85 GHz`; ThrottleStop auto-download pasti gagal. | Enumerasi dinamis display class key dengan `ProviderName` mengandung `"Intel"` untuk DPST; threshold AC clock-drop proporsional terhadap base clock CPU terdeteksi (mis. `0.85 × BaseMhz`); ubah tombol download ThrottleStop jadi *"Buka Halaman Resmi + Panduan Ekstrak"* yang jujur & jelas (tanpa false auto-download). |
| **Packaging, CI & Testing** | Tidak ada test Windows; build manual `csc.exe`. | Cargo workspace unit tests (mock trait OS untuk semua engine: Adaptive TDP, Health Score, Screen Time, Gemini Clamp, Snapshot/Restore), `cargo clippy -- -D warnings`, CI GitHub Actions menghasilkan portable `ATunnerCode.exe` (dengan `winresource` icon + UAC manifest) + `SHA256SUMS.txt` (+ opsional WiX MSI). |

### 4.2 Register Risiko Migrasi

| Risiko | Dampak | Mitigasi |
|---|---|---|
| **1. `NtSetSystemInformation` (undocumented NT struct alignment di x64)** | NTSTATUS error atau crash saat Memory Clean (`SYSTEM_FILECACHE_INFORMATION`, `MEMORY_COMBINE_INFORMATION_EX`). | Verifikasi `#[repr(C)]` layout + ukuran byte persis terhadap WinSDK/Windows 10–11 x64; uji `--clean` & unit test struct size (`std::mem::size_of`) di CI Windows runner. |
| **2. COM Threading (`COINIT_MULTITHREADED` vs STA UI Thread)** | Task Scheduler COM & WMI COM gagal jika dipanggil langsung dari GUI STA thread. | Jalankan semua panggilan COM (`ITaskService`, `IWbemServices`) di dedicated MTA worker thread (`CoInitializeEx(COINIT_MULTITHREADED)`) yang berkomunikasi via channel ke UI. |
| **3. WMI `MSFT_NetTCPSetting` tidak tersedia di Windows minimal/debloated** | Pengaturan TCP auto-tuning gagal via WMI. | Tangani error dengan rapi, log peringatan non-fatal, dan jangan blokir tweak lain; pertimbangkan fallback `netsh.exe` *hanya* jika WMI mengembalikan `WBEM_E_INVALID_CLASS` (atau jadikan opsional). |
| **4. Iced minor-version API churn (`0.13` → `0.14`) & custom widget effort** | Waktu implementasi widget kompleks (Oscilloscope, Spotlight Tour) sedikit lebih tinggi dibanding CSS. | Pin versi Iced stabil terbaru di `Cargo.toml`, isolasi seluruh komponen custom ke crate/modul `ui::widgets`, dan uji layout di DPI 100%, 125%, 150%. |
| **5. False-Positive Windows Defender / SmartScreen** | Binary Rust baru yang memanggil `NtSetSystemInformation`, `AdjustTokenPrivileges`, dan `requireAdministrator` rentan ditandai heuristik AV. | Build reproducible via GitHub Actions, sertakan `SHA256SUMS.txt`, hindari UPX/packer, gunakan metadata `winresource` lengkap, dan (opsional) pertimbangkan code signing / SignPath untuk open-source. |
| **6. Migrasi Data Pengguna Existing** | Pengguna lama kehilangan custom presets, screen time, atau encrypted Gemini API key. | Implementasikan migrator satu kali di startup yang membaca `ATunnerCode.settings.json` / `T480sTuner.settings.json` & `ATunnerCode.screentime.json` (DPAPI key tetap bisa didekripsi selama di user Windows yang sama karena `CryptUnprotectData` kompatibel penuh dengan .NET `ProtectedData`). |

---

## 5. Daftar Pertanyaan Klarifikasi Sebelum Stage 2 (Arsitektur)

Mohon konfirmasi 5 keputusan berikut sebelum Celoz menyusun `docs/02-architecture.md`:

1. **Cakupan Platform**: Apakah migrasi Rust ini difokuskan **Windows-first** (menggantikan `ATunnerCode/` C# sementara `ATunnerCode-macOS/` SwiftUI tetap dipertahankan), atau **Unified Cross-Platform Rust** (menggantikan Windows C# & macOS SwiftUI dalam satu Cargo workspace)?
2. **Pilihan Stack UI**: Apakah setuju dengan rekomendasi utama **Iced (`iced::daemon` + `tray-icon`, pure Rust, MIT, nol WebView2)**, atau lebih memilih **Tauri v2** (UI web/Tailwind lebih cepat, dengan trade-off RAM WebView2 & kebutuhan privilege separation)?
3. **Model Hak Akses (UAC)**: Tetap **single portable elevated `.exe` (`requireAdministrator`)** seperti versi C# saat ini, atau beralih ke **non-elevated UI + elevated Windows Service** (lebih aman & tanpa prompt UAC berulang, tapi memerlukan installer)?
4. **Cakupan Hardware Adapter (Fase Awal Migrasi)**: Apakah versi Rust v1 ditargetkan **100% paritas fitur saat ini** dulu (Windows Tier-1 + opsional `ThrottleStop.exe` Intel + ThinkPad `PWRMGRV`/WMI), atau sekaligus menambahkan dukungan baru dari `ROADMAP.md` (mis. `RyzenAdj` untuk AMD / ThinkPad BIOS WMI Fn-Ctrl Swap)?
5. **Format Distribusi**: Cukup **single portable `ATunnerCode.exe` + `SHA256SUMS.txt`** di GitHub Releases, atau perlu juga **installer MSI/NSIS**?

