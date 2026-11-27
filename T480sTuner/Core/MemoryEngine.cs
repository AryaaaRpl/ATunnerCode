using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;

namespace T480sTuner.Core
{
    [Flags]
    public enum MemoryArea
    {
        None = 0,
        WorkingSet = 1 << 0,
        StandbyList = 1 << 1,
        StandbyListLowPriority = 1 << 2,
        ModifiedPageList = 1 << 3,
        CombinedPageList = 1 << 4,
        SystemFileCache = 1 << 5,
        ModifiedFileCache = 1 << 6,
        RegistryCache = 1 << 7
    }

    public struct MemorySnapshot
    {
        public ulong TotalBytes;
        public ulong AvailableBytes;
        public ulong UsedBytes;
        public uint LoadPercent;
        public ulong TotalPageFileBytes;
        public ulong AvailablePageFileBytes;

        public double TotalGB { get { return TotalBytes / 1073741824.0; } }
        public double UsedGB { get { return UsedBytes / 1073741824.0; } }
        public double AvailableGB { get { return AvailableBytes / 1073741824.0; } }
    }

    public class MemoryCleanResult
    {
        public MemorySnapshot Before;
        public MemorySnapshot After;
        public List<string> Details = new List<string>();
        public List<string> Errors = new List<string>();
        public TimeSpan Duration;

        public double FreedMB
        {
            get
            {
                long diff = (long)After.AvailableBytes - (long)Before.AvailableBytes;
                return diff / 1048576.0;
            }
        }
    }

    public class MemoryEngine
    {
        private readonly HashSet<string> _excludedProcesses = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            "Idle", "System", "Registry", "smss", "csrss", "wininit", "services",
            "lsass", "svchost", "Memory Compression", "dwm", "ATunnerCode", "T480sTuner"
        };

        public ICollection<string> ExcludedProcesses { get { return _excludedProcesses; } }

        public void SetExcludedProcesses(IEnumerable<string> names)
        {
            _excludedProcesses.Clear();
            foreach (string name in names)
            {
                string trimmed = (name ?? string.Empty).Trim();
                if (!string.IsNullOrEmpty(trimmed))
                    _excludedProcesses.Add(trimmed);
            }
        }

        public static MemorySnapshot GetSnapshot()
        {
            var status = new NativeMethods.MEMORYSTATUSEX();
            NativeMethods.GlobalMemoryStatusEx(status);
            return new MemorySnapshot
            {
                TotalBytes = status.ullTotalPhys,
                AvailableBytes = status.ullAvailPhys,
                UsedBytes = status.ullTotalPhys - status.ullAvailPhys,
                LoadPercent = status.dwMemoryLoad,
                TotalPageFileBytes = status.ullTotalPageFile,
                AvailablePageFileBytes = status.ullAvailPageFile
            };
        }

        public static bool EnablePrivilege(string privilegeName)
        {
            IntPtr tokenHandle = IntPtr.Zero;
            try
            {
                if (!NativeMethods.OpenProcessToken(
                    Process.GetCurrentProcess().Handle,
                    NativeMethods.TOKEN_ADJUST_PRIVILEGES | NativeMethods.TOKEN_QUERY,
                    out tokenHandle))
                {
                    return false;
                }

                NativeMethods.LUID luid;
                if (!NativeMethods.LookupPrivilegeValue(null, privilegeName, out luid))
                    return false;

                var tp = new NativeMethods.TOKEN_PRIVILEGES
                {
                    Count = 1,
                    Luid = luid,
                    Attr = NativeMethods.SE_PRIVILEGE_ENABLED
                };

                bool ok = NativeMethods.AdjustTokenPrivileges(tokenHandle, false, ref tp, 0, IntPtr.Zero, IntPtr.Zero);
                return ok && Marshal.GetLastWin32Error() == 0;
            }
            catch
            {
                return false;
            }
            finally
            {
                if (tokenHandle != IntPtr.Zero)
                    NativeMethods.CloseHandle(tokenHandle);
            }
        }

        public MemoryCleanResult Optimize(MemoryArea areas, Action<int, string> onProgress = null)
        {
            var sw = Stopwatch.StartNew();
            var result = new MemoryCleanResult { Before = GetSnapshot() };

            var steps = new List<KeyValuePair<string, Action>>();
            steps.Add(new KeyValuePair<string, Action>("Mengaktifkan hak akses memori sistem...", delegate
            {
                EnablePrivilege("SeProfileSingleProcessPrivilege");
                EnablePrivilege("SeIncreaseQuotaPrivilege");
                EnablePrivilege("SeDebugPrivilege");
            }));

            if ((areas & MemoryArea.WorkingSet) != 0)
                steps.Add(new KeyValuePair<string, Action>("Memangkas Working Set aplikasi...", delegate { OptimizeWorkingSet(result); }));

            if ((areas & MemoryArea.ModifiedPageList) != 0)
                steps.Add(new KeyValuePair<string, Action>("Membersihkan Modified Page List...", delegate { RunSystemMemoryListCommand(NativeMethods.MemoryFlushModifiedList, "Modified Page List", result); }));

            if ((areas & MemoryArea.StandbyList) != 0)
                steps.Add(new KeyValuePair<string, Action>("Mengosongkan Standby List cache...", delegate { RunSystemMemoryListCommand(NativeMethods.MemoryPurgeStandbyList, "Standby List", result); }));
            else if ((areas & MemoryArea.StandbyListLowPriority) != 0)
                steps.Add(new KeyValuePair<string, Action>("Membersihkan Standby List (Low Priority)...", delegate { RunSystemMemoryListCommand(NativeMethods.MemoryPurgeLowPriorityStandbyList, "Standby List (Low Priority)", result); }));

            if ((areas & MemoryArea.CombinedPageList) != 0)
                steps.Add(new KeyValuePair<string, Action>("Menggabungkan Combined Page List...", delegate { OptimizeCombinedPageList(result); }));

            if ((areas & MemoryArea.SystemFileCache) != 0)
                steps.Add(new KeyValuePair<string, Action>("Membilas System File Cache...", delegate { OptimizeSystemFileCache(result); }));

            if ((areas & MemoryArea.ModifiedFileCache) != 0)
                steps.Add(new KeyValuePair<string, Action>("Membilas Modified File Cache volume...", delegate { OptimizeModifiedFileCache(result); }));

            if ((areas & MemoryArea.RegistryCache) != 0)
                steps.Add(new KeyValuePair<string, Action>("Merapikan Registry Cache...", delegate { OptimizeRegistryCache(result); }));

            int total = steps.Count;
            for (int i = 0; i < total; i++)
            {
                int pct = (int)Math.Round(((i + 0.5) / total) * 100.0);
                if (onProgress != null) onProgress(pct, steps[i].Key);
                steps[i].Value();
                if (onProgress != null)
                    System.Threading.Thread.Sleep(110);
            }

            if (onProgress != null) onProgress(100, "Pembersihan RAM selesai!");
            sw.Stop();
            result.Duration = sw.Elapsed;
            result.After = GetSnapshot();
            return result;
        }

        private void OptimizeWorkingSet(MemoryCleanResult result)
        {
            int cleaned = 0;
            foreach (Process proc in Process.GetProcesses())
            {
                try
                {
                    if (_excludedProcesses.Contains(proc.ProcessName))
                        continue;

                    if (NativeMethods.EmptyWorkingSet(proc.Handle))
                        cleaned++;
                }
                catch { }
                finally
                {
                    proc.Dispose();
                }
            }

            RunSystemMemoryListCommand(NativeMethods.MemoryEmptyWorkingSets, "Working Set (System)", result);
            result.Details.Add(string.Format("Working Set trimmed ({0} processes)", cleaned));
        }

        private static void RunSystemMemoryListCommand(int command, string label, MemoryCleanResult result)
        {
            int size = Marshal.SizeOf(typeof(int));
            IntPtr ptr = Marshal.AllocHGlobal(size);
            try
            {
                Marshal.WriteInt32(ptr, command);
                int status = NativeMethods.NtSetSystemInformation(NativeMethods.SystemMemoryListInformation, ptr, size);
                if (status == 0)
                    result.Details.Add(label + " cleaned");
                else
                    result.Errors.Add(string.Format("{0}: NTSTATUS 0x{1:X8}", label, status));
            }
            catch (Exception ex)
            {
                result.Errors.Add(label + ": " + ex.Message);
            }
            finally
            {
                Marshal.FreeHGlobal(ptr);
            }
        }

        private static void OptimizeCombinedPageList(MemoryCleanResult result)
        {
            int size = Marshal.SizeOf(typeof(NativeMethods.MEMORY_COMBINE_INFORMATION_EX));
            IntPtr ptr = Marshal.AllocHGlobal(size);
            try
            {
                var info = new NativeMethods.MEMORY_COMBINE_INFORMATION_EX();
                Marshal.StructureToPtr(info, ptr, false);
                int status = NativeMethods.NtSetSystemInformation(NativeMethods.SystemCombinePhysicalMemoryInformation, ptr, size);
                if (status == 0)
                {
                    var outInfo = (NativeMethods.MEMORY_COMBINE_INFORMATION_EX)Marshal.PtrToStructure(
                        ptr, typeof(NativeMethods.MEMORY_COMBINE_INFORMATION_EX));
                    result.Details.Add(string.Format("Combined Page List ({0} pages)", outInfo.PagesCombined));
                }
                else
                {
                    result.Errors.Add(string.Format("Combined Page List: NTSTATUS 0x{0:X8}", status));
                }
            }
            catch (Exception ex)
            {
                result.Errors.Add("Combined Page List: " + ex.Message);
            }
            finally
            {
                Marshal.FreeHGlobal(ptr);
            }
        }

        private static void OptimizeSystemFileCache(MemoryCleanResult result)
        {
            try
            {
                if (NativeMethods.SetSystemFileCacheSize((IntPtr)(-1), (IntPtr)(-1), 0))
                    result.Details.Add("System File Cache flushed");

                int size = Marshal.SizeOf(typeof(NativeMethods.SYSTEM_FILECACHE_INFORMATION));
                IntPtr ptr = Marshal.AllocHGlobal(size);
                try
                {
                    var info = new NativeMethods.SYSTEM_FILECACHE_INFORMATION
                    {
                        MinimumWorkingSet = (IntPtr)(-1),
                        MaximumWorkingSet = (IntPtr)(-1)
                    };
                    Marshal.StructureToPtr(info, ptr, false);
                    NativeMethods.NtSetSystemInformation(NativeMethods.SystemFileCacheInformation, ptr, size);
                }
                finally
                {
                    Marshal.FreeHGlobal(ptr);
                }
            }
            catch (Exception ex)
            {
                result.Errors.Add("System File Cache: " + ex.Message);
            }
        }

        private static void OptimizeModifiedFileCache(MemoryCleanResult result)
        {
            int flushed = 0;
            foreach (DriveInfo drive in DriveInfo.GetDrives())
            {
                if (drive.DriveType != DriveType.Fixed || !drive.IsReady)
                    continue;

                string volumePath = "\\\\.\\" + drive.Name.TrimEnd('\\');
                using (var handle = NativeMethods.CreateFile(
                    volumePath,
                    NativeMethods.GENERIC_WRITE,
                    NativeMethods.FILE_SHARE_READ | NativeMethods.FILE_SHARE_WRITE,
                    IntPtr.Zero,
                    NativeMethods.OPEN_EXISTING,
                    0,
                    IntPtr.Zero))
                {
                    if (!handle.IsInvalid && NativeMethods.FlushFileBuffers(handle))
                        flushed++;
                }
            }
            result.Details.Add(string.Format("Modified File Cache flushed ({0} drives)", flushed));
        }

        private static void OptimizeRegistryCache(MemoryCleanResult result)
        {
            try
            {
                int status = NativeMethods.NtSetSystemInformation(
                    NativeMethods.SystemRegistryReconciliationInformation, IntPtr.Zero, 0);
                if (status == 0)
                    result.Details.Add("Registry Cache reconciled");
                else
                    result.Errors.Add(string.Format("Registry Cache: NTSTATUS 0x{0:X8}", status));
            }
            catch (Exception ex)
            {
                result.Errors.Add("Registry Cache: " + ex.Message);
            }
        }
    }
}
