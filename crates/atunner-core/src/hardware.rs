use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CpuVendor {
    Intel,
    Amd,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RyzenSkuClass {
    RyzenU,
    RyzenHS,
    RyzenH,
    RyzenHX,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RyzenSkuBounds {
    pub stapm: (u32, u32),
    pub slow: (u32, u32),
    pub fast: (u32, u32),
    pub tctl: (u32, u32),
    pub default_tctl_c: u32,
}

impl RyzenSkuClass {
    pub fn safe_bounds(self) -> RyzenSkuBounds {
        match self {
            Self::RyzenU => RyzenSkuBounds {
                stapm: (10, 30),
                slow: (12, 35),
                fast: (15, 45),
                tctl: (70, 95),
                default_tctl_c: 85,
            },
            Self::RyzenHS => RyzenSkuBounds {
                stapm: (15, 54),
                slow: (20, 65),
                fast: (25, 80),
                tctl: (75, 95),
                default_tctl_c: 90,
            },
            Self::RyzenH | Self::RyzenHX => RyzenSkuBounds {
                stapm: (20, 75),
                slow: (25, 90),
                fast: (30, 115),
                tctl: (75, 98),
                default_tctl_c: 92,
            },
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::RyzenU => "Ryzen U (15W Class)",
            Self::RyzenHS => "Ryzen HS (35W Class)",
            Self::RyzenH => "Ryzen H (45W+ Class)",
            Self::RyzenHX => "Ryzen HX (45W+ Class)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareProfile {
    pub manufacturer: String,
    pub model: String,
    pub bios_version: String,
    pub cpu_name: String,
    pub physical_cores: u32,
    pub logical_processors: u32,
    pub max_clock_mhz: u32,
    pub gpu_summary: String,
    pub total_ram_gb: f64,
    pub ram_speed_mhz: u32,
    pub os_version: String,
    pub platform_class: String,
    pub cpu_vendor: CpuVendor,
    pub ryzen_sku: Option<RyzenSkuClass>,
    pub baseline_tdp_watts: u32,
    pub max_turbo_multiplier: u32,
}

impl Default for HardwareProfile {
    fn default() -> Self {
        Self {
            manufacturer: "Custom".into(),
            model: "Windows PC".into(),
            bios_version: String::new(),
            cpu_name: "Unknown CPU".into(),
            physical_cores: 4,
            logical_processors: 8,
            max_clock_mhz: 2100,
            gpu_summary: "Integrated Graphics".into(),
            total_ram_gb: 8.0,
            ram_speed_mhz: 0,
            os_version: "Windows".into(),
            platform_class: "Generic Windows PC".into(),
            cpu_vendor: CpuVendor::Unknown,
            ryzen_sku: None,
            baseline_tdp_watts: 15,
            max_turbo_multiplier: 42,
        }
    }
}

/// Replaces generic BIOS placeholder strings (common on custom PCs & unbranded laptops)
/// with a clean fallback label.
pub fn sanitize_oem_name(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    let is_placeholder = matches!(
        lower.as_str(),
        "to be filled by o.e.m."
            | "to be filled by oem"
            | "default string"
            | "system product name"
            | "system manufacturer"
            | "not specified"
            | "not applicable"
            | "o.e.m."
            | "oem"
            | "none"
            | "n/a"
            | "unknown"
            | "standard"
            | "chassis manufacture"
            | "valid"
    ) || lower.contains("to be filled by");

    if is_placeholder {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HardwareTier {
    /// Older/low-resource laptops (e.g. Intel Gen 2–6, Pentium/Celeron, <=2C, <=6.5 GB RAM, or legacy iGPU).
    LegacyPotato,
    /// Everyday entry laptops (<=4C and <=8.5 GB RAM).
    EntryDaily,
    /// Modern systems with comfortable headroom.
    Modern,
}

impl HardwareTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::LegacyPotato => "Legacy Mode",
            Self::EntryDaily => "Entry Daily",
            Self::Modern => "Modern PC",
        }
    }

    pub fn prefers_lite_ui(self) -> bool {
        matches!(self, Self::LegacyPotato)
    }
}

/// Extracts the Intel Core generation (2..=14+) from common Windows CPU strings,
/// e.g. `"Intel(R) Core(TM) i5-4200U CPU"` -> `Some(4)`, `"i3-2350M"` -> `Some(2)`.
pub fn intel_cpu_generation(cpu_name: &str) -> Option<u32> {
    let lower = cpu_name.to_ascii_lowercase();
    for prefix in ["i3-", "i5-", "i7-", "i9-"] {
        if let Some(pos) = lower.find(prefix) {
            let digits: String = lower[pos + prefix.len()..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if digits.len() == 4 {
                return digits[..1].parse::<u32>().ok();
            }
            if digits.len() >= 5 {
                return digits[..2].parse::<u32>().ok();
            }
        }
    }
    None
}

/// Returns true for older Intel HD integrated GPUs that benefit from disabling heavy shaders/effects.
pub fn is_legacy_igpu(gpu_summary: &str) -> bool {
    let lower = gpu_summary.to_ascii_lowercase();
    [
        "hd graphics 2000",
        "hd graphics 2500",
        "hd graphics 3000",
        "hd graphics 4000",
        "hd graphics 4200",
        "hd graphics 4400",
        "hd graphics 4600",
        "hd graphics 5000",
        "hd graphics 510",
        "hd graphics 515",
        "hd graphics 520",
        "hd graphics 530",
        "hd graphics 5500",
        "hd graphics 5600",
        "hd 3000",
        "hd 4000",
        "hd 4400",
        "hd 520",
        "hd 5500",
    ]
    .iter()
    .any(|p| lower.contains(p))
}

impl HardwareProfile {
    pub fn max_turbo_ghz(&self) -> f64 {
        f64::from(self.max_turbo_multiplier) / 10.0
    }

    pub fn base_clock_ghz(&self) -> f64 {
        let mhz = if self.max_clock_mhz > 0 {
            self.max_clock_mhz
        } else {
            2100
        };
        f64::from(mhz) / 1000.0
    }

    pub fn is_intel(&self) -> bool {
        self.cpu_vendor == CpuVendor::Intel
    }

    pub fn is_amd(&self) -> bool {
        self.cpu_vendor == CpuVendor::Amd
    }

    /// Classifies the device into LegacyPotato, EntryDaily, or Modern for safe default tuning.
    pub fn tier(&self) -> HardwareTier {
        let lower_cpu = self.cpu_name.to_ascii_lowercase();
        let is_low_end_family =
            lower_cpu.contains("pentium") || lower_cpu.contains("celeron") || lower_cpu.contains("atom");
        let is_intel_gen_2_to_6 = intel_cpu_generation(&self.cpu_name).is_some_and(|g| (2..=6).contains(&g));
        let legacy_gpu = is_legacy_igpu(&self.gpu_summary);

        if is_intel_gen_2_to_6
            || is_low_end_family
            || legacy_gpu
            || self.physical_cores <= 2
            || (self.total_ram_gb > 0.0 && self.total_ram_gb <= 6.5)
        {
            HardwareTier::LegacyPotato
        } else if self.physical_cores <= 4 && self.total_ram_gb <= 8.5 {
            HardwareTier::EntryDaily
        } else {
            HardwareTier::Modern
        }
    }

    /// Human-readable tier badge text, e.g. `"Legacy Mode • Intel Gen 5"`.
    pub fn tier_summary(&self) -> String {
        let tier = self.tier();
        if let Some(gen) = intel_cpu_generation(&self.cpu_name) {
            format!("{} • Intel Gen {gen}", tier.label())
        } else {
            tier.label().to_string()
        }
    }
}

/// Checks if `text` contains a token ending with `digits(min_d..=max_d)` + one of `suffixes`
/// (case-insensitive, word-bounded on the right).
fn has_digit_suffix(text: &str, min_digits: usize, max_digits: usize, suffixes: &[&str]) -> bool {
    let upper = text.to_ascii_uppercase();
    let bytes = upper.as_bytes();
    for suffix in suffixes {
        let suf = suffix.as_bytes();
        let mut search_from = 0;
        while let Some(pos) = upper[search_from..].find(suffix) {
            let idx = search_from + pos;
            let end = idx + suf.len();
            let right_boundary = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
            if right_boundary {
                let mut d = 0;
                let mut cur = idx;
                while cur > 0 && bytes[cur - 1].is_ascii_digit() {
                    d += 1;
                    cur -= 1;
                }
                if (min_digits..=max_digits).contains(&d) {
                    return true;
                }
            }
            search_from = idx + 1;
        }
    }
    false
}

fn has_word(text: &str, word: &str) -> bool {
    let upper = text.to_ascii_uppercase();
    upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| tok == word)
}

/// Classifies CPU vendor, Ryzen SKU class, baseline TDP, max turbo multiplier, and platform label.
pub fn classify_chip(profile: &mut HardwareProfile) {
    let cpu = profile.cpu_name.clone();
    let cpu_upper = cpu.to_ascii_uppercase();

    if cpu_upper.contains("AMD") || cpu_upper.contains("RYZEN") {
        profile.cpu_vendor = CpuVendor::Amd;
        if has_digit_suffix(&cpu, 4, 4, &["HX"]) {
            profile.ryzen_sku = Some(RyzenSkuClass::RyzenHX);
            profile.baseline_tdp_watts = 45;
            profile.max_turbo_multiplier = 48;
            profile.platform_class = "AMD Ryzen HX High-Performance (45W+ Class)".into();
        } else if has_digit_suffix(&cpu, 4, 4, &["HS"]) {
            profile.ryzen_sku = Some(RyzenSkuClass::RyzenHS);
            profile.baseline_tdp_watts = 35;
            profile.max_turbo_multiplier = 46;
            profile.platform_class = "AMD Ryzen HS Performance (35W Class)".into();
        } else if has_digit_suffix(&cpu, 4, 4, &["H"]) {
            profile.ryzen_sku = Some(RyzenSkuClass::RyzenH);
            profile.baseline_tdp_watts = 45;
            profile.max_turbo_multiplier = 47;
            profile.platform_class = "AMD Ryzen H Performance (45W+ Class)".into();
        } else if has_digit_suffix(&cpu, 4, 4, &["U"]) {
            profile.ryzen_sku = Some(RyzenSkuClass::RyzenU);
            profile.baseline_tdp_watts = 15;
            profile.max_turbo_multiplier = 43;
            profile.platform_class = "AMD Ryzen U-Series (15W Class)".into();
        } else if has_digit_suffix(&cpu, 4, 4, &["X3D", "XT", "X"]) {
            // Desktop Ryzen enthusiast (RyzenAdj is mobile-only, so ryzen_sku stays None)
            profile.ryzen_sku = None;
            profile.baseline_tdp_watts = if profile.physical_cores >= 8 { 105 } else { 65 };
            profile.max_turbo_multiplier = 50;
            profile.platform_class = format!("AMD Ryzen Desktop ({}W Class)", profile.baseline_tdp_watts);
        } else if has_digit_suffix(&cpu, 4, 4, &["G", "GT", "F"]) || has_word(&cpu, "THREADRIPPER") {
            profile.ryzen_sku = None;
            profile.baseline_tdp_watts = 65;
            profile.max_turbo_multiplier = 46;
            profile.platform_class = "AMD Ryzen Desktop (65W Class)".into();
        } else {
            // Generic mobile/desktop AMD fallback
            profile.ryzen_sku = None;
            profile.baseline_tdp_watts = if profile.physical_cores >= 6 { 65 } else { 15 };
            profile.max_turbo_multiplier = 44;
            profile.platform_class = format!("AMD Adaptive ({}W Class)", profile.baseline_tdp_watts);
        }
    } else if cpu_upper.contains("INTEL")
        || cpu_upper.contains("CORE")
        || cpu_upper.contains("XEON")
        || cpu_upper.contains("CELERON")
        || cpu_upper.contains("PENTIUM")
    {
        profile.cpu_vendor = CpuVendor::Intel;
        profile.ryzen_sku = None;
        if has_digit_suffix(&cpu, 4, 5, &["KS", "KF", "K", "XE", "X"]) {
            profile.baseline_tdp_watts = 125;
            profile.max_turbo_multiplier = 52;
            profile.platform_class = "Intel Desktop Enthusiast (125W Class)".into();
        } else if has_digit_suffix(&cpu, 4, 5, &["F"]) || has_word(&cpu, "XEON") {
            profile.baseline_tdp_watts = 65;
            profile.max_turbo_multiplier = 46;
            profile.platform_class = "Intel Desktop (65W Class)".into();
        } else if has_word(&cpu, "HX")
            || has_word(&cpu, "HK")
            || has_digit_suffix(&cpu, 4, 5, &["HX", "HK", "H"])
        {
            profile.baseline_tdp_watts = 45;
            profile.max_turbo_multiplier = 48;
            profile.platform_class = "Intel High-Performance H/HX (45W Class)".into();
        } else if has_digit_suffix(&cpu, 4, 5, &["P"]) {
            profile.baseline_tdp_watts = 28;
            profile.max_turbo_multiplier = if cpu_upper.contains("1220P") { 44 } else { 46 };
            profile.platform_class = "Intel Performance Ultrabook P-Series (28W Class)".into();
        } else if has_digit_suffix(&cpu, 4, 5, &["U", "G1", "G4", "G7"]) {
            profile.baseline_tdp_watts = 15;
            profile.max_turbo_multiplier = if cpu_upper.contains("8650U") { 42 } else { 44 };
            profile.platform_class = "Intel Ultrabook U/G-Series (15W Class)".into();
        } else {
            profile.baseline_tdp_watts = if profile.physical_cores >= 6 { 65 } else { 15 };
            profile.max_turbo_multiplier = 44;
            profile.platform_class = format!("Intel Adaptive ({}W Class)", profile.baseline_tdp_watts);
        }
    } else {
        profile.cpu_vendor = CpuVendor::Unknown;
        profile.ryzen_sku = None;
        profile.baseline_tdp_watts = if profile.physical_cores >= 6 { 28 } else { 15 };
        profile.max_turbo_multiplier = 42;
        profile.platform_class = format!("Generic Adaptive ({}W Class)", profile.baseline_tdp_watts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_intel_variants() {
        let mut p = HardwareProfile {
            cpu_name: "Intel(R) Core(TM) i7-8650U CPU @ 1.90GHz".into(),
            ..Default::default()
        };
        classify_chip(&mut p);
        assert_eq!(p.cpu_vendor, CpuVendor::Intel);
        assert_eq!(p.baseline_tdp_watts, 15);
        assert_eq!(p.max_turbo_multiplier, 42);
        assert!(p.ryzen_sku.is_none());

        let mut p2 = HardwareProfile {
            cpu_name: "12th Gen Intel(R) Core(TM) i3-1220P".into(),
            ..Default::default()
        };
        classify_chip(&mut p2);
        assert_eq!(p2.baseline_tdp_watts, 28);
        assert_eq!(p2.max_turbo_multiplier, 44);

        let mut p3 = HardwareProfile {
            cpu_name: "13th Gen Intel(R) Core(TM) i7-13700HX".into(),
            ..Default::default()
        };
        classify_chip(&mut p3);
        assert_eq!(p3.baseline_tdp_watts, 45);
        assert_eq!(p3.max_turbo_multiplier, 48);
    }

    #[test]
    fn classifies_amd_ryzen_skus() {
        for (name, expected_sku, expected_tdp) in [
            ("AMD Ryzen 5 5500U with Radeon Graphics", RyzenSkuClass::RyzenU, 15),
            ("AMD Ryzen 7 6800HS Creator Edition", RyzenSkuClass::RyzenHS, 35),
            ("AMD Ryzen 7 5800H with Radeon Graphics", RyzenSkuClass::RyzenH, 45),
            ("AMD Ryzen 9 7945HX with Radeon Graphics", RyzenSkuClass::RyzenHX, 45),
        ] {
            let mut p = HardwareProfile {
                cpu_name: name.into(),
                ..Default::default()
            };
            classify_chip(&mut p);
            assert_eq!(p.cpu_vendor, CpuVendor::Amd);
            assert_eq!(p.ryzen_sku, Some(expected_sku));
            assert_eq!(p.baseline_tdp_watts, expected_tdp);
        }
    }

    #[test]
    fn classifies_desktop_intel_and_amd_cpus() {
        let mut intel_k = HardwareProfile {
            cpu_name: "13th Gen Intel(R) Core(TM) i7-13700K".into(),
            physical_cores: 16,
            ..Default::default()
        };
        classify_chip(&mut intel_k);
        assert_eq!(intel_k.baseline_tdp_watts, 125);

        let mut intel_f = HardwareProfile {
            cpu_name: "12th Gen Intel(R) Core(TM) i5-12400F".into(),
            physical_cores: 6,
            ..Default::default()
        };
        classify_chip(&mut intel_f);
        assert_eq!(intel_f.baseline_tdp_watts, 65);

        let mut amd_x3d = HardwareProfile {
            cpu_name: "AMD Ryzen 7 7800X3D 8-Core Processor".into(),
            physical_cores: 8,
            ..Default::default()
        };
        classify_chip(&mut amd_x3d);
        assert_eq!(amd_x3d.cpu_vendor, CpuVendor::Amd);
        assert!(amd_x3d.ryzen_sku.is_none());
        assert_eq!(amd_x3d.baseline_tdp_watts, 105);
    }

    #[test]
    fn sanitizes_oem_placeholders() {
        assert_eq!(sanitize_oem_name("To Be Filled By O.E.M.", "Windows PC"), "Windows PC");
        assert_eq!(sanitize_oem_name("Default string", "Custom"), "Custom");
        assert_eq!(sanitize_oem_name("ASUS VivoBook", "Windows PC"), "ASUS VivoBook");
    }

    #[test]
    fn detects_intel_generation_and_hardware_tier() {
        assert_eq!(intel_cpu_generation("Intel(R) Core(TM) i3-2350M CPU @ 2.30GHz"), Some(2));
        assert_eq!(intel_cpu_generation("Intel(R) Core(TM) i5-6200U CPU @ 2.30GHz"), Some(6));
        assert_eq!(intel_cpu_generation("12th Gen Intel(R) Core(TM) i5-12400F"), Some(12));
        assert_eq!(intel_cpu_generation("AMD Ryzen 5 5500U"), None);

        let old_i5 = HardwareProfile {
            cpu_name: "Intel(R) Core(TM) i5-5200U CPU @ 2.20GHz".into(),
            physical_cores: 2,
            total_ram_gb: 8.0,
            gpu_summary: "Intel(R) HD Graphics 5500".into(),
            ..Default::default()
        };
        assert_eq!(old_i5.tier(), HardwareTier::LegacyPotato);
        assert!(old_i5.tier().prefers_lite_ui());
        assert_eq!(old_i5.tier_summary(), "Legacy Mode • Intel Gen 5");

        let entry = HardwareProfile {
            cpu_name: "Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz".into(),
            physical_cores: 4,
            total_ram_gb: 8.0,
            gpu_summary: "Intel(R) UHD Graphics 620".into(),
            ..Default::default()
        };
        assert_eq!(entry.tier(), HardwareTier::EntryDaily);

        let modern = HardwareProfile {
            cpu_name: "13th Gen Intel(R) Core(TM) i7-13700K".into(),
            physical_cores: 16,
            total_ram_gb: 32.0,
            gpu_summary: "NVIDIA GeForce RTX 4070".into(),
            ..Default::default()
        };
        assert_eq!(modern.tier(), HardwareTier::Modern);
        assert!(!modern.tier().prefers_lite_ui());
    }
}
