using System;
using System.Collections.Generic;
using System.Net;
using System.Net.Http;
using System.Web.Script.Serialization;

namespace T480sTuner.Core
{
    public class UpdateCheckResult
    {
        public bool UpdateAvailable { get; set; }
        public string LatestVersion { get; set; }
        public string ReleaseUrl { get; set; }
        public string ReleaseNotes { get; set; }
    }

    public static class UpdateChecker
    {
        public const string CurrentVersion = "2.0.0";
        public const string ReleasesApiUrl = "https://api.github.com/repos/AryaaaRpl/ATunnerCode/releases/latest";
        public const string ReleasesPageUrl = "https://github.com/AryaaaRpl/ATunnerCode/releases";

        public static UpdateCheckResult CheckForUpdate(AppSettings settings)
        {
            var res = new UpdateCheckResult
            {
                UpdateAvailable = false,
                LatestVersion = CurrentVersion,
                ReleaseUrl = ReleasesPageUrl,
                ReleaseNotes = ""
            };

            if (settings == null || !settings.CheckUpdatesOnStartup)
                return res;

            if (!string.IsNullOrEmpty(settings.LastUpdateCheckUtc))
            {
                DateTime lastCheck;
                if (DateTime.TryParse(settings.LastUpdateCheckUtc, out lastCheck))
                {
                    if ((DateTime.UtcNow - lastCheck.ToUniversalTime()).TotalHours < 24)
                        return res;
                }
            }

            try
            {
                ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
                using (var client = new HttpClient())
                {
                    client.Timeout = TimeSpan.FromSeconds(6);
                    client.DefaultRequestHeaders.Add("User-Agent", "ATunnerCode/" + CurrentVersion);
                    HttpResponseMessage resp = client.GetAsync(ReleasesApiUrl).Result;
                    settings.LastUpdateCheckUtc = DateTime.UtcNow.ToString("o");
                    settings.Save();

                    if (!resp.IsSuccessStatusCode)
                        return res;

                    string json = resp.Content.ReadAsStringAsync().Result;
                    var ser = new JavaScriptSerializer();
                    var data = ser.Deserialize<Dictionary<string, object>>(json);
                    if (data == null) return res;

                    string tag = data.ContainsKey("tag_name") ? Convert.ToString(data["tag_name"]).TrimStart('v', 'V') : "";
                    string htmlUrl = data.ContainsKey("html_url") ? Convert.ToString(data["html_url"]) : ReleasesPageUrl;
                    string body = data.ContainsKey("body") ? Convert.ToString(data["body"]) : "";

                    if (!string.IsNullOrEmpty(tag) && IsNewerVersion(tag, CurrentVersion))
                    {
                        res.UpdateAvailable = true;
                        res.LatestVersion = tag;
                        res.ReleaseUrl = string.IsNullOrEmpty(htmlUrl) ? ReleasesPageUrl : htmlUrl;
                        res.ReleaseNotes = body;
                    }
                }
            }
            catch { }

            return res;
        }

        public static bool IsNewerVersion(string latest, string current)
        {
            try
            {
                Version vLatest = new Version(latest.Split('-')[0]);
                Version vCurrent = new Version(current.Split('-')[0]);
                return vLatest > vCurrent;
            }
            catch
            {
                return false;
            }
        }
    }
}
