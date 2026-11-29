using System;
using System.Collections;
using System.Collections.Generic;
using System.Net;
using System.Net.Http;
using System.Security.Cryptography;
using System.Text;
using System.Web.Script.Serialization;

namespace T480sTuner.Core
{
    public class AiPresetRecommendation
    {
        public string RecommendedMode { get; set; }
        public int SuggestedPl1Watts { get; set; }
        public int SuggestedPl2Watts { get; set; }
        public int SuggestedEpp { get; set; }
        public int RamAutoCleanThresholdPct { get; set; }
        public string ReasoningId { get; set; }
        public List<string> SafetyNotes { get; set; }
        public bool Success { get; set; }
        public string ErrorMessage { get; set; }

        public AiPresetRecommendation()
        {
            SafetyNotes = new List<string>();
        }
    }

    public static class GeminiAdvisor
    {
        private const string InteractionsEndpoint = "https://generativelanguage.googleapis.com/v1beta/interactions";
        private const string DefaultModel = "gemini-2.5-flash";

        public static string EncryptApiKey(string plainKey)
        {
            if (string.IsNullOrEmpty(plainKey)) return "";
            try
            {
                byte[] bytes = Encoding.UTF8.GetBytes(plainKey.Trim());
                byte[] protectedBytes = ProtectedData.Protect(bytes, null, DataProtectionScope.CurrentUser);
                return Convert.ToBase64String(protectedBytes);
            }
            catch
            {
                return "";
            }
        }

        public static string DecryptApiKey(string encryptedBase64)
        {
            if (string.IsNullOrEmpty(encryptedBase64)) return "";
            try
            {
                byte[] protectedBytes = Convert.FromBase64String(encryptedBase64);
                byte[] plainBytes = ProtectedData.Unprotect(protectedBytes, null, DataProtectionScope.CurrentUser);
                return Encoding.UTF8.GetString(plainBytes);
            }
            catch
            {
                return "";
            }
        }

        public static AiPresetRecommendation RequestRecommendation(
            string apiKey,
            HardwareProfile hw,
            string screenTimeSummary,
            string dominantCategory,
            int ramLoadPct,
            bool isOnAc)
        {
            var result = new AiPresetRecommendation();
            if (string.IsNullOrEmpty(apiKey))
            {
                result.ErrorMessage = "API key Gemini belum diisi. Masukkan API key Anda terlebih dahulu (BYOK).";
                return result;
            }

            try
            {
                ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
            }
            catch { }

            string prompt = string.Format(
                "Anda adalah Hardware Performance Advisor untuk aplikasi Windows ATunnerCode. " +
                "Analisis kondisi laptop berikut dan berikan rekomendasi preset yang aman:\n" +
                "- Model: {0} | Platform: {1}\n" +
                "- CPU: {2} ({3}C/{4}T, Max {5:0.0} GHz, Baseline TDP {6}W)\n" +
                "- RAM: {7:0.0} GB (Terpakai saat ini: {8}%)\n" +
                "- Daya saat ini: {9}\n" +
                "- Ringkasan Screen Time 7 Hari: {10} (Dominan: {11})\n\n" +
                "Pilih recommended_mode dari salah satu: BatteryEco, BalancedDaily, PerformanceGaming, OverclockSustained. " +
                "Berikan suggested_pl1_watts, suggested_pl2_watts, suggested_epp (0-255), ram_auto_clean_threshold_pct (60-90), " +
                "reasoning_id (penjelasan singkat bahasa Indonesia), dan safety_notes.",
                hw != null ? hw.Model : "Laptop",
                hw != null ? hw.PlatformClass : "Generic",
                hw != null ? hw.CpuName : "CPU",
                hw != null ? hw.PhysicalCores : 4,
                hw != null ? hw.LogicalProcessors : 8,
                hw != null ? hw.MaxTurboGhz : 4.0,
                hw != null ? hw.BaselineTdpWatts : 15,
                hw != null ? hw.TotalRamGb : 8.0,
                ramLoadPct,
                isOnAc ? "Charger (AC)" : "Baterai (DC)",
                screenTimeSummary,
                dominantCategory);

            var payload = new Dictionary<string, object>
            {
                { "model", DefaultModel },
                { "input", prompt },
                {
                    "response_format", new Dictionary<string, object>
                    {
                        { "type", "text" },
                        { "mime_type", "application/json" },
                        {
                            "schema", new Dictionary<string, object>
                            {
                                { "type", "object" },
                                {
                                    "properties", new Dictionary<string, object>
                                    {
                                        { "recommended_mode", new Dictionary<string, object> { { "type", "string" } } },
                                        { "suggested_pl1_watts", new Dictionary<string, object> { { "type", "integer" } } },
                                        { "suggested_pl2_watts", new Dictionary<string, object> { { "type", "integer" } } },
                                        { "suggested_epp", new Dictionary<string, object> { { "type", "integer" } } },
                                        { "ram_auto_clean_threshold_pct", new Dictionary<string, object> { { "type", "integer" } } },
                                        { "reasoning_id", new Dictionary<string, object> { { "type", "string" } } },
                                        {
                                            "safety_notes", new Dictionary<string, object>
                                            {
                                                { "type", "array" },
                                                { "items", new Dictionary<string, object> { { "type", "string" } } }
                                            }
                                        }
                                    }
                                },
                                {
                                    "required", new string[]
                                    {
                                        "recommended_mode", "suggested_pl1_watts", "suggested_pl2_watts",
                                        "suggested_epp", "ram_auto_clean_threshold_pct", "reasoning_id", "safety_notes"
                                    }
                                }
                            }
                        }
                    }
                }
            };

            var ser = new JavaScriptSerializer();
            string bodyJson = ser.Serialize(payload);

            try
            {
                using (var client = new HttpClient())
                {
                    client.Timeout = TimeSpan.FromSeconds(25);
                    client.DefaultRequestHeaders.Add("x-goog-api-key", apiKey.Trim());
                    var content = new StringContent(bodyJson, Encoding.UTF8, "application/json");
                    HttpResponseMessage resp = client.PostAsync(InteractionsEndpoint, content).Result;
                    string respBody = resp.Content.ReadAsStringAsync().Result;

                    if (!resp.IsSuccessStatusCode)
                    {
                        var fallback = TryGenerateContentFallback(client, apiKey, prompt, hw);
                        if (fallback.Success) return fallback;
                        result.ErrorMessage = string.Format("Gemini API HTTP {0}: {1}", (int)resp.StatusCode, Truncate(respBody, 180));
                        return result;
                    }

                    var parsed = ParseAndClampResponse(respBody, hw);
                    if (parsed.Success) return parsed;

                    var fb2 = TryGenerateContentFallback(client, apiKey, prompt, hw);
                    if (fb2.Success) return fb2;
                    return parsed;
                }
            }
            catch (Exception ex)
            {
                result.ErrorMessage = "Gagal menghubungi Gemini API: " + ex.Message;
                return result;
            }
        }

        private static AiPresetRecommendation ParseAndClampResponse(string respBody, HardwareProfile hw)
        {
            var result = new AiPresetRecommendation();
            try
            {
                var ser = new JavaScriptSerializer();
                var root = ser.Deserialize<Dictionary<string, object>>(respBody);
                string jsonText = ExtractTextFromInteraction(root);
                if (string.IsNullOrEmpty(jsonText))
                {
                    result.ErrorMessage = "Respons Gemini tidak berisi teks JSON yang valid. Raw: " + Truncate(respBody, 160);
                    return result;
                }

                var parsed = ser.Deserialize<Dictionary<string, object>>(jsonText);
                result.RecommendedMode = NormalizeMode(GetString(parsed, "recommended_mode"));
                result.SuggestedPl1Watts = GetInt(parsed, "suggested_pl1_watts", 25);
                result.SuggestedPl2Watts = GetInt(parsed, "suggested_pl2_watts", 44);
                result.SuggestedEpp = GetInt(parsed, "suggested_epp", 90);
                result.RamAutoCleanThresholdPct = GetInt(parsed, "ram_auto_clean_threshold_pct", 75);
                result.ReasoningId = GetString(parsed, "reasoning_id");

                if (parsed.ContainsKey("safety_notes") && parsed["safety_notes"] is IList)
                {
                    foreach (object n in (IList)parsed["safety_notes"])
                    {
                        string s = Convert.ToString(n);
                        if (!string.IsNullOrEmpty(s))
                            result.SafetyNotes.Add(s);
                    }
                }

                ClampToSafeBounds(hw, result);
                result.Success = true;
                return result;
            }
            catch (Exception ex)
            {
                result.ErrorMessage = "Gagal mem-parsing JSON rekomendasi: " + ex.Message;
                return result;
            }
        }

        public static void ClampToSafeBounds(HardwareProfile hw, AiPresetRecommendation rec)
        {
            int baseTdp = hw != null ? Math.Max(10, hw.BaselineTdpWatts) : 15;
            int maxSafePl1 = Math.Min(65, (int)Math.Round(baseTdp * 2.8));
            int maxSafePl2 = Math.Min(90, (int)Math.Round(baseTdp * 3.5));

            rec.SuggestedPl1Watts = ClampInt(rec.SuggestedPl1Watts, 10, maxSafePl1);
            rec.SuggestedPl2Watts = ClampInt(rec.SuggestedPl2Watts, rec.SuggestedPl1Watts, maxSafePl2);
            rec.SuggestedEpp = ClampInt(rec.SuggestedEpp, 0, 255);
            rec.RamAutoCleanThresholdPct = ClampInt(rec.RamAutoCleanThresholdPct, 60, 90);
        }

        private static AiPresetRecommendation TryGenerateContentFallback(HttpClient client, string apiKey, string prompt, HardwareProfile hw)
        {
            var res = new AiPresetRecommendation();
            try
            {
                string url = "https://generativelanguage.googleapis.com/v1beta/models/" + DefaultModel + ":generateContent";
                var payload = new Dictionary<string, object>
                {
                    {
                        "contents", new object[]
                        {
                            new Dictionary<string, object>
                            {
                                { "parts", new object[] { new Dictionary<string, object> { { "text", prompt } } } }
                            }
                        }
                    },
                    {
                        "generationConfig", new Dictionary<string, object>
                        {
                            { "responseMimeType", "application/json" }
                        }
                    }
                };
                var ser = new JavaScriptSerializer();
                var content = new StringContent(ser.Serialize(payload), Encoding.UTF8, "application/json");
                HttpResponseMessage resp = client.PostAsync(url, content).Result;
                string body = resp.Content.ReadAsStringAsync().Result;
                if (!resp.IsSuccessStatusCode)
                {
                    res.ErrorMessage = string.Format("Fallback HTTP {0}: {1}", (int)resp.StatusCode, Truncate(body, 160));
                    return res;
                }
                return ParseAndClampResponse(body, hw);
            }
            catch (Exception ex)
            {
                res.ErrorMessage = ex.Message;
                return res;
            }
        }

        private static string ExtractTextFromInteraction(Dictionary<string, object> root)
        {
            if (root == null) return "";
            string found = FindJsonTextRecursive(root);
            if (string.IsNullOrEmpty(found)) return "";
            found = found.Trim();
            if (found.StartsWith("```"))
            {
                int firstNl = found.IndexOf('\n');
                if (firstNl >= 0) found = found.Substring(firstNl + 1);
                if (found.EndsWith("```")) found = found.Substring(0, found.Length - 3);
                found = found.Trim();
            }
            return found;
        }

        private static string FindJsonTextRecursive(object node)
        {
            if (node == null) return "";
            if (node is string)
            {
                string s = ((string)node).Trim();
                if (s.IndexOf("recommended_mode", StringComparison.OrdinalIgnoreCase) >= 0 && s.IndexOf("{") >= 0)
                    return s;
                return "";
            }
            var dict = node as Dictionary<string, object>;
            if (dict != null)
            {
                if (dict.ContainsKey("text") && dict["text"] is string)
                {
                    string t = ((string)dict["text"]).Trim();
                    if (t.IndexOf("recommended_mode", StringComparison.OrdinalIgnoreCase) >= 0)
                        return t;
                }
                foreach (var kv in dict)
                {
                    string sub = FindJsonTextRecursive(kv.Value);
                    if (!string.IsNullOrEmpty(sub)) return sub;
                }
                return "";
            }
            var list = node as IList;
            if (list != null)
            {
                for (int i = list.Count - 1; i >= 0; i--)
                {
                    string sub = FindJsonTextRecursive(list[i]);
                    if (!string.IsNullOrEmpty(sub)) return sub;
                }
            }
            return "";
        }

        public static T480sProfile ParseProfileEnum(string modeName)
        {
            string norm = NormalizeMode(modeName);
            if (norm == "BatteryEco") return T480sProfile.BatteryEco;
            if (norm == "PerformanceGaming") return T480sProfile.PerformanceGaming;
            if (norm == "OverclockSustained") return T480sProfile.OverclockSustained;
            return T480sProfile.BalancedDaily;
        }

        private static string NormalizeMode(string mode)
        {
            if (string.IsNullOrEmpty(mode)) return "BalancedDaily";
            if (mode.IndexOf("Eco", StringComparison.OrdinalIgnoreCase) >= 0 ||
                mode.IndexOf("Battery", StringComparison.OrdinalIgnoreCase) >= 0)
                return "BatteryEco";
            if (mode.IndexOf("Overclock", StringComparison.OrdinalIgnoreCase) >= 0)
                return "OverclockSustained";
            if (mode.IndexOf("Perf", StringComparison.OrdinalIgnoreCase) >= 0 ||
                mode.IndexOf("Gaming", StringComparison.OrdinalIgnoreCase) >= 0)
                return "PerformanceGaming";
            return "BalancedDaily";
        }

        private static string GetString(Dictionary<string, object> d, string key)
        {
            return d != null && d.ContainsKey(key) && d[key] != null ? Convert.ToString(d[key]) : "";
        }

        private static int GetInt(Dictionary<string, object> d, string key, int fallback)
        {
            if (d == null || !d.ContainsKey(key) || d[key] == null) return fallback;
            int v;
            return int.TryParse(Convert.ToString(d[key]), out v) ? v : fallback;
        }

        private static int ClampInt(int val, int min, int max)
        {
            if (val < min) return min;
            if (val > max) return max;
            return val;
        }

        private static string Truncate(string s, int max)
        {
            if (string.IsNullOrEmpty(s)) return "";
            return s.Length <= max ? s : s.Substring(0, max) + "...";
        }
    }
}
