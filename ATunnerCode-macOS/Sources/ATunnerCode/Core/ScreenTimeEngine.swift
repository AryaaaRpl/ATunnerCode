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

    private let generationLock = NSLock()
    private let persistenceQueue = DispatchQueue(label: "com.atunnercode.screentime.persistence", qos: .utility)
    private var currentGeneration: UInt64 = 0
    private var persistedGeneration: UInt64 = 0
    private var enqueuedGeneration: UInt64 = 0
    private var lastFlushAttemptUptime: TimeInterval?

    private let storageURL: URL
    private let flushInterval: TimeInterval
    private let shutdownFlushTimeout: TimeInterval
    private let uptimeProvider: () -> TimeInterval
    private let dateProvider: () -> Date
    private let idleSecondsProvider: () -> TimeInterval
    private let frontmostAppProvider: () -> (name: String, bundleId: String)?
    private let dataWriter: (Data, URL) -> Bool

    var isDirty: Bool {
        generationLock.lock()
        defer { generationLock.unlock() }
        return currentGeneration != persistedGeneration
    }

    var currentSnapshotGeneration: UInt64 {
        generationLock.lock()
        defer { generationLock.unlock() }
        return currentGeneration
    }

    var persistedSnapshotGeneration: UInt64 {
        generationLock.lock()
        defer { generationLock.unlock() }
        return persistedGeneration
    }

    private static var defaultStorageURL: URL {
        AppSettingsStore.appSupportDir.appendingPathComponent("screentime.json")
    }

    init(
        storageURL: URL? = nil,
        flushInterval: TimeInterval = 45.0,
        shutdownFlushTimeout: TimeInterval = 0.5,
        uptimeProvider: @escaping () -> TimeInterval = { ProcessInfo.processInfo.systemUptime },
        dateProvider: @escaping () -> Date = { Date() },
        idleSecondsProvider: @escaping () -> TimeInterval = {
            CGEventSource.secondsSinceLastEventType(.combinedSessionState, eventType: CGEventType(rawValue: ~0) ?? .null)
        },
        frontmostAppProvider: @escaping () -> (name: String, bundleId: String)? = {
            guard let front = NSWorkspace.shared.frontmostApplication else { return nil }
            let name = front.localizedName ?? front.bundleIdentifier ?? "Unknown App"
            return (name, front.bundleIdentifier ?? "")
        },
        dataWriter: ((Data, URL) -> Bool)? = nil
    ) {
        let resolvedURL = storageURL ?? Self.defaultStorageURL
        self.storageURL = resolvedURL
        self.flushInterval = max(0, flushInterval)
        self.shutdownFlushTimeout = max(0.05, shutdownFlushTimeout)
        self.uptimeProvider = uptimeProvider
        self.dateProvider = dateProvider
        self.idleSecondsProvider = idleSecondsProvider
        self.frontmostAppProvider = frontmostAppProvider
        self.dataWriter = dataWriter ?? { data, url in
            do {
                try FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
                try data.write(to: url, options: .atomic)
                return true
            } catch {
                return false
            }
        }

        let key = Self.dateKey(for: dateProvider())
        self.today = DailyScreenTime(
            dateKey: key,
            totalActiveSeconds: 0,
            acSeconds: 0,
            batterySeconds: 0,
            categorySeconds: [:],
            apps: [:]
        )
        self.lastFlushAttemptUptime = uptimeProvider()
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
        _ = stopAndFlush()
    }

    @discardableResult
    func stopAndFlush(timeout: TimeInterval? = nil) -> Bool {
        timer?.invalidate()
        timer = nil

        generationLock.lock()
        guard currentGeneration != persistedGeneration else {
            generationLock.unlock()
            return true
        }
        let targetGen = currentGeneration
        if targetGen > enqueuedGeneration {
            enqueuedGeneration = targetGen
        }
        lastFlushAttemptUptime = uptimeProvider()
        generationLock.unlock()

        let snapshot = buildSnapshotArray()
        let url = storageURL
        let writer = dataWriter
        let done = DispatchSemaphore(value: 0)
        let resultLock = NSLock()
        var writeSucceeded = false

        persistenceQueue.async { [weak self] in
            let ok = Self.encodeAndWrite(snapshot: snapshot, to: url, writer: writer)
            if let self = self {
                self.generationLock.lock()
                if ok {
                    if targetGen > self.persistedGeneration {
                        self.persistedGeneration = targetGen
                    }
                } else if self.enqueuedGeneration == targetGen {
                    self.enqueuedGeneration = self.persistedGeneration
                }
                self.generationLock.unlock()
            }
            resultLock.lock()
            writeSucceeded = ok
            resultLock.unlock()
            done.signal()
        }

        let waitTimeout = timeout ?? shutdownFlushTimeout
        guard done.wait(timeout: .now() + max(0.01, waitTimeout)) == .success else {
            return false
        }
        resultLock.lock()
        let ok = writeSucceeded
        resultLock.unlock()
        return ok
    }

    func sampleTick() {
        let key = Self.dateKey(for: dateProvider())
        let rolledOver = (today.dateKey != key)
        if rolledOver {
            archiveTodayAndReset(newKey: key)
        }

        let idleSeconds = idleSecondsProvider()
        let isIdle = idleSeconds >= 90.0

        let appName: String
        let category: ActivityCategory
        if isIdle {
            appName = "Idle"
            category = .idle
        } else if let front = frontmostAppProvider() {
            appName = front.name
            category = Self.categorize(appName: appName, bundleId: front.bundleId)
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

        generationLock.lock()
        currentGeneration &+= 1
        generationLock.unlock()

        flushIfNeeded(force: rolledOver)
    }

    func flushIfNeeded(force: Bool = false) {
        generationLock.lock()
        guard currentGeneration != persistedGeneration else {
            generationLock.unlock()
            return
        }
        guard currentGeneration > enqueuedGeneration else {
            generationLock.unlock()
            return
        }
        let now = uptimeProvider()
        if !force, let last = lastFlushAttemptUptime, (now - last) < flushInterval {
            generationLock.unlock()
            return
        }
        lastFlushAttemptUptime = now
        let targetGen = currentGeneration
        enqueuedGeneration = targetGen
        generationLock.unlock()

        let snapshot = buildSnapshotArray()
        let url = storageURL
        let writer = dataWriter

        persistenceQueue.async { [weak self] in
            let ok = Self.encodeAndWrite(snapshot: snapshot, to: url, writer: writer)
            guard let self = self else { return }
            self.generationLock.lock()
            if ok {
                if targetGen > self.persistedGeneration {
                    self.persistedGeneration = targetGen
                }
            } else if self.enqueuedGeneration == targetGen {
                self.enqueuedGeneration = self.persistedGeneration
            }
            self.generationLock.unlock()
        }
    }

    private func buildSnapshotArray() -> [DailyScreenTime] {
        var all = history7Days.filter { $0.dateKey != today.dateKey }
        all.append(today)
        if all.count > 7 {
            all = Array(all.suffix(7))
        }
        return all
    }

    private static func encodeAndWrite(snapshot: [DailyScreenTime], to url: URL, writer: (Data, URL) -> Bool) -> Bool {
        guard let data = try? JSONEncoder().encode(snapshot) else {
            return false
        }
        return writer(data, url)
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
        guard let data = try? Data(contentsOf: storageURL),
              let days = try? JSONDecoder().decode([DailyScreenTime].self, from: data) else {
            return
        }
        let key = Self.dateKey(for: dateProvider())
        if let foundToday = days.first(where: { $0.dateKey == key }) {
            self.today = foundToday
            self.history7Days = days.filter { $0.dateKey != key }.suffix(6)
        } else {
            self.history7Days = Array(days.suffix(7))
        }
    }

    private static func dateKey(for date: Date) -> String {
        let df = DateFormatter()
        df.dateFormat = "yyyy-MM-dd"
        return df.string(from: date)
    }
}
