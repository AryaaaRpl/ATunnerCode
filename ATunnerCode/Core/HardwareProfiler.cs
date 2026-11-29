using System;
using System.Collections.Generic;
using System.Management;
using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace T480sTuner.Core
{
    public class HardwareProfile
    {
        public string Manufacturer { get; set; }
        public string Model { get; set; }
        public string BiosVersion { get; set; }
        public string CpuName { get; set; }
        public int PhysicalCores { get; set; }
        public int LogicalProcessors { get; set; }
        public int MaxClockMhz { get; set; }
        public string GpuSummary { get; set; }
        public double TotalRamGb { get; set; }
        public int RamSpeedMhz { get; set; }
        public string OsVersion { get; set; }
        public string PlatformClass { get; set; }

        // Adaptive Chip Classification
        public bool IsIntelCpu { get; set; }
        public int BaselineTdpWatts { get; set; }
        public int MaxTurboMultiplier { get; set; }
        public double MaxTurboGhz { get { return MaxTurboMultiplier / 10.0; } }
    }

    public static class HardwareProfiler
    {
        public static HardwareProfile Detect()
        {
            var profile = new HardwareProfile
            {
                Manufacturer = "Unknown",
                Model = "Laptop",
                BiosVersion = "",
                CpuName = "Unknown CPU",
                PhysicalCores = Math.Max(2, Environment.ProcessorCount / 2),
                LogicalProcessors = Environment.ProcessorCount,
                MaxClockMhz = 2100,
                GpuSummary = "Integrated Graphics",
                TotalRamGb = Math.Round(MemoryEngine.GetSnapshot().TotalGB, 1),
                RamSpeedMhz = 0,
                OsVersion = Environment.OSVersion.VersionString,
                PlatformClass = "Generic Laptop",
                IsIntelCpu = true,
                BaselineTdpWatts = 15,
                MaxTurboMultiplier = 42
            };

            try
            {
                using (var key = Registry.LocalMachine.OpenSubKey(@"HARDWARE\DESCRIPTION\System\BIOS", false))
                {
                    if (key != null)
                    {
                        profile.Manufacturer = Convert.ToString(key.GetValue("SystemManufacturer") ?? "Unknown").Trim();
                        profile.Model = Convert.ToString(key.GetValue("SystemProductName") ?? "Laptop").Trim();
                        profile.BiosVersion = Convert.ToString(key.GetValue("BIOSVersion") ?? "").Trim();
                    }
                }
                using (var key = Registry.LocalMachine.OpenSubKey(@"HARDWARE\DESCRIPTION\System\CentralProcessor\0", false))
                {
                    if (key != null)
                        profile.CpuName = Convert.ToString(key.GetValue("ProcessorNameString") ?? "Unknown CPU").Trim();
                }
            }
            catch { }

            try
            {
                using (var searcher = new ManagementObjectSearcher("SELECT NumberOfCores, NumberOfLogicalProcessors, MaxClockSpeed FROM Win32_Processor"))
                {
                    foreach (ManagementObject obj in searcher.Get())
                    {
                        profile.PhysicalCores = Convert.ToInt32(obj["NumberOfCores"]);
                        profile.LogicalProcessors = Convert.ToInt32(obj["NumberOfLogicalProcessors"]);
                        profile.MaxClockMhz = Convert.ToInt32(obj["MaxClockSpeed"]);
                        break;
                    }
                }
            }
            catch { }

            try
            {
                var gpus = new List<string>();
                using (var searcher = new ManagementObjectSearcher("SELECT Name FROM Win32_VideoController"))
                {
                    foreach (ManagementObject obj in searcher.Get())
                    {
                        string name = Convert.ToString(obj["Name"] ?? "").Trim();
                        if (!string.IsNullOrEmpty(name)) gpus.Add(name);
                    }
                }
                if (gpus.Count > 0) profile.GpuSummary = string.Join(" + ", gpus.ToArray());
            }
            catch { }

            try
            {
                using (var searcher = new ManagementObjectSearcher("SELECT ConfiguredClockSpeed, Speed FROM Win32_PhysicalMemory"))
                {
                    foreach (ManagementObject obj in searcher.Get())
                    {
                        object spd = obj["ConfiguredClockSpeed"] ?? obj["Speed"];
                        if (spd != null)
                        {
                            profile.RamSpeedMhz = Convert.ToInt32(spd);
                            break;
                        }
                    }
                }
            }
            catch { }

            ClassifyChip(profile);
            return profile;
        }

        public static void ClassifyChip(HardwareProfile p)
        {
            string cpu = p.CpuName ?? "";
            p.IsIntelCpu = cpu.IndexOf("AMD", StringComparison.OrdinalIgnoreCase) < 0 &&
                           cpu.IndexOf("Ryzen", StringComparison.OrdinalIgnoreCase) < 0;

            if (p.IsIntelCpu)
            {
                if (Regex.IsMatch(cpu, @"\b(HX|HK)\b|\d{4,5}HX|\d{4,5}HK|\d{4,5}H\b", RegexOptions.IgnoreCase))
                {
                    p.BaselineTdpWatts = 45;
                    p.MaxTurboMultiplier = 48;
                    p.PlatformClass = "Intel High-Performance H/HX (45W Class)";
                }
                else if (Regex.IsMatch(cpu, @"\d{4,5}P\b", RegexOptions.IgnoreCase))
                {
                    p.BaselineTdpWatts = 28;
                    p.MaxTurboMultiplier = cpu.IndexOf("1220P", StringComparison.OrdinalIgnoreCase) >= 0 ? 44 : 46;
                    p.PlatformClass = "Intel Performance Ultrabook P-Series (28W Class)";
                }
                else if (Regex.IsMatch(cpu, @"\d{4,5}U\b|\d{4,5}G[147]\b", RegexOptions.IgnoreCase))
                {
                    p.BaselineTdpWatts = 15;
                    p.MaxTurboMultiplier = cpu.IndexOf("8650U", StringComparison.OrdinalIgnoreCase) >= 0 ? 42 : 44;
                    p.PlatformClass = cpu.IndexOf("8650U", StringComparison.OrdinalIgnoreCase) >= 0
                        ? "Intel 8th Gen Kaby Lake-R (15W Class)"
                        : "Intel Ultrabook U/G-Series (15W Class)";
                }
                else
                {
                    p.BaselineTdpWatts = p.PhysicalCores >= 6 ? 28 : 15;
                    p.MaxTurboMultiplier = 44;
                    p.PlatformClass = string.Format("Intel Adaptive ({0}W Class)", p.BaselineTdpWatts);
                }
            }
            else
            {
                if (Regex.IsMatch(cpu, @"\d{4}(HX|H|HS)\b", RegexOptions.IgnoreCase))
                {
                    p.BaselineTdpWatts = 35;
                    p.MaxTurboMultiplier = 46;
                    p.PlatformClass = "AMD Ryzen H/HS Performance (35W+ Class)";
                }
                else
                {
                    p.BaselineTdpWatts = 15;
                    p.MaxTurboMultiplier = 43;
                    p.PlatformClass = "AMD Ryzen U-Series (15W Class)";
                }
            }
        }
    }
}
