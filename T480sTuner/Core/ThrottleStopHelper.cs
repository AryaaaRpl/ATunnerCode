using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Net;
using System.Text;

namespace T480sTuner.Core
{
    public class ThrottleStopHelper
    {
        public const string OfficialDownloadPage = "https://www.techpowerup.com/download/techpowerup-throttlestop/";

        public string ExecutablePath { get; set; }

        public ThrottleStopHelper()
        {
            ExecutablePath = FindThrottleStop();
        }

        public static string FindThrottleStop()
        {
            string baseDir = AppDomain.CurrentDomain.BaseDirectory;
            string downloads = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads");

            var candidates = new List<string>
            {
                Path.Combine(baseDir, "ThrottleStop.exe"),
                Path.Combine(baseDir, "ThrottleStop", "ThrottleStop.exe"),
                @"C:\ThrottleStop\ThrottleStop.exe",
                @"C:\Program Files\ThrottleStop\ThrottleStop.exe",
                @"C:\Program Files (x86)\ThrottleStop\ThrottleStop.exe",
                Path.Combine(downloads, @"ThrottleStop_9.6\ThrottleStop.exe"),
                Path.Combine(downloads, @"ThrottleStop\ThrottleStop.exe")
            };

            try
            {
                if (Directory.Exists(downloads))
                {
                    foreach (string dir in Directory.GetDirectories(downloads, "ThrottleStop*"))
                        candidates.Add(Path.Combine(dir, "ThrottleStop.exe"));
                }
            }
            catch { }

            foreach (string path in candidates)
            {
                if (File.Exists(path))
                    return path;
            }
            return string.Empty;
        }

        public bool IsAvailable
        {
            get { return !string.IsNullOrEmpty(ExecutablePath) && File.Exists(ExecutablePath); }
        }

        public bool TryDownloadAndExtract(Action<int, string> onProgress, out string message)
        {
            string targetDir = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "ThrottleStop");
            string zipPath = Path.Combine(Path.GetTempPath(), "ATunnerCode_ThrottleStop.zip");

            try
            {
                ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12 | SecurityProtocolType.Tls11 | SecurityProtocolType.Tls;
                if (onProgress != null) onProgress(20, "Menghubungi server resmi ThrottleStop...");

                // Attempt direct download from official TechPowerUp download endpoint; verify ZIP magic bytes
                using (var wc = new WebClient())
                {
                    wc.Headers.Add("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) ATunnerCode/2.1");
                    byte[] data = wc.DownloadData(OfficialDownloadPage);

                    if (data == null || data.Length < 100000 || data[0] != 0x50 || data[1] != 0x4B)
                    {
                        message = "TechPowerUp memerlukan pilihan mirror di browser. Halaman download resmi dibuka di browser—ekstrak ke folder ThrottleStop lalu klik 'Cari File...'.";
                        return false;
                    }

                    if (onProgress != null) onProgress(65, "Mengekstrak arsip ThrottleStop...");
                    File.WriteAllBytes(zipPath, data);
                }

                if (Directory.Exists(targetDir))
                    Directory.Delete(targetDir, true);
                Directory.CreateDirectory(targetDir);
                ZipFile.ExtractToDirectory(zipPath, targetDir);

                string exe = FindThrottleStop();
                if (!string.IsNullOrEmpty(exe))
                {
                    ExecutablePath = exe;
                    message = "ThrottleStop berhasil diunduh & diekstrak ke: " + exe;
                    return true;
                }

                message = "Arsip diekstrak tetapi ThrottleStop.exe tidak ditemukan.";
                return false;
            }
            catch (Exception ex)
            {
                message = "Download otomatis terhalang (" + ex.Message + "). Silakan unduh manual dari halaman resmi TechPowerUp.";
                return false;
            }
            finally
            {
                try { if (File.Exists(zipPath)) File.Delete(zipPath); } catch { }
            }
        }

        public static void OpenOfficialDownloadPage()
        {
            try
            {
                Process.Start(new ProcessStartInfo(OfficialDownloadPage) { UseShellExecute = true });
            }
            catch { }
        }

        public string WriteT480sConfig(int pl1Watts, int pl2Watts, int sstMin, int sstMax, int eppValue, bool syncMmio, bool clampPl)
        {
            if (!IsAvailable)
                return "ThrottleStop.exe tidak ditemukan. Pilih lokasi ThrottleStop.exe terlebih dahulu.";

            string dir = Path.GetDirectoryName(ExecutablePath);
            string iniPath = Path.Combine(dir, "ThrottleStop.ini");
            string backupPath = Path.Combine(dir, "ThrottleStop.ini.bak");

            if (File.Exists(iniPath) && !File.Exists(backupPath))
                File.Copy(iniPath, backupPath, false);

            pl1Watts = Math.Max(10, Math.Min(120, pl1Watts));
            pl2Watts = Math.Max(15, Math.Min(160, pl2Watts));
            sstMin = Math.Max(1, Math.Min(60, sstMin));
            sstMax = Math.Max(sstMin, Math.Min(60, sstMax));
            eppValue = Math.Max(0, Math.Min(255, eppValue));

            uint clampBit = clampPl ? 0x00010000u : 0x00000000u;
            uint pl1Raw = 0x00DD8000u | clampBit | ((uint)(pl1Watts * 8) & 0x7FFFu);
            uint pl2Raw = 0x00428000u | clampBit | ((uint)(pl2Watts * 8) & 0x7FFFu);
            uint payload = ((uint)sstMax & 0xFFu) << 8;

            var updates = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase)
            {
                { "Profile", "0" },
                { "NoSetPL", "0" },
                { "SyncMMIO", syncMmio ? "1" : "0" },
                { "LockPowerLimits", "0" },
                { "POWERLIMITEAX", string.Format("0x{0:X8}", pl1Raw) },
                { "POWERLIMITEDX", string.Format("0x{0:X8}", pl2Raw) },
                { "SpeedShift", "1" },
                { "SSTMin", sstMin.ToString() },
                { "SSTMax", sstMax.ToString() },
                { "SSTEPP", "1" },
                { "EnPerfPref0", eppValue.ToString() },
                { "EnPerfPref1", eppValue.ToString() },
                { "EnPerfPref2", eppValue.ToString() },
                { "EnPerfPref3", eppValue.ToString() },
                { "Payload1", string.Format("0x{0:X4}", payload) },
                { "Payload2", string.Format("0x{0:X4}", payload) },
                { "Payload3", string.Format("0x{0:X4}", payload) },
                { "Payload4", string.Format("0x{0:X4}", payload) },
                { "StopMonitoring", "0" }
            };

            var removeKeys = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
            {
                "PL1", "PL2", "EPP", "BDPROCHOT", "C1E", "DisableTurbo", "TPL_Enable",
                "TurboTimeLimit", "FIVR_CoreOffsetMv", "FIVR_CacheOffsetMv", "FIVR_IGpuOffsetMv"
            };

            var lines = new List<string>();
            if (File.Exists(iniPath))
                lines.AddRange(File.ReadAllLines(iniPath, Encoding.Default));
            else if (File.Exists(backupPath))
                lines.AddRange(File.ReadAllLines(backupPath, Encoding.Default));
            else
                lines.Add("[ThrottleStop]");

            var resultLines = new List<string>();
            var applied = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

            foreach (string line in lines)
            {
                int eq = line.IndexOf('=');
                if (eq > 0)
                {
                    string key = line.Substring(0, eq).Trim();
                    if (removeKeys.Contains(key))
                        continue;

                    string newVal;
                    if (updates.TryGetValue(key, out newVal))
                    {
                        resultLines.Add(key + "=" + newVal);
                        applied.Add(key);
                        continue;
                    }
                }
                resultLines.Add(line);
            }

            foreach (var kv in updates)
            {
                if (!applied.Contains(kv.Key))
                    resultLines.Add(kv.Key + "=" + kv.Value);
            }

            File.WriteAllLines(iniPath, resultLines.ToArray(), Encoding.Default);
            return string.Format(
                "ThrottleStop.ini diperbarui: PL1={0}W (0x{1:X8}), PL2={2}W (0x{3:X8}), SyncMMIO={4}, Multiplier={5}-{6}x, EPP={7}.",
                pl1Watts, pl1Raw, pl2Watts, pl2Raw, syncMmio ? "On" : "Off", sstMin, sstMax, eppValue);
        }

        public string LaunchOrRestart()
        {
            if (!IsAvailable)
                return "ThrottleStop.exe tidak ditemukan.";

            foreach (var proc in Process.GetProcessesByName("ThrottleStop"))
            {
                try { proc.Kill(); proc.WaitForExit(2500); } catch { }
            }

            Process.Start(new ProcessStartInfo(ExecutablePath)
            {
                WorkingDirectory = Path.GetDirectoryName(ExecutablePath),
                UseShellExecute = true
            });
            return "ThrottleStop dijalankan ulang agar konfigurasi PL1/PL2 & SpeedShift aktif: " + ExecutablePath;
        }
    }
}
