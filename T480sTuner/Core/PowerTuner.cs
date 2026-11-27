using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace T480sTuner.Core
{
    public enum T480sProfile
    {
        BatteryEco,
        BalancedDaily,
        PerformanceGaming,
        OverclockSustained
    }

    public class PowerTuner
    {
        private const string SubProcessor = "54533251-82be-4824-96c1-47b60b740d00";
        private const string PerfBoostMode = "be337238-0d82-4146-a960-4f3749d470c7";
        private const string PerfEpp = "36687f9e-e3a5-4dbf-b1dc-15eb381c6863";
        private const string ProcMin = "893dee8e-2bef-41e0-89c6-b55d0929964c";
        private const string ProcMax = "bc5038f7-23e0-4960-96da-33abaf5935ec";
        private const string SysCoolPol = "94d3a615-a233-4da3-a795-8436d2452e14";

        private const string SubIntelGfx = "44f3beca-a7c0-460e-9df2-bb8b99e0cba6";
        private const string GpuPowerPlan = "3619c3f2-afb2-4afc-b0e9-e7fef372de36";

        private const string SubPciExpress = "501a4d13-42af-4429-9fd1-a8218c268e20";
        private const string PcieAspm = "ee12f906-d277-404b-b6da-e5fa1a576df5";

        public static string GetActiveSchemeName()
        {
            string output = RunPowerCfg("/getactivescheme");
            var m = Regex.Match(output, @"\(([^)]+)\)");
            return m.Success ? m.Groups[1].Value : "Unknown";
        }

        public static string GetHardwareSummary()
        {
            string model = ReadReg(@"HARDWARE\DESCRIPTION\System\BIOS", "SystemProductName") ?? "ThinkPad T480s";
            string bios = ReadReg(@"HARDWARE\DESCRIPTION\System\BIOS", "BIOSVersion") ?? "";
            string cpu = ReadReg(@"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString") ?? "Intel Core i7-8650U";
            return string.Format("{0} {1} | {2}", model.Trim(), bios.Trim(), cpu.Trim());
        }

        public List<string> ApplyProfile(T480sProfile profile)
        {
            var log = new List<string>();
            switch (profile)
            {
                case T480sProfile.BatteryEco:
                    SetAcDc(SubProcessor, PerfBoostMode, 0, 0);
                    SetAcDc(SubProcessor, PerfEpp, 70, 85);
                    SetAcDc(SubProcessor, ProcMin, 5, 5);
                    SetAcDc(SubProcessor, ProcMax, 85, 75);
                    SetAcDc(SubProcessor, SysCoolPol, 0, 0);
                    SetAcDc(SubIntelGfx, GpuPowerPlan, 0, 0);
                    SetAcDc(SubPciExpress, PcieAspm, 2, 2);
                    log.Add("Mode [Hemat Baterai] aktif: Turbo Off, EPP 70/85, Max CPU 85%/75%, UHD 620 Max Battery.");
                    break;

                case T480sProfile.BalancedDaily:
                    SetAcDc(SubProcessor, PerfBoostMode, 3, 3);
                    SetAcDc(SubProcessor, PerfEpp, 35, 55);
                    SetAcDc(SubProcessor, ProcMin, 5, 5);
                    SetAcDc(SubProcessor, ProcMax, 100, 99);
                    SetAcDc(SubProcessor, SysCoolPol, 1, 0);
                    SetAcDc(SubIntelGfx, GpuPowerPlan, 1, 1);
                    SetAcDc(SubPciExpress, PcieAspm, 1, 2);
                    log.Add("Mode [Harian Seimbang] aktif: Efficient Turbo, EPP 35/55, UHD 620 Balanced.");
                    break;

                case T480sProfile.PerformanceGaming:
                    SetAcDc(SubProcessor, PerfBoostMode, 2, 1);
                    SetAcDc(SubProcessor, PerfEpp, 0, 20);
                    SetAcDc(SubProcessor, ProcMin, 10, 5);
                    SetAcDc(SubProcessor, ProcMax, 100, 100);
                    SetAcDc(SubProcessor, SysCoolPol, 1, 1);
                    SetAcDc(SubIntelGfx, GpuPowerPlan, 2, 1);
                    SetAcDc(SubPciExpress, PcieAspm, 0, 1);
                    log.Add("Mode [Performa / Gaming] aktif: Aggressive Turbo, EPP 0, UHD 620 Max Perf, Active Cooling.");
                    break;

                case T480sProfile.OverclockSustained:
                    SetAcDc(SubProcessor, PerfBoostMode, 2, 2); // Aggressive Turbo AC & DC
                    SetAcDc(SubProcessor, PerfEpp, 0, 0);       // Instant max clock (EPP 0)
                    SetAcDc(SubProcessor, ProcMin, 100, 50);    // Lock high min clock on AC
                    SetAcDc(SubProcessor, ProcMax, 100, 100);   // 100% Max Turbo (up to 4.2 GHz)
                    SetAcDc(SubProcessor, SysCoolPol, 1, 1);    // Active Cooling
                    SetAcDc(SubIntelGfx, GpuPowerPlan, 2, 2);   // UHD 620 Max Performance
                    SetAcDc(SubPciExpress, PcieAspm, 0, 0);     // PCIe ASPM Off (no link sleep latency)
                    log.Add("Mode [Overclock Sustained] aktif: Min/Max CPU 100% (AC), Turbo Aggressive, EPP 0, UHD 620 Max Perf, ASPM Off.");
                    break;
            }

            RunPowerCfg("/setactive scheme_current");
            return log;
        }

        public string ApplyCustom(int boostModeAc, int eppAc, int minCpuAc, int maxCpuAc, int uhd620ModeAc, bool activeCoolingAc)
        {
            SetAc(SubProcessor, PerfBoostMode, boostModeAc);
            SetAc(SubProcessor, PerfEpp, eppAc);
            SetAc(SubProcessor, ProcMin, minCpuAc);
            SetAc(SubProcessor, ProcMax, maxCpuAc);
            SetAc(SubProcessor, SysCoolPol, activeCoolingAc ? 1 : 0);
            SetAc(SubIntelGfx, GpuPowerPlan, uhd620ModeAc);
            RunPowerCfg("/setactive scheme_current");
            return string.Format("Custom AC diterapkan: Boost={0}, EPP={1}, CPU={2}%–{3}%, UHD620={4}, Cooling={5}",
                boostModeAc, eppAc, minCpuAc, maxCpuAc, uhd620ModeAc, activeCoolingAc ? "Active" : "Passive");
        }

        public static bool? GetIntelDpstEnabled()
        {
            try
            {
                using (var key = Registry.LocalMachine.OpenSubKey(
                    @"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", false))
                {
                    if (key == null) return null;
                    object val = key.GetValue("FeatureTestControl");
                    if (val == null) return null;
                    int v = Convert.ToInt32(val);
                    return (v & 0x10) == 0;
                }
            }
            catch
            {
                return null;
            }
        }

        public static string SetIntelDpst(bool enableDpst)
        {
            try
            {
                using (var key = Registry.LocalMachine.OpenSubKey(
                    @"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", true))
                {
                    if (key == null) return "Registry driver Intel UHD 620 tidak ditemukan.";
                    int current = Convert.ToInt32(key.GetValue("FeatureTestControl") ?? 0x9200);
                    int updated = enableDpst ? (current & ~0x10) : (current | 0x10);
                    key.SetValue("FeatureTestControl", updated, RegistryValueKind.DWord);
                    return enableDpst
                        ? "Intel DPST Diaktifkan (restart agar efek terlihat)."
                        : "Intel DPST Dinonaktifkan (kecerahan & warna layar stabil; restart agar efek terlihat).";
                }
            }
            catch (Exception ex)
            {
                return "Gagal mengubah Intel DPST: " + ex.Message;
            }
        }

        private static void SetAcDc(string subGroup, string setting, int acVal, int dcVal)
        {
            RunPowerCfg(string.Format("/setacvalueindex scheme_current {0} {1} {2}", subGroup, setting, acVal));
            RunPowerCfg(string.Format("/setdcvalueindex scheme_current {0} {1} {2}", subGroup, setting, dcVal));
        }

        private static void SetAc(string subGroup, string setting, int acVal)
        {
            RunPowerCfg(string.Format("/setacvalueindex scheme_current {0} {1} {2}", subGroup, setting, acVal));
        }

        private static string RunPowerCfg(string args)
        {
            try
            {
                var psi = new ProcessStartInfo("powercfg.exe", args)
                {
                    UseShellExecute = false,
                    RedirectStandardOutput = true,
                    RedirectStandardError = true,
                    CreateNoWindow = true
                };
                using (var p = Process.Start(psi))
                {
                    string outStr = p.StandardOutput.ReadToEnd();
                    p.WaitForExit(4000);
                    return outStr;
                }
            }
            catch
            {
                return string.Empty;
            }
        }

        private static string ReadReg(string path, string name)
        {
            try
            {
                using (var key = Registry.LocalMachine.OpenSubKey(path, false))
                {
                    return key != null ? Convert.ToString(key.GetValue(name)) : null;
                }
            }
            catch
            {
                return null;
            }
        }
    }
}
