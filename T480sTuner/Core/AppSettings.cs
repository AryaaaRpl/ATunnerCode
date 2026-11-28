using System;
using System.IO;
using System.Web.Script.Serialization;

namespace T480sTuner.Core
{
    public class AppSettings
    {
        public bool AutoCleanEnabled { get; set; }
        public int AutoCleanIntervalMinutes { get; set; }
        public int AutoCleanThresholdPercent { get; set; }
        public bool SafeAutoCleanSsdMode { get; set; }
        public bool NotifyOnAutoClean { get; set; }
        public bool NotifyOnManualClean { get; set; }
        public bool UseModernToast { get; set; }
        public bool UseTrayBalloon { get; set; }
        public int SelectedMemoryAreas { get; set; }
        public string ExcludedProcessesCsv { get; set; }
        public string ThrottleStopPath { get; set; }
        public bool AutoApplyThrottleStopOnStartup { get; set; }
        public string LastProfile { get; set; }
        public int LastPl1Watts { get; set; }
        public int LastPl2Watts { get; set; }
        public int LastSstMin { get; set; }
        public int LastSstMax { get; set; }
        public int LastTsEpp { get; set; }
        public bool LastSyncMmio { get; set; }
        public bool LastClampPl { get; set; }
        public int ThermalCeilingWatts { get; set; }
        public bool MinimizeToTray { get; set; }

        public AppSettings()
        {
            AutoCleanEnabled = true;
            AutoCleanIntervalMinutes = 5;
            AutoCleanThresholdPercent = 75;
            SafeAutoCleanSsdMode = true;
            NotifyOnAutoClean = true;
            NotifyOnManualClean = true;
            UseModernToast = true;
            UseTrayBalloon = true;
            SelectedMemoryAreas = (int)(
                MemoryArea.WorkingSet |
                MemoryArea.StandbyList |
                MemoryArea.ModifiedPageList |
                MemoryArea.CombinedPageList |
                MemoryArea.SystemFileCache);
            ExcludedProcessesCsv = "Idle,System,Registry,smss,csrss,wininit,services,lsass,svchost,Memory Compression,dwm,ATunnerCode,T480sTuner";
            ThrottleStopPath = "";
            AutoApplyThrottleStopOnStartup = true;
            LastProfile = "BalancedDaily";
            LastPl1Watts = 25;
            LastPl2Watts = 44;
            LastSstMin = 1;
            LastSstMax = 42;
            LastTsEpp = 90;
            LastSyncMmio = true;
            LastClampPl = false;
            ThermalCeilingWatts = 0;
            MinimizeToTray = true;
        }

        private static string SettingsPath
        {
            get
            {
                return Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "ATunnerCode.settings.json");
            }
        }

        public static AppSettings Load()
        {
            try
            {
                string legacyPath = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "T480sTuner.settings.json");
                string pathToRead = File.Exists(SettingsPath) ? SettingsPath : (File.Exists(legacyPath) ? legacyPath : null);
                if (pathToRead != null)
                {
                    string json = File.ReadAllText(pathToRead);
                    var ser = new JavaScriptSerializer();
                    var loaded = ser.Deserialize<AppSettings>(json);
                    if (loaded != null) return loaded;
                }
            }
            catch { }
            return new AppSettings();
        }

        public void Save()
        {
            try
            {
                var ser = new JavaScriptSerializer();
                File.WriteAllText(SettingsPath, ser.Serialize(this));
            }
            catch { }
        }
    }
}
