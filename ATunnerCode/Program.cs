using System;
using System.Threading;
using System.Windows;
using T480sTuner.Core;
using T480sTuner.UI;

namespace T480sTuner
{
    internal static class Program
    {
        [STAThread]
        private static int Main(string[] args)
        {
            if (args.Length > 0)
            {
                if (string.Equals(args[0], "--self-test", StringComparison.OrdinalIgnoreCase))
                {
                    var hw = HardwareProfiler.Detect();
                    var snap = MemoryEngine.GetSnapshot();
                    var cpuMon = new CpuMonitor();
                    cpuMon.Sample();
                    Thread.Sleep(200);
                    var cpu = cpuMon.Sample();
                    var live = PowerTuner.DetectLiveState(cpu.IsOnAc);

                    Console.WriteLine("App: ATunnerCode");
                    Console.WriteLine("Device: {0} {1} (BIOS {2})", hw.Manufacturer, hw.Model, hw.BiosVersion);
                    Console.WriteLine("CPU: {0} ({1}C/{2}T) | Live: {3:0.00} GHz ({4:0}% load)",
                        hw.CpuName, hw.PhysicalCores, hw.LogicalProcessors, cpu.CurrentGhz, cpu.LoadPercent);
                    Console.WriteLine("GPU: {0}", hw.GpuSummary);
                    Console.WriteLine("PowerDraw: {0:0.1} W ({1}) | Source: {2} ({3}%)",
                        cpu.PowerDrawWatts, cpu.PowerDrawSource, cpu.IsOnAc ? "AC" : "Battery", cpu.BatteryPercent);
                    Console.WriteLine("DetectedPowerMode: {0} ({1})", live.DetectedModeLabel, live.SummaryDetail);
                    Console.WriteLine("RAM: {0:0.00}/{1:0.00} GB ({2}%, {3} MHz)", snap.UsedGB, snap.TotalGB, snap.LoadPercent, hw.RamSpeedMhz);
                    return 0;
                }

                if (string.Equals(args[0], "--clean", StringComparison.OrdinalIgnoreCase))
                {
                    var engine = new MemoryEngine();
                    var res = engine.Optimize(
                        MemoryArea.WorkingSet |
                        MemoryArea.StandbyList |
                        MemoryArea.ModifiedPageList |
                        MemoryArea.CombinedPageList |
                        MemoryArea.SystemFileCache);
                    Console.WriteLine("Cleaned in {0:0}ms, Freed: {1:0.0} MB ({2})",
                        res.Duration.TotalMilliseconds, res.FreedMB, string.Join(", ", res.Details));
                    return 0;
                }
            }

            bool createdNew;
            using (var mutex = new Mutex(true, "ATunnerCode_SingleInstance_Mutex", out createdNew))
            {
                if (!createdNew)
                {
                    MessageBox.Show("ATunnerCode sudah berjalan di System Tray.", "ATunnerCode",
                        MessageBoxButton.OK, MessageBoxImage.Information);
                    return 0;
                }

                var app = new Application();
                app.ShutdownMode = ShutdownMode.OnExplicitShutdown;
                var win = new MainWindow();
                app.Run(win);
            }
            return 0;
        }
    }
}
