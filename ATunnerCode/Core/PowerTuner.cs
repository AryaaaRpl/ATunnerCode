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

    public class LivePowerState
    {
        public string WindowsSchemeName;
        public string DetectedModeLabel;
        public T480sProfile? MatchedProfile;
        public int BoostMode;
        public int EppValue;
        public int MinCpuPct;
        public int MaxCpuPct;
        public int UhdMode;
        public bool IsOnAc;

        public string SummaryDetail
        {
            get
            {
                string boostTxt = BoostMode == 0 ? "Turbo Off"
                    : (BoostMode == 2 ? "Turbo Aggressive"
                    : (BoostMode == 3 ? "Turbo Efficient" : "Turbo Mode " + BoostMode));
                string uhdTxt = UhdMode == 0 ? "UHD Eco" : (UhdMode == 2 ? "UHD Max" : "UHD Balanced");
                return string.Format("{0} • {1} • WinEPP {2} • CPU {3}–{4}% • {5}",
                    IsOnAc ? "AC" : "Baterai", boostTxt, EppValue, MinCpuPct, MaxCpuPct, uhdTxt);
            }
        }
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

        public static void GetPresetSpecs(
            T480sProfile profile,
            out int pl1Watts, out int pl2Watts, out int sstMin, out int sstMax, out int tsEpp255)
        {
            GetAdaptivePresetSpecs(null, profile, 0, out pl1Watts, out pl2Watts, out sstMin, out sstMax, out tsEpp255);
        }

        public static void GetAdaptivePresetSpecs(
            HardwareProfile hw, T480sProfile profile, int thermalCeilingWatts,
            out int pl1Watts, out int pl2Watts, out int sstMin, out int sstMax, out int tsEpp255)
        {
            int baseTdp = (hw != null && hw.BaselineTdpWatts > 0) ? hw.BaselineTdpWatts : 15;
            int maxMult = (hw != null && hw.MaxTurboMultiplier > 0) ? hw.MaxTurboMultiplier : 42;
            sstMax = maxMult;

            switch (profile)
            {
                case T480sProfile.BatteryEco:
                    // 15W -> 15W/25W; 28W (i3-1220P) -> 22W/38W; 45W -> 35W/55W
                    pl1Watts = baseTdp <= 15 ? 15 : (int)Math.Round(baseTdp * 0.78);
                    pl2Watts = baseTdp <= 15 ? 25 : (int)Math.Round(baseTdp * 1.35);
                    sstMin = 1;
                    tsEpp255 = 168;
                    break;
                case T480sProfile.BalancedDaily:
                    // 15W -> 25W/44W; 28W (i3-1220P) -> 28W/55W; 45W -> 45W/80W
                    pl1Watts = baseTdp <= 15 ? 25 : baseTdp;
                    pl2Watts = baseTdp <= 15 ? 44 : (int)Math.Round(baseTdp * 1.95);
                    sstMin = 1;
                    tsEpp255 = 90;
                    break;
                case T480sProfile.PerformanceGaming:
                    // 15W -> 35W/44W; 28W -> 38W/64W; 45W -> 60W/95W
                    pl1Watts = baseTdp <= 15 ? 35 : (int)Math.Round(baseTdp * 1.35);
                    pl2Watts = baseTdp <= 15 ? 44 : (int)Math.Round(baseTdp * 2.25);
                    sstMin = Math.Max(8, (int)Math.Round(maxMult * 0.28));
                    tsEpp255 = 0;
                    break;
                case T480sProfile.OverclockSustained:
                    // 15W -> 44W/51W; 28W -> 45W/64W; 45W -> 75W/110W
                    pl1Watts = baseTdp <= 15 ? 44 : (int)Math.Round(baseTdp * 1.62);
                    pl2Watts = baseTdp <= 15 ? 51 : (int)Math.Round(baseTdp * 2.35);
                    sstMin = Math.Max(20, (int)Math.Round(maxMult * 0.70));
                    tsEpp255 = 0;
                    break;
                default:
                    pl1Watts = baseTdp;
                    pl2Watts = (int)Math.Round(baseTdp * 1.8);
                    sstMin = 1;
                    tsEpp255 = 90;
                    break;
            }

            if (thermalCeilingWatts >= 12)
            {
                pl1Watts = Math.Min(pl1Watts, thermalCeilingWatts);
                pl2Watts = Math.Max(pl1Watts, Math.Min(pl2Watts, thermalCeilingWatts + 12));
            }
        }

        public static bool GetEffectivePresetSpecs(
            HardwareProfile hw, T480sProfile profile, AppSettings settings,
            out int pl1Watts, out int pl2Watts, out int sstMin, out int sstMax, out int tsEpp255, out int winEpp100)
        {
            int ceiling = settings != null ? settings.ThermalCeilingWatts : 0;
            GetAdaptivePresetSpecs(hw, profile, ceiling, out pl1Watts, out pl2Watts, out sstMin, out sstMax, out tsEpp255);
            winEpp100 = (int)Math.Round(tsEpp255 / 255.0 * 100.0);

            if (settings != null && settings.CustomPresets != null)
            {
                PresetOverride ov;
                if (settings.CustomPresets.TryGetValue(profile.ToString(), out ov) && ov != null)
                {
                    pl1Watts = Math.Max(10, Math.Min(120, ov.Pl1Watts));
                    pl2Watts = Math.Max(pl1Watts, Math.Min(160, ov.Pl2Watts));
                    sstMin = Math.Max(1, Math.Min(60, ov.SstMin));
                    sstMax = Math.Max(sstMin, Math.Min(60, ov.SstMax));
                    tsEpp255 = Math.Max(0, Math.Min(255, ov.TsEpp));
                    winEpp100 = Math.Max(0, Math.Min(100, ov.WinEpp));
                    return true;
                }
            }
            return false;
        }

        public static string GetActiveSchemeName()
        {
            string output = RunPowerCfg("/getactivescheme");
            var m = Regex.Match(output, @"\(([^)]+)\)");
            return m.Success ? m.Groups[1].Value : "Balanced";
        }

        public static LivePowerState DetectLiveState(bool isOnAc)
        {
            string activeGuid = ReadReg(@"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes", "ActivePowerScheme")
                ?? "381b4222-f694-41f0-9685-ff5bb260df2e";
            string schemeName = ReadReg(@"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\" + activeGuid, "FriendlyName");
            if (string.IsNullOrEmpty(schemeName) || schemeName.StartsWith("@"))
                schemeName = GetActiveSchemeName();

            var state = new LivePowerState
            {
                WindowsSchemeName = schemeName,
                IsOnAc = isOnAc,
                BoostMode = ReadPowerSettingReg(activeGuid, SubProcessor, PerfBoostMode, isOnAc, 1),
                EppValue = ReadPowerSettingReg(activeGuid, SubProcessor, PerfEpp, isOnAc, 50),
                MinCpuPct = ReadPowerSettingReg(activeGuid, SubProcessor, ProcMin, isOnAc, 5),
                MaxCpuPct = ReadPowerSettingReg(activeGuid, SubProcessor, ProcMax, isOnAc, 100),
                UhdMode = ReadPowerSettingReg(activeGuid, SubIntelGfx, GpuPowerPlan, isOnAc, 1)
            };

            if ((state.BoostMode == 0 || state.EppValue >= 60) && state.UhdMode == 0)
            {
                state.MatchedProfile = T480sProfile.BatteryEco;
                state.DetectedModeLabel = "Hemat Baterai (Quiet)";
            }
            else if (state.MinCpuPct >= 95 && state.BoostMode == 2 && state.EppValue == 0 && state.UhdMode == 2)
            {
                state.MatchedProfile = T480sProfile.OverclockSustained;
                state.DetectedModeLabel = "Overclock Sustained";
            }
            else if (state.EppValue <= 20 && state.UhdMode >= 1 && (state.BoostMode == 2 || state.BoostMode == 1))
            {
                state.MatchedProfile = T480sProfile.PerformanceGaming;
                state.DetectedModeLabel = "Performa / Gaming";
            }
            else if (state.BoostMode == 3 && state.EppValue >= 25 && state.EppValue <= 59)
            {
                state.MatchedProfile = T480sProfile.BalancedDaily;
                state.DetectedModeLabel = "Harian Seimbang";
            }
            else
            {
                state.MatchedProfile = null;
                state.DetectedModeLabel = "Custom (" + state.WindowsSchemeName + ")";
            }

            return state;
        }

        private static int ReadPowerSettingReg(string schemeGuid, string subGroup, string settingGuid, bool isOnAc, int fallback)
        {
            string valName = isOnAc ? "ACSettingIndex" : "DCSettingIndex";
            string[] bases = new[]
            {
                @"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\" + schemeGuid + @"\" + subGroup + @"\" + settingGuid,
                @"SYSTEM\CurrentControlSet\Control\Power\User\Default\PowerSchemes\" + schemeGuid + @"\" + subGroup + @"\" + settingGuid
            };
            foreach (string path in bases)
            {
                try
                {
                    using (var key = Registry.LocalMachine.OpenSubKey(path, false))
                    {
                        if (key != null)
                        {
                            object v = key.GetValue(valName);
                            if (v != null) return Convert.ToInt32(v);
                        }
                    }
                }
                catch { }
            }
            return fallback;
        }

        public static string GetHardwareSummary()
        {
            string model = ReadReg(@"HARDWARE\DESCRIPTION\System\BIOS", "SystemProductName") ?? "ThinkPad T480s";
            string bios = ReadReg(@"HARDWARE\DESCRIPTION\System\BIOS", "BIOSVersion") ?? "";
            string cpu = ReadReg(@"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString") ?? "Intel Core i7-8650U";
            return string.Format("{0} {1} | {2}", model.Trim(), bios.Trim(), cpu.Trim());
        }

        public List<string> ApplyProfile(T480sProfile profile, PresetOverride customOverride = null)
        {
            var log = new List<string>();
            switch (profile)
            {
                case T480sProfile.BatteryEco:
                    SetAcDc(SubProcessor, PerfBoostMode, 3, 3);
                    SetAcDc(SubProcessor, PerfEpp, customOverride != null ? customOverride.WinEpp : 66, 75);
                    SetAcDc(SubProcessor, ProcMin, 5, 5);
                    SetAcDc(SubProcessor, ProcMax, 100, 95);
                    SetAcDc(SubProcessor, SysCoolPol, 0, 0);
                    SetAcDc(SubIntelGfx, GpuPowerPlan, 0, 0);
                    SetAcDc(SubPciExpress, PcieAspm, 2, 2);
                    log.Add("Mode [Hemat Baterai / Quiet Spot] aktif.");
                    break;

                case T480sProfile.BalancedDaily:
                    SetAcDc(SubProcessor, PerfBoostMode, 3, 3);
                    SetAcDc(SubProcessor, PerfEpp, customOverride != null ? customOverride.WinEpp : 35, 55);
                    SetAcDc(SubProcessor, ProcMin, 5, 5);
                    SetAcDc(SubProcessor, ProcMax, 100, 99);
                    SetAcDc(SubProcessor, SysCoolPol, 1, 0);
                    SetAcDc(SubIntelGfx, GpuPowerPlan, 1, 1);
                    SetAcDc(SubPciExpress, PcieAspm, 1, 2);
                    log.Add("Mode [Harian Seimbang] aktif.");
                    break;

                case T480sProfile.PerformanceGaming:
                    SetAcDc(SubProcessor, PerfBoostMode, 2, 1);
                    SetAcDc(SubProcessor, PerfEpp, customOverride != null ? customOverride.WinEpp : 0, 20);
                    SetAcDc(SubProcessor, ProcMin, 10, 5);
                    SetAcDc(SubProcessor, ProcMax, 100, 100);
                    SetAcDc(SubProcessor, SysCoolPol, 1, 1);
                    SetAcDc(SubIntelGfx, GpuPowerPlan, 2, 1);
                    SetAcDc(SubPciExpress, PcieAspm, 0, 1);
                    log.Add("Mode [Performa / Gaming] aktif.");
                    break;

                case T480sProfile.OverclockSustained:
                    SetAcDc(SubProcessor, PerfBoostMode, 2, 2);
                    SetAcDc(SubProcessor, PerfEpp, customOverride != null ? customOverride.WinEpp : 0, 0);
                    SetAcDc(SubProcessor, ProcMin, 100, 50);
                    SetAcDc(SubProcessor, ProcMax, 100, 100);
                    SetAcDc(SubProcessor, SysCoolPol, 1, 1);
                    SetAcDc(SubIntelGfx, GpuPowerPlan, 2, 2);
                    SetAcDc(SubPciExpress, PcieAspm, 0, 0);
                    log.Add("Mode [Overclock Sustained] aktif.");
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
            return string.Format("Custom AC diterapkan: Boost={0}, WinEPP={1}, CPU={2}%–{3}%, UHD620={4}, Cooling={5}",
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
