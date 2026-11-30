using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Diagnostics.Eventing.Reader;
using System.IO;
using System.Management;
using System.ServiceProcess;
using System.Xml;
using Microsoft.Win32;

namespace T480sTuner.Core
{
    public class HealthReport
    {
        public int Score { get; set; }

        // Battery
        public string BatteryId { get; set; }
        public int DesignCapacityMwh { get; set; }
        public int FullChargeCapacityMwh { get; set; }
        public int CycleCount { get; set; }
        public double BatteryWearPct { get; set; }

        // SSD
        public bool SsdSmartSupported { get; set; }
        public int SsdTempC { get; set; }
        public int SsdWearPct { get; set; }
        public int SsdPowerOnHours { get; set; }
        public double SystemDriveFreeGb { get; set; }
        public double SystemDriveTotalGb { get; set; }
        public double SystemDriveFreePct { get; set; }

        // Thermal & Throttling
        public int ThrottleEvents7Days { get; set; }
        public double? AcpiTempC { get; set; }
        public double? IdleAvgTempC { get; set; }
        public double? PeakTempC { get; set; }
        public int ContextThrottleCount { get; set; }
        public int HighTempStressCount { get; set; }
        public string ThermalStatusLevel { get; set; }
        public string ThermalStatusLabel { get; set; }
        public string RepasteChecklist { get; set; }

        // OS Hygiene
        public double UptimeDays { get; set; }
        public double TempJunkMb { get; set; }
        public bool RebootRequired { get; set; }

        // Transparency & Recommendations
        public List<string> Recommendations { get; set; }
        public List<KeyValuePair<string, string>> ServiceAudit { get; set; }

        public HealthReport()
        {
            Recommendations = new List<string>();
            ServiceAudit = new List<KeyValuePair<string, string>>();
        }
    }

    public class HardwareHealthEngine
    {
        private int _consecutiveThrottleSamples = 0;
        private int _consecutiveHotSamples = 0;
        private double _idleTempSum = 0;
        private int _idleTempCount = 0;
        private double? _peakTempC = null;
        public int ContextThrottleCount { get; private set; }
        public int HighTempStressCount { get; private set; }

        public void RecordCpuSample(bool isOnAc, T480sProfile? activeMode, double cpuLoadPct, double currentGhz)
        {
            RecordCpuSample(isOnAc, activeMode, cpuLoadPct, currentGhz, null);
        }

        public void RecordCpuSample(bool isOnAc, T480sProfile? activeMode, double cpuLoadPct, double currentGhz, double? tempC)
        {
            if (tempC.HasValue && tempC.Value > 15.0 && tempC.Value < 115.0)
            {
                if (!_peakTempC.HasValue || tempC.Value > _peakTempC.Value)
                    _peakTempC = tempC.Value;

                if (cpuLoadPct < 18.0)
                {
                    _idleTempSum += tempC.Value;
                    _idleTempCount++;
                }

                if (isOnAc && activeMode != T480sProfile.BatteryEco && tempC.Value >= 88.0)
                {
                    _consecutiveHotSamples++;
                    if (_consecutiveHotSamples == 5)
                    {
                        HighTempStressCount++;
                        _consecutiveHotSamples = 0;
                    }
                }
                else
                {
                    _consecutiveHotSamples = 0;
                }
            }

            // Context-aware guard: never false-alarm on Battery Eco or DC battery
            if (!isOnAc || activeMode == T480sProfile.BatteryEco)
            {
                _consecutiveThrottleSamples = 0;
                return;
            }

            if (cpuLoadPct >= 55.0 && currentGhz > 0.2 && currentGhz < 1.85)
            {
                _consecutiveThrottleSamples++;
                if (_consecutiveThrottleSamples == 6) // ~9s sustained under load below base clock
                {
                    ContextThrottleCount++;
                    _consecutiveThrottleSamples = 0;
                }
            }
            else
            {
                _consecutiveThrottleSamples = 0;
            }
        }

        public HealthReport CollectReport(bool throttleStopAvailable)
        {
            var r = new HealthReport
            {
                Score = 100,
                ContextThrottleCount = ContextThrottleCount,
                HighTempStressCount = HighTempStressCount,
                IdleAvgTempC = _idleTempCount > 0 ? (double?)(_idleTempSum / _idleTempCount) : null,
                PeakTempC = _peakTempC,
                ThermalStatusLevel = "OPTIMAL",
                ThermalStatusLabel = "OPTIMAL — Pendingin Sehat",
                RepasteChecklist = ""
            };

            ReadBatteryReport(r);
            ReadStorageHealth(r);
            ReadThermalAndThrottling(r);
            ReadOsHygiene(r);
            BuildServiceAudit(r, throttleStopAvailable);
            ComputeScoreAndAdvice(r);

            return r;
        }

        private static void ReadBatteryReport(HealthReport r)
        {
            string xmlPath = Path.Combine(Path.GetTempPath(), "atunner_batt_report.xml");
            try
            {
                if (File.Exists(xmlPath)) File.Delete(xmlPath);
                var psi = new ProcessStartInfo("powercfg.exe", string.Format("/batteryreport /xml /output \"{0}\"", xmlPath))
                {
                    UseShellExecute = false,
                    CreateNoWindow = true
                };
                using (var p = Process.Start(psi))
                {
                    p.WaitForExit(4500);
                }

                if (File.Exists(xmlPath))
                {
                    var doc = new XmlDocument();
                    doc.Load(xmlPath);
                    var nsmgr = new XmlNamespaceManager(doc.NameTable);
                    nsmgr.AddNamespace("b", "http://schemas.microsoft.com/battery/2012");
                    XmlNode batt = doc.SelectSingleNode("//b:Batteries/b:Battery", nsmgr)
                                   ?? doc.SelectSingleNode("//*[local-name()='Battery']");
                    if (batt != null)
                    {
                        r.BatteryId = ReadXmlNode(batt, "Id") ?? "Battery";
                        r.DesignCapacityMwh = ParseInt(ReadXmlNode(batt, "DesignCapacity"));
                        r.FullChargeCapacityMwh = ParseInt(ReadXmlNode(batt, "FullChargeCapacity"));
                        r.CycleCount = ParseInt(ReadXmlNode(batt, "CycleCount"));
                        if (r.DesignCapacityMwh > 0 && r.FullChargeCapacityMwh > 0)
                        {
                            double wear = (1.0 - (double)r.FullChargeCapacityMwh / r.DesignCapacityMwh) * 100.0;
                            r.BatteryWearPct = Math.Max(0, Math.Round(wear, 1));
                        }
                    }
                }
            }
            catch { }
            finally
            {
                try { if (File.Exists(xmlPath)) File.Delete(xmlPath); } catch { }
            }
        }

        private static void ReadStorageHealth(HealthReport r)
        {
            try
            {
                var drive = new DriveInfo(Path.GetPathRoot(Environment.SystemDirectory));
                if (drive.IsReady)
                {
                    r.SystemDriveTotalGb = drive.TotalSize / 1073741824.0;
                    r.SystemDriveFreeGb = drive.AvailableFreeSpace / 1073741824.0;
                    r.SystemDriveFreePct = (double)drive.AvailableFreeSpace / drive.TotalSize * 100.0;
                }
            }
            catch { }

            try
            {
                using (var searcher = new ManagementObjectSearcher(
                    @"\\.\root\Microsoft\Windows\Storage",
                    "SELECT Temperature, Wear, PowerOnHours FROM MSFT_StorageReliabilityCounter"))
                {
                    foreach (ManagementObject obj in searcher.Get())
                    {
                        int temp = obj["Temperature"] != null ? Convert.ToInt32(obj["Temperature"]) : 0;
                        int wear = obj["Wear"] != null ? Convert.ToInt32(obj["Wear"]) : -1;
                        int poh = obj["PowerOnHours"] != null ? Convert.ToInt32(obj["PowerOnHours"]) : 0;
                        if (temp > 0 || wear >= 0 || poh > 0)
                        {
                            r.SsdSmartSupported = true;
                            r.SsdTempC = temp;
                            r.SsdWearPct = Math.Max(0, wear);
                            r.SsdPowerOnHours = poh;
                            break;
                        }
                    }
                }
            }
            catch
            {
                r.SsdSmartSupported = false;
            }
        }

        private static void ReadThermalAndThrottling(HealthReport r)
        {
            // 1. Windows Event Log Event ID 37 (Kernel-Processor-Power) over last 7 days
            try
            {
                string query = "*[System[Provider[@Name='Microsoft-Windows-Kernel-Processor-Power'] and (EventID=37) and TimeCreated[timediff(@SystemTime) <= 604800000]]]";
                var elq = new EventLogQuery("System", PathType.LogName, query);
                using (var reader = new EventLogReader(elq))
                {
                    int count = 0;
                    while (reader.ReadEvent() != null && count < 500)
                        count++;
                    r.ThrottleEvents7Days = count;
                }
            }
            catch { }

            // 2. ACPI Thermal Zone (only accept plausible readings)
            try
            {
                using (var searcher = new ManagementObjectSearcher(@"\\.\root\WMI", "SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature"))
                {
                    foreach (ManagementObject obj in searcher.Get())
                    {
                        double raw = Convert.ToDouble(obj["CurrentTemperature"]);
                        double c = (raw / 10.0) - 273.15;
                        if (c > 20.0 && c < 115.0)
                        {
                            r.AcpiTempC = Math.Round(c, 1);
                            break;
                        }
                    }
                }
            }
            catch { }
        }

        private static void ReadOsHygiene(HealthReport r)
        {
            try
            {
                using (var searcher = new ManagementObjectSearcher("SELECT LastBootUpTime FROM Win32_OperatingSystem"))
                {
                    foreach (ManagementObject obj in searcher.Get())
                    {
                        string raw = Convert.ToString(obj["LastBootUpTime"]);
                        DateTime boot = ManagementDateTimeConverter.ToDateTime(raw);
                        r.UptimeDays = Math.Max(0, (DateTime.Now - boot).TotalDays);
                        break;
                    }
                }
            }
            catch
            {
                r.UptimeDays = Environment.TickCount / 86400000.0;
            }

            r.TempJunkMb = (GetDirBytes(Path.GetTempPath()) + GetDirBytes(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "Temp"))) / 1048576.0;

            try
            {
                using (var key = Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired", false))
                {
                    r.RebootRequired = (key != null);
                }
            }
            catch { }
        }

        public static double CleanTempFolders()
        {
            long freed = 0;
            string[] dirs = new[]
            {
                Path.GetTempPath(),
                Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "Temp")
            };

            foreach (string dir in dirs)
            {
                if (!Directory.Exists(dir)) continue;
                foreach (string file in Directory.GetFiles(dir, "*", SearchOption.TopDirectoryOnly))
                {
                    try
                    {
                        var fi = new FileInfo(file);
                        long len = fi.Length;
                        fi.Delete();
                        freed += len;
                    }
                    catch { }
                }
            }
            return freed / 1048576.0;
        }

        private static void BuildServiceAudit(HealthReport r, bool throttleStopAvailable)
        {
            r.ServiceAudit.Add(new KeyValuePair<string, string>("DiagTrack (Windows Telemetry)", GetServiceState("DiagTrack")));
            r.ServiceAudit.Add(new KeyValuePair<string, string>("SysMain (Superfetch)", GetServiceState("SysMain")));

            int ptOff = ReadDword(Registry.LocalMachine, @"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling", "PowerThrottlingOff", 0);
            r.ServiceAudit.Add(new KeyValuePair<string, string>("Windows Power Throttling", ptOff == 1 ? "Disabled (Performance)" : "Enabled (Default)"));

            int gameMode = ReadDword(Registry.CurrentUser, @"Software\Microsoft\GameBar", "AutoGameModeEnabled", 0);
            r.ServiceAudit.Add(new KeyValuePair<string, string>("Windows Game Mode", gameMode == 1 ? "Enabled" : "Default"));

            r.ServiceAudit.Add(new KeyValuePair<string, string>("ThrottleStop PL1/PL2 Bridge", throttleStopAvailable ? "Connected" : "Not Found (Tier-1 Only)"));
        }

        private static void ComputeScoreAndAdvice(HealthReport r)
        {
            int score = 100;

            if (r.BatteryWearPct > 25) { score -= 12; r.Recommendations.Add(string.Format("Wear baterai {0:0.0}% ({1} siklus). Gunakan Charge Threshold 80% jika sering colok charger.", r.BatteryWearPct, r.CycleCount)); }
            else if (r.BatteryWearPct > 15) { score -= 5; r.Recommendations.Add(string.Format("Wear baterai {0:0.0}% ({1} siklus). Kondisi baik; hindari membiarkan baterai habis < 10%.", r.BatteryWearPct, r.CycleCount)); }

            if (r.SystemDriveFreePct > 0 && r.SystemDriveFreePct < 15) { score -= 18; r.Recommendations.Add(string.Format("Ruang kosong SSD C: tersisa {0:0.0}% ({1:0.0} GB). Sisakan minimal 15% agar SSD awet & cepat.", r.SystemDriveFreePct, r.SystemDriveFreeGb)); }
            if (r.SsdSmartSupported && r.SsdTempC > 65) { score -= 12; r.Recommendations.Add(string.Format("Suhu SSD tinggi ({0}°C). Pastikan aliran udara bawah laptop tidak tertutup.", r.SsdTempC)); }

            bool highIdle = r.IdleAvgTempC.HasValue && r.IdleAvgTempC.Value >= 65.0;
            bool warmIdle = r.IdleAvgTempC.HasValue && r.IdleAvgTempC.Value >= 56.0;
            bool severeThrottle = r.ThrottleEvents7Days >= 10 || r.ContextThrottleCount >= 3 || r.HighTempStressCount >= 2;
            bool mildThrottle = r.ThrottleEvents7Days >= 4 || r.ContextThrottleCount >= 1 || r.HighTempStressCount >= 1;

            if (highIdle || severeThrottle)
            {
                score -= 20;
                r.ThermalStatusLevel = "REPASTA";
                r.ThermalStatusLabel = "DISARANKAN BERSIH DEBU / REPASTA";
                r.RepasteChecklist = "Langkah: 1) Bersihkan debu kipas & sirip heatsink, 2) Ganti thermal paste (disarankan PTM7950 / pasta non-konduktif), 3) Pastikan ventilasi bawah tidak tertutup.";
                r.Recommendations.Add(string.Format(
                    "Indikasi termal berat: Event ID 37={0}x (7 hari), AC Throttle={1}x, Stress >=88°C={2}x{3}. {4}",
                    r.ThrottleEvents7Days, r.ContextThrottleCount, r.HighTempStressCount,
                    r.IdleAvgTempC.HasValue ? string.Format(", Suhu Idle={0:0.0}°C", r.IdleAvgTempC.Value) : "",
                    r.RepasteChecklist));
            }
            else if (warmIdle || mildThrottle)
            {
                score -= 8;
                r.ThermalStatusLevel = "HANGAT";
                r.ThermalStatusLabel = "HANGAT — Cek Aliran Udara / Kipas";
                r.RepasteChecklist = "Tips: Gunakan laptop di permukaan keras/datar, jangan tutup lubang hisap udara bawah.";
                r.Recommendations.Add(string.Format(
                    "Pendingin mulai hangat (Event ID 37={0}x{1}). Pastikan ventilasi bawah lancar.",
                    r.ThrottleEvents7Days,
                    r.IdleAvgTempC.HasValue ? string.Format(", Suhu Idle={0:0.0}°C", r.IdleAvgTempC.Value) : ""));
            }
            else
            {
                r.ThermalStatusLevel = "OPTIMAL";
                r.ThermalStatusLabel = "OPTIMAL — Pendingin Sehat";
            }

            if (r.UptimeDays >= 7.0) { score -= 8; r.Recommendations.Add(string.Format("Uptime Windows {0:0.0} hari tanpa restart penuh. Disarankan Restart untuk menyegarkan kernel.", r.UptimeDays)); }
            if (r.TempJunkMb >= 1024) { score -= 7; r.Recommendations.Add(string.Format("File sementara (%TEMP%) menumpuk {0:0} MB. Gunakan tombol Bersihkan Sampah.", r.TempJunkMb)); }
            if (r.RebootRequired) { score -= 5; r.Recommendations.Add("Ada Windows Update menunggu Restart."); }

            if (r.Recommendations.Count == 0)
                r.Recommendations.Add("Semua metrik kesehatan laptop dalam kondisi optimal. Pertahankan perawatan rutin!");

            r.Score = Math.Max(0, Math.Min(100, score));
        }

        private static string GetServiceState(string name)
        {
            try
            {
                using (var sc = new ServiceController(name))
                    return sc.Status.ToString();
            }
            catch
            {
                return "Unavailable";
            }
        }

        private static int ReadDword(RegistryKey root, string path, string name, int fallback)
        {
            try
            {
                using (var k = root.OpenSubKey(path, false))
                {
                    if (k == null) return fallback;
                    object v = k.GetValue(name);
                    return v != null ? Convert.ToInt32(v) : fallback;
                }
            }
            catch { return fallback; }
        }

        private static long GetDirBytes(string path)
        {
            long sum = 0;
            try
            {
                if (!Directory.Exists(path)) return 0;
                int checkedCount = 0;
                foreach (string f in Directory.GetFiles(path, "*", SearchOption.TopDirectoryOnly))
                {
                    try { sum += new FileInfo(f).Length; } catch { }
                    if (++checkedCount > 1500) break;
                }
            }
            catch { }
            return sum;
        }

        private static string ReadXmlNode(XmlNode parent, string localName)
        {
            foreach (XmlNode child in parent.ChildNodes)
            {
                if (string.Equals(child.LocalName, localName, StringComparison.OrdinalIgnoreCase))
                    return child.InnerText;
            }
            return null;
        }

        private static int ParseInt(string s)
        {
            int v;
            return int.TryParse(s, out v) ? v : 0;
        }
    }
}
