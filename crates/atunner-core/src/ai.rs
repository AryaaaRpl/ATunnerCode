use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::{AppError, Result};
use crate::hardware::HardwareProfile;
use crate::power::PowerProfile;
use crate::security::validate_allowlisted_https_url;

pub const GEMINI_INTERACTIONS_ENDPOINT: &str =
    "https://generativelanguage.googleapis.com/v1beta/interactions";
pub const GEMINI_DEFAULT_MODEL: &str = "gemini-2.5-flash";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiPresetRecommendation {
    pub recommended_mode: String,
    pub suggested_pl1_watts: u32,
    pub suggested_pl2_watts: u32,
    pub suggested_epp: u32,
    pub ram_auto_clean_threshold_pct: u32,
    pub reasoning_id: String,
    pub safety_notes: Vec<String>,
}

impl AiPresetRecommendation {
    pub fn parsed_profile(&self) -> PowerProfile {
        PowerProfile::parse_loose(&self.recommended_mode)
    }
}

/// Enforces hardware safety bounds on AI recommendations before displaying or applying.
pub fn clamp_to_safe_bounds(hw: &HardwareProfile, rec: &mut AiPresetRecommendation) {
    let base_tdp = hw.baseline_tdp_watts.max(10);
    let max_safe_pl1 = ((f64::from(base_tdp) * 2.8).round() as u32).min(65);
    let max_safe_pl2 = ((f64::from(base_tdp) * 3.5).round() as u32).min(90);

    rec.recommended_mode = PowerProfile::parse_loose(&rec.recommended_mode)
        .key()
        .to_string();
    rec.suggested_pl1_watts = rec.suggested_pl1_watts.clamp(10, max_safe_pl1);
    rec.suggested_pl2_watts = rec
        .suggested_pl2_watts
        .clamp(rec.suggested_pl1_watts, max_safe_pl2);
    rec.suggested_epp = rec.suggested_epp.min(255);
    rec.ram_auto_clean_threshold_pct = rec.ram_auto_clean_threshold_pct.clamp(60, 90);
}

pub struct GeminiAdvisor {
    http: reqwest::Client,
}

impl GeminiAdvisor {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub async fn request_recommendation(
        &self,
        api_key: &str,
        hw: &HardwareProfile,
        screen_time_summary: &str,
        dominant_category: &str,
        ram_load_pct: u32,
        is_on_ac: bool,
    ) -> Result<AiPresetRecommendation> {
        let key = api_key.trim();
        if key.is_empty() {
            return Err(AppError::Ai(
                "API key Gemini belum diisi. Masukkan API key Anda terlebih dahulu (BYOK).".into(),
            ));
        }

        let prompt = format!(
            "Anda adalah Hardware Performance Advisor untuk aplikasi Windows ATunnerCode. \
             Analisis kondisi laptop berikut dan berikan rekomendasi preset yang aman:\n\
             - Model: {model} | Platform: {platform}\n\
             - CPU: {cpu} ({cores}C/{threads}T, Max {turbo:.1} GHz, Baseline TDP {tdp}W)\n\
             - RAM: {ram:.1} GB (Terpakai saat ini: {ram_pct}%)\n\
             - Daya saat ini: {power_src}\n\
             - Ringkasan Screen Time 7 Hari: {st_summary} (Dominan: {dominant})\n\n\
             Pilih recommended_mode dari salah satu: BatteryEco, BalancedDaily, PerformanceGaming, OverclockSustained. \
             Berikan suggested_pl1_watts, suggested_pl2_watts, suggested_epp (0-255), ram_auto_clean_threshold_pct (60-90), \
             reasoning_id (penjelasan singkat bahasa Indonesia), dan safety_notes.",
            model = hw.model,
            platform = hw.platform_class,
            cpu = hw.cpu_name,
            cores = hw.physical_cores,
            threads = hw.logical_processors,
            turbo = hw.max_turbo_ghz(),
            tdp = hw.baseline_tdp_watts,
            ram = hw.total_ram_gb,
            ram_pct = ram_load_pct,
            power_src = if is_on_ac {
                "Charger (AC)"
            } else {
                "Baterai (DC)"
            },
            st_summary = screen_time_summary,
            dominant = dominant_category
        );

        let payload = json!({
            "model": GEMINI_DEFAULT_MODEL,
            "input": prompt,
            "response_format": {
                "type": "text",
                "mime_type": "application/json",
                "schema": {
                    "type": "object",
                    "properties": {
                        "recommended_mode": { "type": "string" },
                        "suggested_pl1_watts": { "type": "integer" },
                        "suggested_pl2_watts": { "type": "integer" },
                        "suggested_epp": { "type": "integer" },
                        "ram_auto_clean_threshold_pct": { "type": "integer" },
                        "reasoning_id": { "type": "string" },
                        "safety_notes": {
                            "type": "array",
                            "items": { "type": "string" }
                        }
                    },
                    "required": [
                        "recommended_mode",
                        "suggested_pl1_watts",
                        "suggested_pl2_watts",
                        "suggested_epp",
                        "ram_auto_clean_threshold_pct",
                        "reasoning_id",
                        "safety_notes"
                    ]
                }
            }
        });

        let url = validate_allowlisted_https_url(GEMINI_INTERACTIONS_ENDPOINT)?;
        let resp = self
            .http
            .post(url)
            .header("x-goog-api-key", key)
            .json(&payload)
            .send()
            .await?;

        let status = resp.status();
        let body = resp.text().await?;
        if status.is_success() {
            if let Ok(rec) = parse_and_clamp_response(&body, hw) {
                return Ok(rec);
            }
        }

        // Fallback to standard `:generateContent` endpoint
        match self.request_generate_content_fallback(key, &prompt, hw).await {
            Ok(rec) => Ok(rec),
            Err(fallback_err) => Err(AppError::Ai(format!(
                "Gemini API HTTP {} (fallback failed: {})",
                status.as_u16(),
                fallback_err
            ))),
        }
    }

    async fn request_generate_content_fallback(
        &self,
        key: &str,
        prompt: &str,
        hw: &HardwareProfile,
    ) -> Result<AiPresetRecommendation> {
        let raw_url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent",
            GEMINI_DEFAULT_MODEL
        );
        let url = validate_allowlisted_https_url(&raw_url)?;
        let payload = json!({
            "contents": [{ "parts": [{ "text": prompt }] }],
            "generationConfig": { "responseMimeType": "application/json" }
        });

        let resp = self
            .http
            .post(url)
            .header("x-goog-api-key", key)
            .json(&payload)
            .send()
            .await?;
        let status = resp.status();
        let body = resp.text().await?;
        if !status.is_success() {
            return Err(AppError::Ai(format!(
                "Fallback HTTP {}: {}",
                status.as_u16(),
                truncate(&body, 160)
            )));
        }
        parse_and_clamp_response(&body, hw)
    }
}

pub fn parse_and_clamp_response(resp_body: &str, hw: &HardwareProfile) -> Result<AiPresetRecommendation> {
    let root: Value = serde_json::from_str(resp_body)?;
    let json_text = extract_json_text(&root).ok_or_else(|| {
        AppError::Ai(format!(
            "Respons Gemini tidak berisi teks JSON yang valid. Raw: {}",
            truncate(resp_body, 160)
        ))
    })?;

    let parsed: Value = serde_json::from_str(&json_text)?;
    let obj = parsed
        .as_object()
        .ok_or_else(|| AppError::Ai("JSON rekomendasi bukan object".into()))?;

    let safety_notes = obj
        .get("safety_notes")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|item| item.as_str().map(String::from))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let mut rec = AiPresetRecommendation {
        recommended_mode: obj
            .get("recommended_mode")
            .and_then(|v| v.as_str())
            .unwrap_or("BalancedDaily")
            .to_string(),
        suggested_pl1_watts: json_to_u32(obj.get("suggested_pl1_watts"), 25),
        suggested_pl2_watts: json_to_u32(obj.get("suggested_pl2_watts"), 44),
        suggested_epp: json_to_u32(obj.get("suggested_epp"), 90),
        ram_auto_clean_threshold_pct: json_to_u32(obj.get("ram_auto_clean_threshold_pct"), 75),
        reasoning_id: obj
            .get("reasoning_id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        safety_notes,
    };

    clamp_to_safe_bounds(hw, &mut rec);
    Ok(rec)
}

fn json_to_u32(val: Option<&Value>, fallback: u32) -> u32 {
    match val {
        Some(Value::Number(n)) => n
            .as_u64()
            .map(|u| u.min(u32::MAX as u64) as u32)
            .or_else(|| n.as_f64().map(|f| f.max(0.0).round() as u32))
            .unwrap_or(fallback),
        Some(Value::String(s)) => s.trim().parse::<u32>().unwrap_or(fallback),
        _ => fallback,
    }
}

fn extract_json_text(root: &Value) -> Option<String> {
    let found = find_json_text_recursive(root)?;
    let mut s = found.trim().to_string();
    if s.starts_with("```") {
        if let Some(nl) = s.find('\n') {
            s = s[nl + 1..].to_string();
        }
        if let Some(stripped) = s.strip_suffix("```") {
            s = stripped.to_string();
        }
        s = s.trim().to_string();
    }
    Some(s)
}

fn find_json_text_recursive(node: &Value) -> Option<String> {
    match node {
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.to_ascii_lowercase().contains("recommended_mode") && trimmed.contains('{') {
                Some(trimmed.to_string())
            } else {
                None
            }
        }
        Value::Object(map) => {
            if let Some(Value::String(t)) = map.get("text") {
                if t.to_ascii_lowercase().contains("recommended_mode") {
                    return Some(t.trim().to_string());
                }
            }
            for v in map.values() {
                if let Some(sub) = find_json_text_recursive(v) {
                    return Some(sub);
                }
            }
            None
        }
        Value::Array(arr) => {
            for v in arr.iter().rev() {
                if let Some(sub) = find_json_text_recursive(v) {
                    return Some(sub);
                }
            }
            None
        }
        _ => None,
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max).collect();
        format!("{}...", cut)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fenced_json_and_clamps_excessive_values() {
        let hw = HardwareProfile {
            baseline_tdp_watts: 15,
            ..Default::default()
        };
        let raw = r#"{
            "candidates": [{
                "content": {
                    "parts": [{
                        "text": "```json\n{\"recommended_mode\":\"Gaming\",\"suggested_pl1_watts\":200,\"suggested_pl2_watts\":300,\"suggested_epp\":999,\"ram_auto_clean_threshold_pct\":20,\"reasoning_id\":\"Optimal gaming\",\"safety_notes\":[\"Pantau suhu\"]}\n```"
                    }]
                }
            }]
        }"#;

        let rec = parse_and_clamp_response(raw, &hw).unwrap();
        assert_eq!(rec.recommended_mode, "PerformanceGaming");
        assert_eq!(rec.suggested_pl1_watts, 42); // 15 * 2.8 = 42
        assert_eq!(rec.suggested_pl2_watts, 53); // 15 * 3.5 = 52.5 -> 53
        assert_eq!(rec.suggested_epp, 255);
        assert_eq!(rec.ram_auto_clean_threshold_pct, 60);
    }
}
