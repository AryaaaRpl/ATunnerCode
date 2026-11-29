using System;
using System.Management;
using System.ServiceProcess;
using Microsoft.Win32;

namespace T480sTuner.Core
{
    public class BatteryThresholdStatus
    {
        public bool HardwareSupported { get; set; }
        public string BackendName { get; set; }
        public bool ThresholdEnabled { get; set; }
        public int StartPercent { get; set; }
        public int StopPercent { get; set; }
        public string Notes { get; set; }
    }

    public static class BatteryChargeThreshold
    {
        private static readonly string[] PwrmgrPaths = new string[]
        {
            @"SOFTWARE\WOW6432Node\Lenovo\PWRMGRV\Data",
            @"SOFTWARE\Lenovo\PWRMGRV\Data"
        };

        public static BatteryThresholdStatus Detect(HardwareProfile hw)
        {
            var status = new BatteryThresholdStatus
            {
                HardwareSupported = false,
                BackendName = "Smart Battery Care Alert (Software)",
                ThresholdEnabled = false,
                StartPercent = 40,
                StopPercent = 80,
                Notes = "Laptop ini tidak mengekspos Charge Threshold EC/BIOS secara langsung; gunakan Smart Battery Alert 20%–80%."
            };

            // 1. Check ThinkPad Power Manager Registry (PWRMGRV)
            foreach (string path in PwrmgrPaths)
            {
                try
                {
                    using (RegistryKey key = Registry.LocalMachine.OpenSubKey(path, false))
                    {
                        if (key != null)
                        {
                            object startCtrl = key.GetValue("ChargeStartControl");
                            object stopCtrl = key.GetValue("ChargeStopControl");
                            object startPct = key.GetValue("ChargeStartPercentage");
                            object stopPct = key.GetValue("ChargeStopPercentage");

                            if (startPct != null || stopPct != null || startCtrl != null || stopCtrl != null)
                            {
                                status.HardwareSupported = true;
                                status.BackendName = "ThinkPad Power Manager (PWRMGRV)";
                                status.ThresholdEnabled = (Convert.ToInt32(stopCtrl ?? 0) == 1);
                                status.StartPercent = ClampInt(Convert.ToInt32(startPct ?? 40), 20, 75);
                                status.StopPercent = ClampInt(Convert.ToInt32(stopPct ?? 80), 50, 95);
                                status.Notes = "Kontrol Charge Threshold ThinkPad aktif melalui Lenovo Power Management Driver.";
                                return status;
                            }
                        }
                    }
                }
                catch { }
            }

            // 2. Check Lenovo BIOS WMI (root\WMI -> Lenovo_BiosSetting)
            if (hw != null && hw.Manufacturer != null &&
                hw.Manufacturer.IndexOf("LENOVO", StringComparison.OrdinalIgnoreCase) >= 0)
            {
                try
                {
                    using (var searcher = new ManagementObjectSearcher(@"root\WMI", "SELECT CurrentSetting FROM Lenovo_BiosSetting"))
                    {
                        foreach (ManagementObject obj in searcher.Get())
                        {
                            string val = Convert.ToString(obj["CurrentSetting"]);
                            if (!string.IsNullOrEmpty(val) &&
                                (val.IndexOf("Battery", StringComparison.OrdinalIgnoreCase) >= 0 ||
                                 val.IndexOf("Conservation", StringComparison.OrdinalIgnoreCase) >= 0))
                            {
                                status.HardwareSupported = true;
                                status.BackendName = "Lenovo BIOS WMI (Lenovo_BiosSetting)";
                                status.Notes = "Terdeteksi setting baterai Lenovo BIOS WMI: " + val;
                                return status;
                            }
                        }
                    }
                }
                catch { }
            }

            return status;
        }

        public static string ApplyThreshold(HardwareProfile hw, bool enableHardware, int startPct, int stopPct)
        {
            startPct = ClampInt(startPct, 20, 75);
            stopPct = ClampInt(stopPct, 50, 95);
            if (startPct >= stopPct)
                startPct = Math.Max(20, stopPct - 10);

            foreach (string path in PwrmgrPaths)
            {
                try
                {
                    using (RegistryKey key = Registry.LocalMachine.OpenSubKey(path, true))
                    {
                        if (key != null)
                        {
                            key.SetValue("ChargeStartControl", enableHardware ? 1 : 0, RegistryValueKind.DWord);
                            key.SetValue("ChargeStopControl", enableHardware ? 1 : 0, RegistryValueKind.DWord);
                            key.SetValue("ChargeStartPercentage", startPct, RegistryValueKind.DWord);
                            key.SetValue("ChargeStopPercentage", stopPct, RegistryValueKind.DWord);

                            TryRefreshLenovoPowerService();

                            return enableHardware
                                ? string.Format("ThinkPad Charge Threshold diaktifkan ({0}% – {1}%).", startPct, stopPct)
                                : "ThinkPad Charge Threshold dinonaktifkan (cas penuh 100%).";
                        }
                    }
                }
                catch { }
            }

            return string.Format("Smart Battery Care Alert disimpan (target {0}% – {1}%). Laptop akan memberi notifikasi Toast saat baterai mencapai batas.", startPct, stopPct);
        }

        private static void TryRefreshLenovoPowerService()
        {
            string[] svcNames = new string[] { "IBMPMSVC", "PowerMgr" };
            foreach (string name in svcNames)
            {
                try
                {
                    using (var sc = new ServiceController(name))
                    {
                        if (sc.Status == ServiceControllerStatus.Running && sc.CanStop)
                        {
                            sc.Stop();
                            sc.WaitForStatus(ServiceControllerStatus.Stopped, TimeSpan.FromSeconds(4));
                            sc.Start();
                            sc.WaitForStatus(ServiceControllerStatus.Running, TimeSpan.FromSeconds(4));
                            return;
                        }
                    }
                }
                catch { }
            }
        }

        private static int ClampInt(int val, int min, int max)
        {
            if (val < min) return min;
            if (val > max) return max;
            return val;
        }
    }
}
