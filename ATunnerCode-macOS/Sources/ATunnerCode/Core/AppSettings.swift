import Foundation

struct PowerPresetConfig: Codable, Identifiable, Equatable {
    var id: String
    var name: String
    var subtitle: String
    var lowPowerMode: Bool
    var powerNap: Bool
    var preventSleepOnAC: Bool
    var autoCleanRamThreshold: Int
}

struct AppSettingsModel: Codable {
    var autoCleanEnabled: Bool = false
    var autoCleanIntervalMinutes: Int = 15
    var autoCleanThresholdPercent: Int = 82
    var soundEnabled: Bool = true
    var smartBatteryAlertEnabled: Bool = true
    var batteryHighAlertPercent: Int = 80
    var batteryLowAlertPercent: Int = 25
    var activePresetId: String = "sweet"
    var ultraPowerSaveAlwaysOn: Bool = false
    var tourCompleted: Bool = false
    var presets: [PowerPresetConfig] = AppSettingsModel.defaultPresets()

    static func defaultPresets() -> [PowerPresetConfig] {
        [
            PowerPresetConfig(
                id: "sweet",
                name: "Balanced",
                subtitle: "Seimbang untuk harian: Low Power OFF, Power Nap aktif, responsivitas penuh",
                lowPowerMode: false,
                powerNap: true,
                preventSleepOnAC: false,
                autoCleanRamThreshold: 82
            ),
            PowerPresetConfig(
                id: "quiet",
                name: "Efficient",
                subtitle: "Low Power Mode aktif, Power Nap mati untuk hemat daya & suhu lebih adem",
                lowPowerMode: true,
                powerNap: false,
                preventSleepOnAC: false,
                autoCleanRamThreshold: 78
            ),
            PowerPresetConfig(
                id: "ultrasave",
                name: "Ultra Efficient — Sequoia",
                subtitle: "Low Power + PowerNap/TCPWake/ProxWake OFF (AC & Baterai) + polling hemat 2s (No hard MHz cap)",
                lowPowerMode: true,
                powerNap: false,
                preventSleepOnAC: false,
                autoCleanRamThreshold: 72
            ),
            PowerPresetConfig(
                id: "gaming",
                name: "Performance",
                subtitle: "Low Power OFF + Caffeinate aktif di AC untuk kompilasi/render berat",
                lowPowerMode: false,
                powerNap: false,
                preventSleepOnAC: true,
                autoCleanRamThreshold: 88
            )
        ]
    }
}

final class AppSettingsStore: ObservableObject {
    static let shared = AppSettingsStore()

    @Published var settings: AppSettingsModel

    static var appSupportDir: URL {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support")
        let dir = base.appendingPathComponent("ATunnerCode", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    private static var settingsFileURL: URL {
        appSupportDir.appendingPathComponent("settings.json")
    }

    private init() {
        if let data = try? Data(contentsOf: Self.settingsFileURL),
           let decoded = try? JSONDecoder().decode(AppSettingsModel.self, from: data) {
            var loaded = decoded
            if !loaded.presets.contains(where: { $0.id == "ultrasave" }),
               let ultra = AppSettingsModel.defaultPresets().first(where: { $0.id == "ultrasave" }) {
                loaded.presets.insert(ultra, at: 0)
            }
            self.settings = loaded
        } else {
            self.settings = AppSettingsModel()
        }
    }

    func save() {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        if let data = try? encoder.encode(settings) {
            try? data.write(to: Self.settingsFileURL, options: .atomic)
        }
    }

    func updatePreset(_ preset: PowerPresetConfig) {
        if let idx = settings.presets.firstIndex(where: { $0.id == preset.id }) {
            settings.presets[idx] = preset
            save()
        }
    }
}
