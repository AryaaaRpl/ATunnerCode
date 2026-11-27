using System;
using System.Collections.Generic;
using System.Management;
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
    }

    public static class HardwareProfiler
    {
        public static HardwareProfile Detect()
        {
            var profile = new HardwareProfile
            {
                Manufacturer = "Unknown",
                Model = "ThinkPad",
                BiosVersion = "",
                CpuName = "Unknown CPU",
                PhysicalCores = Environment.ProcessorCount / 2,
                LogicalProcessors = Environment.ProcessorCount,
                MaxClockMhz = 0,
                GpuSummary = "Unknown GPU",
                TotalRamGb = Math.Round(MemoryEngine.GetSnapshot().TotalGB, 1),
                RamSpeedMhz = 0,
                OsVersion = Environment.OSVersion.VersionString,
                PlatformClass = "Generic Laptop"
            };

            try
            {
                using (var key = Registry.LocalMachine.OpenSubKey(@"HARDWARE\DESCRIPTION\System\BIOS", false))
                {
                    if (key != null)
                    {
                        profile.Manufacturer = Convert.ToString(key.GetValue("SystemManufacturer") ?? "Unknown").Trim();
                        profile.Model = Convert.ToString(key.GetValue("SystemProductName") ?? "Unknown").Trim();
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

            if (profile.CpuName.IndexOf("i7-8650U", StringComparison.OrdinalIgnoreCase) >= 0)
                profile.PlatformClass = "Intel 8th Gen (Kaby Lake-R Mobile 15W)";
            else if (profile.CpuName.IndexOf("Intel", StringComparison.OrdinalIgnoreCase) >= 0)
                profile.PlatformClass = "Intel Platform";
            else if (profile.CpuName.IndexOf("AMD", StringComparison.OrdinalIgnoreCase) >= 0 ||
                     profile.CpuName.IndexOf("Ryzen", StringComparison.OrdinalIgnoreCase) >= 0)
                profile.PlatformClass = "AMD Ryzen Platform";

            return profile;
        }
    }
}
