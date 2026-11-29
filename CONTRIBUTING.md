# Berkontribusi ke ATunnerCode

Terima kasih sudah tertarik berkontribusi ke **ATunnerCode**!

## 1. Persyaratan Build
- Windows 10 / 11 (x64) dengan **.NET Framework 4.0+** (`C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe`).
- Tidak memerlukan Visual Studio atau .NET SDK tambahan.

```bat
cd ATunnerCode
build.bat
```

## 2. Aturan Kode Penting
- **Kompatibilitas C# 5.0:** Karena dikompilasi dengan `csc.exe` bawaan .NET Framework 4.x, **jangan gunakan** fitur C# 6+ seperti `$""` (*string interpolation*), `?.` (*null-conditional*), `nameof()`, atau *expression-bodied members* (`=>` pada method/property). Gunakan `string.Format(...)`, pengecekan `!= null` eksplisit, dan `delegate { ... }`.
- **Privacy & Safety Guardrails:**
  - Jangan menambahkan driver kernel Ring-0 tersembunyi, keylogger, atau pengambilan layar.
  - Semua rekomendasi tuning atau adapter hardware baru wajib melalui batas aman di `HardwareProfiler` / `PowerTuner` / `GeminiAdvisor.ClampToSafeBounds`.

## 3. Cara Menambah Dukungan Laptop / Vendor Baru
1. Tambahkan deteksi profil prosesor atau OEM di `ATunnerCode/Core/HardwareProfiler.cs`.
2. Untuk kontrol Charge Threshold OEM baru (mis. ASUS/Dell/HP), tambahkan provider di `ATunnerCode/Core/BatteryChargeThreshold.cs`.
3. Uji hasil kompilasi menggunakan `build.bat` dan verifikasi dengan `ATunnerCode.exe --self-test` sebelum membuat Pull Request.
