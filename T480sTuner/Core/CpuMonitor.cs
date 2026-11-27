using System;
using System.Runtime.InteropServices;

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

        public double CurrentGhz { get { return CurrentMhz / 1000.0; } }
        public double MaxGhz { get { return MaxMhz / 1000.0; } }
    }

    public class CpuMonitor
    {
        private ulong _prevIdle;
        private ulong _prevKernel;
        private ulong _prevUser;
        private bool _hasPrev;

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

            return telemetry;
        }

        private static ulong ToUInt64(NativeMethods.FILETIME ft)
        {
            return ((ulong)ft.dwHighDateTime << 32) | ft.dwLowDateTime;
        }
    }
}
