using System;
using System.Diagnostics;
using System.Management;
using System.Runtime.InteropServices;
using System.Threading;

namespace T480sTuner.Core
{
    public struct CpuTelemetry
    {
        public double CurrentMhz;
        public double MaxMhz;
        public double LimitMhz;
        public double LoadPercent;
        public bool IsOnAc;
        public int BatteryPercent;
        public double? TempCelsius;
        public double PowerDrawWatts;
        public string PowerDrawSource;

        public double CurrentGhz { get { return CurrentMhz / 1000.0; } }
        public double MaxGhz { get { return MaxMhz / 1000.0; } }
    }

    public class CpuMonitor
    {
        private ulong _prevIdle;
        private ulong _prevKernel;
        private ulong _prevUser;
        private bool _hasPrev;
        private PerformanceCounter _perfCounter;
        private bool _perfCounterInitAttempted;
        private DateTime _lastTempCheck = DateTime.MinValue;
        private double? _cachedTempC;
        private double? _cachedBattWatts;
        private string _cachedBattSource;
        private int _tempQueryRunning = 0;

        public CpuTelemetry Sample()
        {
            var telemetry = new CpuTelemetry
            {
                CurrentMhz = 0,
                MaxMhz = 2100,
                LimitMhz = 2100,
                LoadPercent = 0,
                IsOnAc = true,
                BatteryPercent = 100
            };

            // 1. Power source (AC vs Battery)
            try
            {
                NativeMethods.SYSTEM_POWER_STATUS sps;
                if (NativeMethods.GetSystemPowerStatus(out sps))
                {
                    telemetry.IsOnAc = (sps.ACLineStatus == 1);
                    telemetry.BatteryPercent = sps.BatteryLifePercent <= 100 ? sps.BatteryLifePercent : 100;
                }
            }
            catch { }

            // 2. Real-time CPU Load (%) via GetSystemTimes
            try
            {
                NativeMethods.FILETIME idleFt, kernelFt, userFt;
                if (NativeMethods.GetSystemTimes(out idleFt, out kernelFt, out userFt))
                {
                    ulong idle = ToUInt64(idleFt);
                    ulong kernel = ToUInt64(kernelFt);
                    ulong user = ToUInt64(userFt);

                    if (_hasPrev)
                    {
                        ulong idleDiff = idle - _prevIdle;
                        ulong totalDiff = (kernel - _prevKernel) + (user - _prevUser);
                        if (totalDiff > 0)
                        {
                            double busy = (double)(totalDiff - idleDiff) / totalDiff * 100.0;
                            telemetry.LoadPercent = Math.Max(0, Math.Min(100, busy));
                        }
                    }

                    _prevIdle = idle;
                    _prevKernel = kernel;
                    _prevUser = user;
                    _hasPrev = true;
                }
            }
            catch { }

            // 3. Real-time CPU Frequency (MHz) via CallNtPowerInformation(ProcessorInformation)
            try
            {
                int count = Environment.ProcessorCount;
                int itemSize = Marshal.SizeOf(typeof(NativeMethods.PROCESSOR_POWER_INFORMATION));
                int totalSize = count * itemSize;
                IntPtr ptr = Marshal.AllocHGlobal(totalSize);
                try
                {
                    uint status = NativeMethods.CallNtPowerInformation(
                        NativeMethods.ProcessorInformation, IntPtr.Zero, 0, ptr, totalSize);
                    if (status == 0)
                    {
                        double sumCur = 0, sumMax = 0, sumLim = 0;
                        for (int i = 0; i < count; i++)
                        {
                            IntPtr itemPtr = new IntPtr(ptr.ToInt64() + (long)i * itemSize);
                            var info = (NativeMethods.PROCESSOR_POWER_INFORMATION)Marshal.PtrToStructure(
                                itemPtr, typeof(NativeMethods.PROCESSOR_POWER_INFORMATION));
                            sumCur += info.CurrentMhz;
                            sumMax += info.MaxMhz;
                            sumLim += info.MhzLimit;
                        }
                        telemetry.CurrentMhz = sumCur / count;
                        telemetry.MaxMhz = sumMax / count;
                        telemetry.LimitMhz = sumLim / count;
                    }
                }
                finally
                {
                    Marshal.FreeHGlobal(ptr);
                }
            }
            catch { }

            // 4. Real-time dynamic CPU Frequency via Windows "% Processor Performance" (matches Task Manager)
            try
            {
                if (!_perfCounterInitAttempted)
                {
                    _perfCounterInitAttempted = true;
                    _perfCounter = new PerformanceCounter("Processor Information", "% Processor Performance", "_Total");
                    _perfCounter.NextValue();
                }
                else if (_perfCounter != null)
                {
                    double perfPct = _perfCounter.NextValue();
                    double baseMhz = telemetry.MaxMhz > 0 ? telemetry.MaxMhz : 2100.0;
                    if (perfPct > 1.0 && perfPct < 500.0)
                        telemetry.CurrentMhz = baseMhz * (perfPct / 100.0);
                }
            }
            catch { }

            // 5. Non-blocking 2-Layer Thermal Zone Temperature (every 2s)
            if ((DateTime.Now - _lastTempCheck).TotalSeconds >= 2.0 && Interlocked.Exchange(ref _tempQueryRunning, 1) == 0)
            {
                _lastTempCheck = DateTime.Now;
                ThreadPool.QueueUserWorkItem(delegate
                {
                    try
                    {
                        double? maxTemp = null;
                        try
                        {
                            using (var searcher = new ManagementObjectSearcher(@"root\WMI", "SELECT CurrentTemperature FROM MSAcpi_ThermalZoneTemperature"))
                            {
                                foreach (ManagementObject obj in searcher.Get())
                                {
                                    double dk = Convert.ToDouble(obj["CurrentTemperature"]);
                                    double c = (dk / 10.0) - 273.15;
                                    if (c > 15.0 && c < 115.0)
                                    {
                                        if (!maxTemp.HasValue || c > maxTemp.Value)
                                            maxTemp = c;
                                    }
                                }
                            }
                        }
                        catch { }

                        // Layer 2 Fallback: Win32_PerfFormattedData_Counters_ThermalZoneInformation
                        if (!maxTemp.HasValue)
                        {
                            try
                            {
                                using (var searcher = new ManagementObjectSearcher(@"root\CIMV2", "SELECT Temperature FROM Win32_PerfFormattedData_Counters_ThermalZoneInformation"))
                                {
                                    foreach (ManagementObject obj in searcher.Get())
                                    {
                                        double k = Convert.ToDouble(obj["Temperature"]);
                                        double c = k > 2000 ? (k / 10.0) - 273.15 : k - 273.15;
                                        if (c > 15.0 && c < 115.0)
                                        {
                                            if (!maxTemp.HasValue || c > maxTemp.Value)
                                                maxTemp = c;
                                        }
                                    }
                                }
                            }
                            catch { }
                        }

                        if (maxTemp.HasValue)
                            _cachedTempC = maxTemp.Value;

                        // Layer 3: Real-time Battery Discharge/Charge Rate (mW -> Watts)
                        double? battW = null;
                        string battSrc = null;
                        try
                        {
                            using (var searcher = new ManagementObjectSearcher(@"root\WMI", "SELECT DischargeRate, ChargeRate, Discharging, Charging FROM BatteryStatus"))
                            {
                                foreach (ManagementObject obj in searcher.Get())
                                {
                                    bool discharging = obj["Discharging"] != null && Convert.ToBoolean(obj["Discharging"]);
                                    bool charging = obj["Charging"] != null && Convert.ToBoolean(obj["Charging"]);
                                    double dRate = obj["DischargeRate"] != null ? Convert.ToDouble(obj["DischargeRate"]) : 0;
                                    double cRate = obj["ChargeRate"] != null ? Convert.ToDouble(obj["ChargeRate"]) : 0;
                                    if (discharging && dRate > 0 && dRate < 250000)
                                    {
                                        battW = dRate / 1000.0;
                                        battSrc = "Baterai Live";
                                        break;
                                    }
                                    if (charging && cRate > 0 && cRate < 250000)
                                    {
                                        battW = cRate / 1000.0;
                                        battSrc = "Charging + AC";
                                        break;
                                    }
                                }
                            }
                        }
                        catch { }
                        _cachedBattWatts = battW;
                        _cachedBattSource = battSrc;
                    }
                    catch { }
                    finally
                    {
                        Interlocked.Exchange(ref _tempQueryRunning, 0);
                    }
                });
            }
            telemetry.TempCelsius = _cachedTempC;
            if (_cachedBattWatts.HasValue && _cachedBattWatts.Value > 0.3)
            {
                telemetry.PowerDrawWatts = _cachedBattWatts.Value;
                telemetry.PowerDrawSource = _cachedBattSource ?? "Baterai Live";
            }
            else
            {
                double baseIdle = telemetry.IsOnAc ? 8.5 : 6.5;
                double span = telemetry.IsOnAc ? 24.0 : 16.0;
                telemetry.PowerDrawWatts = baseIdle + span * Math.Pow(Math.Max(0, Math.Min(100, telemetry.LoadPercent)) / 100.0, 0.85);
                telemetry.PowerDrawSource = "Estimasi Load";
            }

            return telemetry;
        }

        private static ulong ToUInt64(NativeMethods.FILETIME ft)
        {
            return ((ulong)ft.dwHighDateTime << 32) | ft.dwLowDateTime;
        }
    }
}
