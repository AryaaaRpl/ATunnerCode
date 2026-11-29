using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Web.Script.Serialization;

namespace T480sTuner.Core
{
    public class DailyScreenTime
    {
        public string Date { get; set; }
        public int TotalSeconds { get; set; }
        public int AcSeconds { get; set; }
        public int BatterySeconds { get; set; }
        public Dictionary<string, int> CategorySeconds { get; set; }
        public Dictionary<string, int> AppSeconds { get; set; }

        public DailyScreenTime()
        {
            CategorySeconds = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
            AppSeconds = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        }
    }

    public class ScreenTimeStore
    {
        public List<DailyScreenTime> Days { get; set; }

        public ScreenTimeStore()
        {
            Days = new List<DailyScreenTime>();
        }
    }

    public class AppUsageEntry
    {
        public string ProcessName { get; set; }
        public string Category { get; set; }
        public int Seconds { get; set; }
    }

    public class ScreenTimeEngine
    {
        public const string CatWork = "Work / Coding";
        public const string CatGaming = "Gaming / 3D";
        public const string CatMedia = "Media / Browsing";
        public const string CatIdle = "Idle";
        public const string CatOther = "System / Lainnya";

        private static readonly HashSet<string> WorkApps = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            "code", "devenv", "idea64", "rider64", "pycharm64", "clion64", "webstorm64",
            "sublime_text", "notepad++", "notepad", "winword", "excel", "powerpnt", "onenote",
            "windowsterminal", "cmd", "powershell", "pwsh", "figma", "antigravity", "cursor"
        };

        private static readonly HashSet<string> GamingApps = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            "valorant", "valorant-win64-shipping", "cs2", "dota2", "genshinimpact",
            "minecraft", "javaw", "gta5", "steam", "epicgameslauncher", "robloxplayerbeta",
            "blender", "unity", "unrealeditor", "hl2", "league of legends", "riotclientservices"
        };

        private static readonly HashSet<string> MediaApps = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            "chrome", "msedge", "firefox", "brave", "opera", "vlc", "spotify",
            "zoom", "teams", "ms-teams", "discord", "obs64", "whatsapp", "telegram"
        };

        private readonly string _storePath;
        private readonly object _lock = new object();
        private ScreenTimeStore _store;
        private int _unsavedTicks = 0;

        public string CurrentProcess { get; private set; }
        public string CurrentCategory { get; private set; }

        public ScreenTimeEngine()
        {
            string dir = AppDomain.CurrentDomain.BaseDirectory;
            _storePath = Path.Combine(dir, "ATunnerCode.screentime.json");
            CurrentProcess = "Memantau...";
            CurrentCategory = CatOther;
            Load();
        }

        private void Load()
        {
            lock (_lock)
            {
                try
                {
                    if (File.Exists(_storePath))
                    {
                        string json = File.ReadAllText(_storePath, Encoding.UTF8);
                        var ser = new JavaScriptSerializer();
                        var loaded = ser.Deserialize<ScreenTimeStore>(json);
                        if (loaded != null && loaded.Days != null)
                        {
                            _store = loaded;
                            TrimOldDays();
                            return;
                        }
                    }
                }
                catch { }
                _store = new ScreenTimeStore();
            }
        }

        public void Save()
        {
            lock (_lock)
            {
                try
                {
                    TrimOldDays();
                    var ser = new JavaScriptSerializer();
                    string json = ser.Serialize(_store);
                    File.WriteAllText(_storePath, json, Encoding.UTF8);
                }
                catch { }
            }
        }

        private void TrimOldDays()
        {
            while (_store.Days.Count > 14)
                _store.Days.RemoveAt(0);
        }

        public void Sample(int deltaSeconds, bool isOnAc)
        {
            if (deltaSeconds <= 0) return;

            int idleSeconds = GetIdleSeconds();
            string procName = GetForegroundProcessName();
            string category = idleSeconds >= 180 ? CatIdle : CategorizeProcess(procName);

            CurrentProcess = string.IsNullOrEmpty(procName) ? "System" : procName;
            CurrentCategory = category;

            string todayKey = DateTime.Now.ToString("yyyy-MM-dd");
            lock (_lock)
            {
                DailyScreenTime day = GetOrCreateDay(todayKey);
                day.TotalSeconds += deltaSeconds;
                if (isOnAc) day.AcSeconds += deltaSeconds;
                else day.BatterySeconds += deltaSeconds;

                if (!day.CategorySeconds.ContainsKey(category))
                    day.CategorySeconds[category] = 0;
                day.CategorySeconds[category] += deltaSeconds;

                if (category != CatIdle && !string.IsNullOrEmpty(procName))
                {
                    if (!day.AppSeconds.ContainsKey(procName))
                        day.AppSeconds[procName] = 0;
                    day.AppSeconds[procName] += deltaSeconds;
                }

                _unsavedTicks++;
                if (_unsavedTicks >= 6)
                {
                    _unsavedTicks = 0;
                    Save();
                }
            }
        }

        private DailyScreenTime GetOrCreateDay(string dateKey)
        {
            for (int i = 0; i < _store.Days.Count; i++)
            {
                if (_store.Days[i].Date == dateKey)
                    return _store.Days[i];
            }
            var created = new DailyScreenTime { Date = dateKey };
            _store.Days.Add(created);
            return created;
        }

        public DailyScreenTime GetTodaySnapshot()
        {
            string todayKey = DateTime.Now.ToString("yyyy-MM-dd");
            lock (_lock)
            {
                DailyScreenTime src = null;
                for (int i = 0; i < _store.Days.Count; i++)
                {
                    if (_store.Days[i].Date == todayKey)
                    {
                        src = _store.Days[i];
                        break;
                    }
                }
                var copy = new DailyScreenTime { Date = todayKey };
                if (src != null)
                {
                    copy.TotalSeconds = src.TotalSeconds;
                    copy.AcSeconds = src.AcSeconds;
                    copy.BatterySeconds = src.BatterySeconds;
                    foreach (var kv in src.CategorySeconds) copy.CategorySeconds[kv.Key] = kv.Value;
                    foreach (var kv in src.AppSeconds) copy.AppSeconds[kv.Key] = kv.Value;
                }
                return copy;
            }
        }

        public List<AppUsageEntry> GetTodayTopApps(int maxCount)
        {
            var list = new List<AppUsageEntry>();
            var snap = GetTodaySnapshot();
            foreach (var kv in snap.AppSeconds)
            {
                list.Add(new AppUsageEntry
                {
                    ProcessName = kv.Key,
                    Category = CategorizeProcess(kv.Key),
                    Seconds = kv.Value
                });
            }
            list.Sort(delegate(AppUsageEntry a, AppUsageEntry b) { return b.Seconds.CompareTo(a.Seconds); });
            if (list.Count > maxCount)
                list.RemoveRange(maxCount, list.Count - maxCount);
            return list;
        }

        public string Get7DaySummaryText(out string dominantCategory, out bool mostlyOnBattery)
        {
            dominantCategory = CatWork;
            mostlyOnBattery = false;

            lock (_lock)
            {
                int total = 0;
                int ac = 0;
                int batt = 0;
                var cats = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);

                DateTime cutoff = DateTime.Now.Date.AddDays(-6);
                foreach (var d in _store.Days)
                {
                    DateTime dt;
                    if (!DateTime.TryParse(d.Date, out dt) || dt < cutoff)
                        continue;
                    total += d.TotalSeconds;
                    ac += d.AcSeconds;
                    batt += d.BatterySeconds;
                    foreach (var kv in d.CategorySeconds)
                    {
                        if (!cats.ContainsKey(kv.Key)) cats[kv.Key] = 0;
                        cats[kv.Key] += kv.Value;
                    }
                }

                if (total <= 0)
                    return "Belum ada data 7 hari. Tracker sedang mengumpulkan aktivitas lokal (setiap 5 detik).";

                mostlyOnBattery = batt > ac;
                var sorted = new List<KeyValuePair<string, int>>(cats);
                sorted.Sort(delegate(KeyValuePair<string, int> a, KeyValuePair<string, int> b) { return b.Value.CompareTo(a.Value); });
                if (sorted.Count > 0)
                    dominantCategory = sorted[0].Key;

                var sb = new StringBuilder();
                sb.Append("7 hari terakhir: ");
                int shown = 0;
                foreach (var kv in sorted)
                {
                    int pct = (int)Math.Round(kv.Value * 100.0 / total);
                    if (pct <= 0) continue;
                    if (shown > 0) sb.Append(", ");
                    sb.AppendFormat("{0}% {1}", pct, kv.Key);
                    shown++;
                    if (shown >= 3) break;
                }
                sb.AppendFormat(" • Daya: {0}% AC / {1}% Baterai",
                    (int)Math.Round(ac * 100.0 / total),
                    (int)Math.Round(batt * 100.0 / total));
                return sb.ToString();
            }
        }

        public void ResetToday()
        {
            string todayKey = DateTime.Now.ToString("yyyy-MM-dd");
            lock (_lock)
            {
                for (int i = _store.Days.Count - 1; i >= 0; i--)
                {
                    if (_store.Days[i].Date == todayKey)
                        _store.Days.RemoveAt(i);
                }
                Save();
            }
        }

        public static string CategorizeProcess(string procName)
        {
            if (string.IsNullOrEmpty(procName)) return CatOther;
            if (WorkApps.Contains(procName)) return CatWork;
            if (GamingApps.Contains(procName)) return CatGaming;
            if (MediaApps.Contains(procName)) return CatMedia;
            return CatOther;
        }

        public static string FormatDuration(int totalSeconds)
        {
            if (totalSeconds < 60) return totalSeconds + " dtk";
            int mins = totalSeconds / 60;
            int hrs = mins / 60;
            int remMins = mins % 60;
            if (hrs > 0)
                return string.Format("{0}j {1:00}m", hrs, remMins);
            return string.Format("{0}m", remMins);
        }

        private static int GetIdleSeconds()
        {
            try
            {
                var lii = new NativeMethods.LASTINPUTINFO();
                lii.cbSize = (uint)Marshal.SizeOf(typeof(NativeMethods.LASTINPUTINFO));
                if (NativeMethods.GetLastInputInfo(ref lii))
                {
                    uint idleMs = unchecked((uint)Environment.TickCount - lii.dwTime);
                    return (int)(idleMs / 1000);
                }
            }
            catch { }
            return 0;
        }

        private static string GetForegroundProcessName()
        {
            try
            {
                IntPtr hwnd = NativeMethods.GetForegroundWindow();
                if (hwnd == IntPtr.Zero) return "";
                uint pid;
                NativeMethods.GetWindowThreadProcessId(hwnd, out pid);
                if (pid == 0) return "";
                using (Process p = Process.GetProcessById((int)pid))
                {
                    return p.ProcessName;
                }
            }
            catch { return ""; }
        }
    }
}
