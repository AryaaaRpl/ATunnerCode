import Foundation
import AppKit
import CoreGraphics

enum ActivityCategory: String, Codable, CaseIterable {
    case workCoding = "Work / Coding"
    case gaming3D = "Gaming / 3D"
    case mediaBrowsing = "Media / Browsing"
    case idle = "Idle"
    case system = "System"
}

struct AppUsageEntry: Codable, Identifiable {
    var id: String { appName }
    var appName: String
    var category: ActivityCategory
    var seconds: Int
}

struct DailyScreenTime: Codable {
    var dateKey: String
    var totalActiveSeconds: Int
    var acSeconds: Int
    var batterySeconds: Int
    var categorySeconds: [String: Int]
    var apps: [String: AppUsageEntry]
}

final class ScreenTimeEngine: ObservableObject {
    static let shared = ScreenTimeEngine()

    @Published private(set) var today: DailyScreenTime
    @Published private(set) var history7Days: [DailyScreenTime] = []

    private var timer: Timer?
    private var isAcPowerProvider: (() -> Bool)?

    private static var storageURL: URL {
        AppSettingsStore.appSupportDir.appendingPathComponent("screentime.json")
    }

    private init() {
        let key = Self.todayKey()
        self.today = DailyScreenTime(
            dateKey: key,
            totalActiveSeconds: 0,
            acSeconds: 0,
            batterySeconds: 0,
            categorySeconds: [:],
            apps: [:]
        )
        load()
    }

    func start(isAcProvider: @escaping () -> Bool) {
        self.isAcPowerProvider = isAcProvider
        guard timer == nil else { return }
        timer = Timer.scheduledTimer(withTimeInterval: 5.0, repeats: true) { [weak self] _ in
            self?.sampleTick()
        }
    }

    func stop() {
        timer?.invalidate()
        timer = nil
        save()
    }

    private func sampleTick() {
        let key = Self.todayKey()
        if today.dateKey != key {
            archiveTodayAndReset(newKey: key)
        }

        let idleSeconds = CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: CGEventType(rawValue: ~0) ?? .null)
        let isIdle = idleSeconds >= 90.0

        let appName: String
        let category: ActivityCategory
        if isIdle {
            appName = "Idle"
            category = .idle
        } else if let front = NSWorkspace.shared.frontmostApplication {
            appName = front.localizedName ?? front.bundleIdentifier ?? "Unknown App"
            category = Self.categorize(appName: appName, bundleId: front.bundleIdentifier ?? "")
        } else {
            appName = "Finder"
            category = .system
        }

        let step = 5
        if category != .idle {
            today.totalActiveSeconds += step
            if isAcPowerProvider?() == true {
                today.acSeconds += step
            } else {
                today.batterySeconds += step
            }
        }

        today.categorySeconds[category.rawValue, default: 0] += step
        var entry = today.apps[appName] ?? AppUsageEntry(appName: appName, category: category, seconds: 0)
        entry.seconds += step
        today.apps[appName] = entry

        save()
    }

    private static func categorize(appName: String, bundleId: String) -> ActivityCategory {
        let lower = (appName + " " + bundleId).lowercased()
        if lower.contains("xcode") || lower.contains("code") || lower.contains("terminal") || lower.contains("iterm")
            || lower.contains("antigravity") || lower.contains("cursor") || lower.contains("docker") || lower.contains("sublime") {
            return .workCoding
        }
        if lower.contains("steam") || lower.contains("unity") || lower.contains("unreal") || lower.contains("minecraft")
            || lower.contains("blender") || lower.contains("roblox") {
            return .gaming3D
        }
        if lower.contains("safari") || lower.contains("chrome") || lower.contains("firefox") || lower.contains("arc")
            || lower.contains("spotify") || lower.contains("music") || lower.contains("vlc") || lower.contains("discord") {
            return .mediaBrowsing
        }
        return .system
    }

    private func archiveTodayAndReset(newKey: String) {
        history7Days.removeAll { $0.dateKey == today.dateKey }
        history7Days.append(today)
        if history7Days.count > 7 {
            history7Days = Array(history7Days.suffix(7))
        }
        today = DailyScreenTime(
            dateKey: newKey,
            totalActiveSeconds: 0,
            acSeconds: 0,
            batterySeconds: 0,
            categorySeconds: [:],
            apps: [:]
        )
    }

    private func load() {
        guard let data = try? Data(contentsOf: Self.storageURL),
              let days = try? JSONDecoder().decode([DailyScreenTime].self, from: data) else {
            return
        }
        let key = Self.todayKey()
        if let foundToday = days.first(where: { $0.dateKey == key }) {
            self.today = foundToday
            self.history7Days = days.filter { $0.dateKey != key }.suffix(6)
        } else {
            self.history7Days = Array(days.suffix(7))
        }
    }

    private func save() {
        var all = history7Days.filter { $0.dateKey != today.dateKey }
        all.append(today)
        if all.count > 7 {
            all = Array(all.suffix(7))
        }
        if let data = try? JSONEncoder().encode(all) {
            try? data.write(to: Self.storageURL, options: .atomic)
        }
    }

    private static func todayKey() -> String {
        let df = DateFormatter()
        df.dateFormat = "yyyy-MM-dd"
        return df.string(from: Date())
    }
}
