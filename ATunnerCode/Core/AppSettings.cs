using System;
using System.Collections.Generic;
using System.IO;
using System.Web.Script.Serialization;

namespace T480sTuner.Core
{
    public class PresetOverride
    {
        public int Pl1Watts { get; set; }
        public int Pl2Watts { get; set; }
        public int SstMin { get; set; }
        public int SstMax { get; set; }
        public int TsEpp { get; set; }
        public int WinEpp { get; set; }
    }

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
        public string LastAcProfile { get; set; }
        public bool AutoSwitchOnBattery { get; set; }
        public int LastPl1Watts { get; set; }
        public int LastPl2Watts { get; set; }
        public int LastSstMin { get; set; }
        public int LastSstMax { get; set; }
        public int LastTsEpp { get; set; }
        public bool LastSyncMmio { get; set; }
        public bool LastClampPl { get; set; }
        public int ThermalCeilingWatts { get; set; }
        public bool BatteryCareAlertEnabled { get; set; }
        public int BatteryCareStartPct { get; set; }
        public int BatteryCareStopPct { get; set; }
        public bool ScreenTimeEnabled { get; set; }
        public string EncryptedGeminiApiKey { get; set; }
        public bool CheckUpdatesOnStartup { get; set; }
        public string LastUpdateCheckUtc { get; set; }
        public bool HasCompletedTour { get; set; }
        public Dictionary<string, PresetOverride> CustomPresets { get; set; }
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
            UseTrayBalloon = false;
            BatteryCareAlertEnabled = true;
            BatteryCareStartPct = 25;
            BatteryCareStopPct = 80;
            ScreenTimeEnabled = true;
            EncryptedGeminiApiKey = "";
            CheckUpdatesOnStartup = true;
            LastUpdateCheckUtc = "";
            HasCompletedTour = false;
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
            LastAcProfile = "BalancedDaily";
            AutoSwitchOnBattery = true;
            LastPl1Watts = 25;
            LastPl2Watts = 44;
            LastSstMin = 1;
            LastSstMax = 42;
            LastTsEpp = 90;
            LastSyncMmio = true;
            LastClampPl = false;
            ThermalCeilingWatts = 0;
            CustomPresets = new Dictionary<string, PresetOverride>(StringComparer.OrdinalIgnoreCase);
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
                    if (loaded != null)
                    {
                        if (loaded.CustomPresets == null)
                            loaded.CustomPresets = new Dictionary<string, PresetOverride>(StringComparer.OrdinalIgnoreCase);
                        return loaded;
                    }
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
