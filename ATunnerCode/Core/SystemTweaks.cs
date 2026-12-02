using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.ServiceProcess;
using Microsoft.Win32;

namespace T480sTuner.Core
{
    public class SystemTweaks
    {
        public static List<string> ApplyPerformanceTweaks(bool disableTelemetry, bool disableSysMain, bool disablePowerThrottling, bool optimizeNetworkTcp, bool enableGameMode)
        {
            var log = new List<string>();

            if (disableTelemetry)
            {
                SetServiceStartup("DiagTrack", "disabled", log);
                SetRegDword(Registry.LocalMachine, @"SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", 0, log, "Telemetry Policy=0");
            }

            if (disableSysMain)
            {
                SetServiceStartup("SysMain", "disabled", log);
            }

            if (disablePowerThrottling)
            {
                SetRegDword(Registry.LocalMachine, @"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling", "PowerThrottlingOff", 1, log, "PowerThrottlingOff=1");
            }

            if (optimizeNetworkTcp)
            {
                ApplyNagleTweaks(true, log);
                RunNetsh("int tcp set global autotuninglevel=normal", log);
            }

            if (enableGameMode)
            {
                SetRegDword(Registry.CurrentUser, @"Software\Microsoft\GameBar", "AllowAutoGameMode", 1, log, "GameMode=1");
                SetRegDword(Registry.CurrentUser, @"Software\Microsoft\GameBar", "AutoGameModeEnabled", 1, log, "AutoGameMode=1");
            }

            return log;
        }

        public static List<string> RestoreDefaults()
        {
            var log = new List<string>();
            SetServiceStartup("DiagTrack", "auto", log);
            SetServiceStartup("SysMain", "auto", log);
            SetRegDword(Registry.LocalMachine, @"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling", "PowerThrottlingOff", 0, log, "PowerThrottlingOff=0");
            ApplyNagleTweaks(false, log);
            log.Add("Restored default Windows service & throttling settings.");
            return log;
        }

        private static void ApplyNagleTweaks(bool disableNagle, List<string> log)
        {
            try
            {
                using (var interfaces = Registry.LocalMachine.OpenSubKey(
                    @"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces", true))
                {
                    if (interfaces == null) return;
                    int count = 0;
                    foreach (string subName in interfaces.GetSubKeyNames())
                    {
                        using (var sub = interfaces.OpenSubKey(subName, true))
                        {
                            if (sub == null) continue;
                            if (sub.GetValue("DhcpIPAddress") != null || sub.GetValue("IPAddress") != null)
                            {
                                if (disableNagle)
                                {
                                    sub.SetValue("TcpAckFrequency", 1, RegistryValueKind.DWord);
                                    sub.SetValue("TCPNoDelay", 1, RegistryValueKind.DWord);
                                }
                                else
                                {
                                    sub.DeleteValue("TcpAckFrequency", false);
                                    sub.DeleteValue("TCPNoDelay", false);
                                }
                                count++;
                            }
                        }
                    }
                    log.Add(string.Format("TCP Nagle {0} on {1} interface(s)", disableNagle ? "disabled (low latency)" : "restored", count));
                }
            }
            catch (Exception ex)
            {
                log.Add("Network tweak warning: " + ex.Message);
            }
        }

        private static void SetServiceStartup(string serviceName, string mode, List<string> log)
        {
            try
            {
                RunProcess("sc.exe", string.Format("config \"{0}\" start= {1}", serviceName, mode));
                using (var sc = new ServiceController(serviceName))
                {
                    if (mode == "disabled" && sc.Status == ServiceControllerStatus.Running)
                        sc.Stop();
                    else if (mode == "auto" && sc.Status == ServiceControllerStatus.Stopped)
                        sc.Start();
                }
                log.Add(string.Format("Service {0} -> {1}", serviceName, mode));
            }
            catch (Exception ex)
            {
                log.Add(string.Format("Service {0}: {1}", serviceName, ex.Message));
            }
        }

        private static void SetRegDword(RegistryKey root, string subPath, string name, int value, List<string> log, string label)
        {
            try
            {
                using (var key = root.CreateSubKey(subPath))
                {
                    if (key != null)
                    {
                        key.SetValue(name, value, RegistryValueKind.DWord);
                        log.Add("Registry: " + label);
                    }
                }
            }
            catch (Exception ex)
            {
                log.Add(label + " failed: " + ex.Message);
            }
        }

        private static void RunNetsh(string args, List<string> log)
        {
            RunProcess("netsh.exe", args);
            log.Add("netsh " + args);
        }

        private static void RunProcess(string file, string args)
        {
            var psi = new ProcessStartInfo(file, args)
            {
                UseShellExecute = false,
                CreateNoWindow = true
            };
            using (var p = Process.Start(psi))
            {
                p.WaitForExit(4000);
            }
        }

        private const string AutoStartTaskName = "ATunnerCode_AutoStart";

        public static bool IsAutoStartEnabled()
        {
            try
            {
                var psi = new ProcessStartInfo("schtasks.exe", string.Format("/Query /TN \"{0}\"", AutoStartTaskName))
                {
                    UseShellExecute = false,
                    CreateNoWindow = true,
                    RedirectStandardOutput = true,
                    RedirectStandardError = true
                };
                using (var p = Process.Start(psi))
                {
                    p.WaitForExit(3000);
                    return p.ExitCode == 0;
                }
            }
            catch
            {
                return false;
            }
        }

        public static string SetAutoStart(bool enable)
        {
            try
            {
                if (enable)
                {
                    string exePath = Process.GetCurrentProcess().MainModule.FileName;
                    string args = string.Format("/Create /TN \"{0}\" /TR \"\\\"{1}\\\"\" /SC ONLOGON /RL HIGHEST /F",
                        AutoStartTaskName, exePath);
                    RunProcess("schtasks.exe", args);
                    return IsAutoStartEnabled()
                        ? "Auto-Run on Startup diaktifkan (Task Scheduler / Highest Privileges)."
                        : "Gagal mengaktifkan Auto-Run on Startup.";
                }
                else
                {
                    RunProcess("schtasks.exe", string.Format("/Delete /TN \"{0}\" /F", AutoStartTaskName));
                    return !IsAutoStartEnabled()
                        ? "Auto-Run on Startup dinonaktifkan."
                        : "Gagal menghapus jadwal Auto-Run on Startup.";
                }
            }
            catch (Exception ex)
            {
                return "Auto-Run on Startup error: " + ex.Message;
            }
        }
    }
}
