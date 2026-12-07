import Foundation
import Darwin

struct PowerCapabilities {
    let supportsLowPowerMode: Bool
    let supportsPowerNap: Bool
    let supportsTcpKeepAlive: Bool
    let supportsProximityWake: Bool
    let supportsCpuFrequencyCap: Bool
    let xcpmMode: Int?
    let xcpmLpmEnabled: Bool
    let xcpmLpmMaxGhz: Double?
    let xcpmMinGhz: Double?
    let xcpmMaxGhz: Double?

    static func detect(handle: ManagedProcessHandle? = nil) -> PowerCapabilities {
        let capOut = ShellRunner.runManaged("/usr/bin/pmset", arguments: ["-g", "cap"], timeout: 5.0, handle: handle).stdout.lowercased()
        let hasLpm = capOut.contains("lowpowermode")
        let hasPn = capOut.contains("powernap")
        let hasTcp = capOut.contains("tcpkeepalive")
        let hasProx = capOut.contains("proximitywake")

        let xcpmMode = ShellRunner.sysctlInt32("machdep.xcpm.mode").map { Int($0) }
        let lpmEn = (ShellRunner.sysctlInt32("machdep.xcpm.lpm_enabled") ?? 0) == 1
        let lpmRatio = ShellRunner.sysctlInt32("machdep.xcpm.lpm_plimit_max_100mhz_ratio")
        let minRatio = ShellRunner.sysctlInt32("machdep.xcpm.hard_plimit_min_100mhz_ratio")
        let maxRatio = ShellRunner.sysctlInt32("machdep.xcpm.hard_plimit_max_100mhz_ratio")

        return PowerCapabilities(
            supportsLowPowerMode: hasLpm,
            supportsPowerNap: hasPn,
            supportsTcpKeepAlive: hasTcp,
            supportsProximityWake: hasProx,
            supportsCpuFrequencyCap: false, // macOS Sequoia XNU/XCPM does not expose a user-space CPU MHz cap
            xcpmMode: xcpmMode,
            xcpmLpmEnabled: lpmEn,
            xcpmLpmMaxGhz: lpmRatio.map { Double($0) / 10.0 },
            xcpmMinGhz: minRatio.map { Double($0) / 10.0 },
            xcpmMaxGhz: maxRatio.map { Double($0) / 10.0 }
        )
    }
}

struct PmsetSectionValues: Codable, Equatable {
    var lowPowerMode: Int?
    var powerNap: Int?
    var tcpKeepAlive: Int?
    var proximityWake: Int?

    var hasAnyValue: Bool {
        lowPowerMode != nil || powerNap != nil || tcpKeepAlive != nil || proximityWake != nil
    }
}

struct PowerSettingsSnapshot: Codable, Equatable {
    let battery: PmsetSectionValues
    let ac: PmsetSectionValues
    var restorationCompleted: Bool?

    init(battery: PmsetSectionValues, ac: PmsetSectionValues, restorationCompleted: Bool? = nil) {
        self.battery = battery
        self.ac = ac
        self.restorationCompleted = restorationCompleted
    }

    var hasAnyValue: Bool {
        battery.hasAnyValue || ac.hasAnyValue
    }
}

struct RestorePlan: Equatable {
    let acCommand: String?
    let batteryCommand: String?
    let restorableFields: [String]
    let unsupportedFields: [String]
    let missingSupportedFields: [String]
    let missingUnsupportedFields: [String]

    var hasAnyCommand: Bool {
        acCommand != nil || batteryCommand != nil
    }

    var isFullyRestorable: Bool {
        unsupportedFields.isEmpty && missingSupportedFields.isEmpty && hasAnyCommand
    }
}

struct LivePowerState: Equatable {
    let lowPowerMode: Bool
    let powerNap: Bool
    let tcpKeepAlive: Bool
    let proximityWake: Bool
    let caffeinateActive: Bool
    let detectedModeLabel: String
    let summaryDetail: String

    static func buildDisplay(
        lowPowerMode: Bool,
        powerNap: Bool,
        tcpKeepAlive: Bool,
        proximityWake: Bool,
        caffeinateActive: Bool,
        isOnAc: Bool
    ) -> (label: String, detail: String) {
        let label: String
        if lowPowerMode && !powerNap && !tcpKeepAlive && !proximityWake {
            label = "Ultra Efficient — Sequoia"
        } else if lowPowerMode {
            label = "Efficient (Low Power)"
        } else if caffeinateActive {
            label = "Performance (Caffeinate)"
        } else {
            label = isOnAc ? "Balanced (AC)" : "Balanced (Battery)"
        }
        let detail = "LPM: \(lowPowerMode ? "ON" : "OFF") | PowerNap: \(powerNap ? "ON" : "OFF") | TCPWake: \(tcpKeepAlive ? "ON" : "OFF") | Caff: \(caffeinateActive ? "ON" : "OFF")"
        return (label, detail)
    }

    func updatingLowPowerMode(_ lpm: Bool, isOnAc: Bool) -> LivePowerState {
        let disp = Self.buildDisplay(
            lowPowerMode: lpm,
            powerNap: powerNap,
            tcpKeepAlive: tcpKeepAlive,
            proximityWake: proximityWake,
            caffeinateActive: caffeinateActive,
            isOnAc: isOnAc
        )
        return LivePowerState(
            lowPowerMode: lpm,
            powerNap: powerNap,
            tcpKeepAlive: tcpKeepAlive,
            proximityWake: proximityWake,
            caffeinateActive: caffeinateActive,
            detectedModeLabel: disp.label,
            summaryDetail: disp.detail
        )
    }
}

final class PowerTuner {
    static let shared = PowerTuner()
    private enum CaffeinateLifecycleState {
        case stopped
        case running
        case stopping
    }

    private let operationLock = NSLock()
    private let stateLock = NSRecursiveLock()
    private let caffeinateStopQueue = DispatchQueue(label: "com.atunnercode.caffeinate.stop", qos: .utility)
    private var caffeinateState: CaffeinateLifecycleState = .stopped
    private var caffeinateProcess: Process?
    private var caffeinateExitSemaphore: DispatchSemaphore?
    private var caffeinateToken: UInt64 = 0
    private var caffeinateStopWaiters: [() -> Void] = []
    private var mockCaffeinateRunning: Bool = false
    private var _previousSnapshot: PowerSettingsSnapshot?
    var previousSnapshot: PowerSettingsSnapshot? {
        stateLock.lock()
        defer { stateLock.unlock() }
        return _previousSnapshot
    }
    private let snapshotFileURL: URL
    private let adminExecutor: (String) -> (success: Bool, output: String)
    private let pmsetReader: (ManagedProcessHandle?) -> PowerSettingsSnapshot
    private let caffeinateStarter: (() -> (success: Bool, error: String?))?
    private let caffeinateStopper: (() -> Void)?
    private let caffeinateProcessFactory: (() -> Process)?
    private let caffeinateGraceTimeout: TimeInterval
    private let caffeinateSignalSender: (pid_t, Int32) -> Int32
    private let snapshotDeleter: ((URL) -> (success: Bool, error: String?))?

    private convenience init() {
        let url = AppSettingsStore.appSupportDir.appendingPathComponent("power_snapshot.json")
        self.init(
            snapshotFileURL: url,
            adminExecutor: { ShellRunner.runAdminShell($0) },
            managedPmsetReader: { handle in
                PowerTuner.parsePmsetCustom(
                    ShellRunner.runManaged("/usr/bin/pmset", arguments: ["-g", "custom"], timeout: 5.0, handle: handle).stdout
                )
            },
            caffeinateStarter: nil,
            caffeinateStopper: nil,
            snapshotDeleter: nil
        )
    }

    convenience init(
        snapshotFileURL: URL,
        adminExecutor: @escaping (String) -> (success: Bool, output: String),
        pmsetReader: @escaping () -> PowerSettingsSnapshot,
        caffeinateStarter: (() -> (success: Bool, error: String?))? = nil,
        caffeinateStopper: (() -> Void)? = nil,
        snapshotDeleter: ((URL) -> (success: Bool, error: String?))? = nil
    ) {
        self.init(
            snapshotFileURL: snapshotFileURL,
            adminExecutor: adminExecutor,
            managedPmsetReader: { _ in pmsetReader() },
            caffeinateStarter: caffeinateStarter,
            caffeinateStopper: caffeinateStopper,
            snapshotDeleter: snapshotDeleter
        )
    }

    init(
        snapshotFileURL: URL,
        adminExecutor: @escaping (String) -> (success: Bool, output: String),
        managedPmsetReader: @escaping (ManagedProcessHandle?) -> PowerSettingsSnapshot,
        caffeinateStarter: (() -> (success: Bool, error: String?))? = nil,
        caffeinateStopper: (() -> Void)? = nil,
        caffeinateProcessFactory: (() -> Process)? = nil,
        caffeinateGraceTimeout: TimeInterval = 0.25,
        caffeinateSignalSender: ((pid_t, Int32) -> Int32)? = nil,
        snapshotDeleter: ((URL) -> (success: Bool, error: String?))? = nil
    ) {
        self.snapshotFileURL = snapshotFileURL
        self.adminExecutor = adminExecutor
        self.pmsetReader = managedPmsetReader
        self.caffeinateStarter = caffeinateStarter
        self.caffeinateStopper = caffeinateStopper
        self.caffeinateProcessFactory = caffeinateProcessFactory
        self.caffeinateGraceTimeout = max(0.05, caffeinateGraceTimeout)
        self.caffeinateSignalSender = caffeinateSignalSender ?? { Darwin.kill($0, $1) }
        self.snapshotDeleter = snapshotDeleter
        self._previousSnapshot = Self.loadSnapshot(from: snapshotFileURL)
    }

    private func setPreviousSnapshot(_ snapshot: PowerSettingsSnapshot?) {
        stateLock.lock()
        _previousSnapshot = snapshot
        stateLock.unlock()
    }

    var isCaffeinateRunning: Bool {
        stateLock.lock()
        defer { stateLock.unlock() }
        if caffeinateStarter != nil {
            return mockCaffeinateRunning
        }
        guard caffeinateState == .running else {
            return false
        }
        if let proc = caffeinateProcess, proc.isRunning {
            return true
        }
        caffeinateProcess = nil
        caffeinateExitSemaphore = nil
        caffeinateState = .stopped
        return false
    }

    var currentCaffeinatePid: pid_t? {
        stateLock.lock()
        defer { stateLock.unlock() }
        guard let proc = caffeinateProcess, proc.isRunning else { return nil }
        return proc.processIdentifier
    }

    func readPmsetCustom(handle: ManagedProcessHandle? = nil) -> PowerSettingsSnapshot {
        pmsetReader(handle)
    }

    static func parsePmsetCustom(_ out: String) -> PowerSettingsSnapshot {
        var batt = PmsetSectionValues()
        var ac = PmsetSectionValues()
        enum Section { case none, battery, ac }
        var current: Section = .none

        for rawLine in out.components(separatedBy: .newlines) {
            let line = rawLine.trimmingCharacters(in: .whitespaces).lowercased()
            if line.hasPrefix("battery power") { current = .battery; continue }
            if line.hasPrefix("ac power") { current = .ac; continue }
            guard current != .none else { continue }

            let parts = line.split(whereSeparator: { $0.isWhitespace })
            guard parts.count >= 2, let val = Int(parts[1]) else { continue }
            let key = String(parts[0])

            switch current {
            case .battery:
                if key == "lowpowermode" { batt.lowPowerMode = val }
                else if key == "powernap" { batt.powerNap = val }
                else if key == "tcpkeepalive" { batt.tcpKeepAlive = val }
                else if key == "proximitywake" { batt.proximityWake = val }
            case .ac:
                if key == "lowpowermode" { ac.lowPowerMode = val }
                else if key == "powernap" { ac.powerNap = val }
                else if key == "tcpkeepalive" { ac.tcpKeepAlive = val }
                else if key == "proximitywake" { ac.proximityWake = val }
            case .none:
                break
            }
        }
        return PowerSettingsSnapshot(battery: batt, ac: ac)
    }

    func detectLiveState(isOnAc: Bool, handle: ManagedProcessHandle? = nil) -> LivePowerState {
        let snap = readPmsetCustom(handle: handle)
        let activeSection = isOnAc ? snap.ac : snap.battery

        let lowPower = (activeSection.lowPowerMode ?? 0) == 1
        let powerNap = (activeSection.powerNap ?? 0) == 1
        let tcpKeep = (activeSection.tcpKeepAlive ?? 1) == 1
        let proxWake = (activeSection.proximityWake ?? 1) == 1
        let caff = isCaffeinateRunning

        let disp = LivePowerState.buildDisplay(
            lowPowerMode: lowPower,
            powerNap: powerNap,
            tcpKeepAlive: tcpKeep,
            proximityWake: proxWake,
            caffeinateActive: caff,
            isOnAc: isOnAc
        )
        return LivePowerState(
            lowPowerMode: lowPower,
            powerNap: powerNap,
            tcpKeepAlive: tcpKeep,
            proximityWake: proxWake,
            caffeinateActive: caff,
            detectedModeLabel: disp.label,
            summaryDetail: disp.detail
        )
    }

    static func missingSupportedFields(in snapshot: PowerSettingsSnapshot, for preset: PowerPresetConfig, capabilities: PowerCapabilities) -> [String] {
        var missing: [String] = []
        if capabilities.supportsLowPowerMode {
            if snapshot.ac.lowPowerMode == nil { missing.append("ac.lowpowermode") }
            if snapshot.battery.lowPowerMode == nil { missing.append("battery.lowpowermode") }
        }
        if capabilities.supportsPowerNap {
            if snapshot.ac.powerNap == nil { missing.append("ac.powernap") }
            if snapshot.battery.powerNap == nil { missing.append("battery.powernap") }
        }
        if preset.id == "ultrasave" {
            if capabilities.supportsTcpKeepAlive {
                if snapshot.ac.tcpKeepAlive == nil { missing.append("ac.tcpkeepalive") }
                if snapshot.battery.tcpKeepAlive == nil { missing.append("battery.tcpkeepalive") }
            }
            if capabilities.supportsProximityWake {
                if snapshot.ac.proximityWake == nil { missing.append("ac.proximitywake") }
                if snapshot.battery.proximityWake == nil { missing.append("battery.proximitywake") }
            }
        }
        return missing
    }

    func applyPreset(_ preset: PowerPresetConfig, capabilities: PowerCapabilities) -> (success: Bool, message: String) {
        operationLock.lock()
        defer { operationLock.unlock() }

        let existingSnapshot = previousSnapshot
        if existingSnapshot?.restorationCompleted == true {
            let delRes = performDeleteSnapshot(at: snapshotFileURL)
            if delRes.success {
                setPreviousSnapshot(nil)
            } else {
                return (false, "Snapshot pemulihan sebelumnya belum berhasil dibersihkan (\(delRes.error ?? "unknown error")); penerapan profil dibatalkan.")
            }
        }

        let current = readPmsetCustom()

        // Always validate original snapshot completeness (existing snapshot OR current host values)
        let currentBaselineSnapshot = previousSnapshot
        let baseline = currentBaselineSnapshot ?? current
        let missingOriginals = Self.missingSupportedFields(in: baseline, for: preset, capabilities: capabilities)
        if !missingOriginals.isEmpty {
            return (false, "Nilai konfigurasi awal tidak lengkap (\(missingOriginals.joined(separator: ", "))); pmset tidak diubah.")
        }

        var acArgs: [String] = []
        var battArgs: [String] = []

        if capabilities.supportsLowPowerMode {
            let targetLpm = preset.lowPowerMode ? 1 : 0
            if current.ac.lowPowerMode != targetLpm { acArgs.append("lowpowermode \(targetLpm)") }
            if current.battery.lowPowerMode != targetLpm { battArgs.append("lowpowermode \(targetLpm)") }
        }
        if capabilities.supportsPowerNap {
            let targetPn = preset.powerNap ? 1 : 0
            if current.ac.powerNap != targetPn { acArgs.append("powernap \(targetPn)") }
            if current.battery.powerNap != targetPn { battArgs.append("powernap \(targetPn)") }
        }
        if preset.id == "ultrasave" {
            if capabilities.supportsTcpKeepAlive {
                if current.ac.tcpKeepAlive != 0 { acArgs.append("tcpkeepalive 0") }
                if current.battery.tcpKeepAlive != 0 { battArgs.append("tcpkeepalive 0") }
            }
            if capabilities.supportsProximityWake {
                if current.ac.proximityWake != 0 { acArgs.append("proximitywake 0") }
                if current.battery.proximityWake != 0 { battArgs.append("proximitywake 0") }
            }
        }

        if acArgs.isEmpty && battArgs.isEmpty {
            if preset.preventSleepOnAC {
                let caffRes = startCaffeinate()
                if !caffRes.success {
                    return (false, "Gagal mengaktifkan Caffeinate untuk '\(preset.name)': \(caffRes.error ?? "unknown error")")
                }
            } else {
                stopCaffeinate()
            }
            return (true, "Profil '\(preset.name)' aktif (pengaturan pmset sudah sesuai, tanpa prompt ulang).")
        }

        // Fail-closed snapshot persistence: never overwrite an existing valid original snapshot
        let createdNewSnapshot = (currentBaselineSnapshot == nil)
        if createdNewSnapshot {
            let saveRes = Self.saveSnapshot(current, to: snapshotFileURL)
            if !saveRes.success {
                return (false, "Gagal menyimpan & memverifikasi snapshot awal: \(saveRes.error ?? "unknown error"). Perubahan pmset dibatalkan.")
            }
            setPreviousSnapshot(current)
        }

        var acSuccess = true
        var battSuccess = true
        var acApplied = false
        var battApplied = false
        var errors: [String] = []

        if !acArgs.isEmpty {
            let res = adminExecutor("/usr/bin/pmset -c " + acArgs.joined(separator: " "))
            if res.success {
                acApplied = true
            } else {
                acSuccess = false
                errors.append("AC: \(res.output)")
            }
        }

        if !battArgs.isEmpty {
            let res = adminExecutor("/usr/bin/pmset -b " + battArgs.joined(separator: " "))
            if res.success {
                battApplied = true
            } else {
                battSuccess = false
                errors.append("Baterai: \(res.output)")
            }
        }

        if acSuccess && battSuccess {
            if preset.preventSleepOnAC {
                let caffRes = startCaffeinate()
                if !caffRes.success {
                    stopCaffeinate()
                    return (false, "pmset diterapkan, namun gagal mengaktifkan Caffeinate: \(caffRes.error ?? "unknown error")")
                }
            } else {
                stopCaffeinate()
            }
            return (true, "Profil '\(preset.name)' diterapkan ke AC & Baterai.")
        } else {
            stopCaffeinate()
            // Only remove a newly created snapshot if zero pmset mutations succeeded
            if createdNewSnapshot && !acApplied && !battApplied {
                if performDeleteSnapshot(at: snapshotFileURL).success {
                    setPreviousSnapshot(nil)
                }
            }
            return (false, "Penerapan profil '\(preset.name)' gagal/parsial (\(errors.joined(separator: "; "))). Snapshot awal dipertahankan.")
        }
    }

    func applyUltraEfficient(capabilities: PowerCapabilities) -> (success: Bool, message: String) {
        let preset = AppSettingsStore.shared.settings.presets.first(where: { $0.id == "ultrasave" })
            ?? PowerPresetConfig(
                id: "ultrasave",
                name: "Ultra Efficient — Sequoia",
                subtitle: "Low Power Mode + matikan PowerNap/TCPWake/ProxWake di AC & Baterai",
                lowPowerMode: true,
                powerNap: false,
                preventSleepOnAC: false,
                autoCleanRamThreshold: 72
            )
        return applyPreset(preset, capabilities: capabilities)
    }

    static func buildRestorePlan(from snapshot: PowerSettingsSnapshot, capabilities: PowerCapabilities) -> RestorePlan {
        var restorable: [String] = []
        var unsupported: [String] = []
        var missingSupported: [String] = []
        var missingUnsupported: [String] = []

        func inspectSection(_ prefix: String, _ values: PmsetSectionValues) -> [String] {
            var args: [String] = []

            if let lpm = values.lowPowerMode {
                if capabilities.supportsLowPowerMode {
                    args.append("lowpowermode \(lpm)")
                    restorable.append("\(prefix).lowpowermode")
                } else {
                    unsupported.append("\(prefix).lowpowermode")
                }
            } else if capabilities.supportsLowPowerMode {
                missingSupported.append("\(prefix).lowpowermode")
            } else {
                missingUnsupported.append("\(prefix).lowpowermode")
            }

            if let pn = values.powerNap {
                if capabilities.supportsPowerNap {
                    args.append("powernap \(pn)")
                    restorable.append("\(prefix).powernap")
                } else {
                    unsupported.append("\(prefix).powernap")
                }
            } else if capabilities.supportsPowerNap {
                missingSupported.append("\(prefix).powernap")
            } else {
                missingUnsupported.append("\(prefix).powernap")
            }

            if let tcp = values.tcpKeepAlive {
                if capabilities.supportsTcpKeepAlive {
                    args.append("tcpkeepalive \(tcp)")
                    restorable.append("\(prefix).tcpkeepalive")
                } else {
                    unsupported.append("\(prefix).tcpkeepalive")
                }
            } else if capabilities.supportsTcpKeepAlive {
                missingSupported.append("\(prefix).tcpkeepalive")
            } else {
                missingUnsupported.append("\(prefix).tcpkeepalive")
            }

            if let prox = values.proximityWake {
                if capabilities.supportsProximityWake {
                    args.append("proximitywake \(prox)")
                    restorable.append("\(prefix).proximitywake")
                } else {
                    unsupported.append("\(prefix).proximitywake")
                }
            } else if capabilities.supportsProximityWake {
                missingSupported.append("\(prefix).proximitywake")
            } else {
                missingUnsupported.append("\(prefix).proximitywake")
            }

            return args
        }

        let acArgs = inspectSection("ac", snapshot.ac)
        let battArgs = inspectSection("battery", snapshot.battery)

        return RestorePlan(
            acCommand: acArgs.isEmpty ? nil : "/usr/bin/pmset -c " + acArgs.joined(separator: " "),
            batteryCommand: battArgs.isEmpty ? nil : "/usr/bin/pmset -b " + battArgs.joined(separator: " "),
            restorableFields: restorable,
            unsupportedFields: unsupported,
            missingSupportedFields: missingSupported,
            missingUnsupportedFields: missingUnsupported
        )
    }

    static func buildRestoreCommands(from snapshot: PowerSettingsSnapshot, capabilities: PowerCapabilities) -> [String] {
        let plan = buildRestorePlan(from: snapshot, capabilities: capabilities)
        return [plan.acCommand, plan.batteryCommand].compactMap { $0 }
    }

    func restorePreviousOrDefault(capabilities: PowerCapabilities) -> (success: Bool, message: String) {
        operationLock.lock()
        defer { operationLock.unlock() }

        stopCaffeinate()

        guard var snapshot = previousSnapshot else {
            return (false, "Snapshot konfigurasi awal tidak tersedia — pengaturan pmset tidak diubah.")
        }

        // If pmset restoration already succeeded previously and only file cleanup failed, retry cleanup without mutating pmset again
        if snapshot.restorationCompleted == true {
            let delRes = performDeleteSnapshot(at: snapshotFileURL)
            if delRes.success {
                setPreviousSnapshot(nil)
                return (true, "Cleanup snapshot selesai (pmset sudah dipulihkan sebelumnya).")
            }
            return (false, "pmset sudah dipulihkan sebelumnya, namun cleanup snapshot masih gagal: \(delRes.error ?? "unknown error")")
        }

        let plan = Self.buildRestorePlan(from: snapshot, capabilities: capabilities)
        guard plan.hasAnyCommand else {
            return (false, "Snapshot tidak memiliki nilai yang didukung untuk dipulihkan (unsupported: \(plan.unsupportedFields.joined(separator: ", ")), missing: \(plan.missingSupportedFields.joined(separator: ", "))). Snapshot dipertahankan.")
        }

        var acSuccess = true
        var battSuccess = true
        var statusParts: [String] = []

        if let acCmd = plan.acCommand {
            let res = adminExecutor(acCmd)
            if res.success {
                statusParts.append("AC berhasil")
            } else {
                acSuccess = false
                statusParts.append("AC gagal (\(res.output))")
            }
        }

        if let battCmd = plan.batteryCommand {
            let res = adminExecutor(battCmd)
            if res.success {
                statusParts.append("Baterai berhasil")
            } else {
                battSuccess = false
                statusParts.append("Baterai gagal (\(res.output))")
            }
        }

        if acSuccess && battSuccess && plan.isFullyRestorable {
            let delRes = performDeleteSnapshot(at: snapshotFileURL)
            if delRes.success {
                setPreviousSnapshot(nil)
                return (true, "Pengaturan daya macOS awal (\(statusParts.joined(separator: ", "))) berhasil dipulihkan.")
            } else {
                snapshot.restorationCompleted = true
                _ = Self.saveSnapshot(snapshot, to: snapshotFileURL)
                setPreviousSnapshot(snapshot)
                return (false, "Pengaturan pmset berhasil dipulihkan (\(statusParts.joined(separator: ", "))), namun gagal menghapus file snapshot (\(delRes.error ?? "unknown error")).")
            }
        }

        if acSuccess && battSuccess && (!plan.unsupportedFields.isEmpty || !plan.missingSupportedFields.isEmpty) {
            var reasons: [String] = []
            if !plan.unsupportedFields.isEmpty {
                reasons.append("unsupported: [\(plan.unsupportedFields.joined(separator: ", "))]")
            }
            if !plan.missingSupportedFields.isEmpty {
                reasons.append("missing supported: [\(plan.missingSupportedFields.joined(separator: ", "))]")
            }
            return (false, "Pemulihan parsial (\(statusParts.joined(separator: ", "))): \(reasons.joined(separator: "; ")). Snapshot tetap disimpan.")
        }

        return (false, "Pemulihan gagal/parsial (\(statusParts.joined(separator: ", "))). Snapshot tetap disimpan untuk retry.")
    }

    @discardableResult
    func startCaffeinate() -> (success: Bool, error: String?) {
        stateLock.lock()
        defer { stateLock.unlock() }

        if let starter = caffeinateStarter {
            if mockCaffeinateRunning {
                return (true, nil)
            }
            let res = starter()
            mockCaffeinateRunning = res.success
            return res
        }

        if caffeinateState == .stopping {
            return (false, "Proses caffeinate sedang dihentikan; coba lagi setelah selesai.")
        }

        if caffeinateState == .running {
            if let existing = caffeinateProcess, existing.isRunning {
                return (true, nil)
            }
            caffeinateProcess = nil
            caffeinateExitSemaphore = nil
            caffeinateState = .stopped
        }

        let proc: Process
        if let factory = caffeinateProcessFactory {
            proc = factory()
        } else {
            proc = Process()
            proc.executableURL = URL(fileURLWithPath: "/usr/bin/caffeinate")
            proc.arguments = ["-dims"]
        }

        let exitSem = DispatchSemaphore(value: 0)
        caffeinateToken &+= 1
        let token = caffeinateToken
        proc.terminationHandler = { [weak self] _ in
            exitSem.signal()
            self?.handleCaffeinateProcessExited(token: token)
        }

        do {
            try proc.run()
            guard proc.isRunning else {
                caffeinateProcess = nil
                caffeinateExitSemaphore = nil
                caffeinateState = .stopped
                return (false, "Proses caffeinate berhenti segera setelah dijalankan.")
            }
            caffeinateProcess = proc
            caffeinateExitSemaphore = exitSem
            caffeinateState = .running
            return (true, nil)
        } catch {
            caffeinateProcess = nil
            caffeinateExitSemaphore = nil
            caffeinateState = .stopped
            return (false, error.localizedDescription)
        }
    }

    private func handleCaffeinateProcessExited(token: UInt64) {
        finalizeCaffeinateStop(token: token)
    }

    private func finalizeCaffeinateStop(token: UInt64) {
        stateLock.lock()
        guard token == caffeinateToken else {
            stateLock.unlock()
            return
        }
        guard caffeinateState == .running || caffeinateState == .stopping else {
            stateLock.unlock()
            return
        }
        let waiters = caffeinateStopWaiters
        caffeinateStopWaiters.removeAll()
        caffeinateProcess = nil
        caffeinateExitSemaphore = nil
        caffeinateState = .stopped
        stateLock.unlock()

        for waiter in waiters {
            waiter()
        }
    }

    func stopCaffeinate(completion: (() -> Void)? = nil) {
        stateLock.lock()
        if let stopper = caffeinateStopper {
            stopper()
            mockCaffeinateRunning = false
            stateLock.unlock()
            completion?()
            return
        }

        if caffeinateState == .stopped {
            caffeinateProcess = nil
            caffeinateExitSemaphore = nil
            stateLock.unlock()
            completion?()
            return
        }

        if caffeinateState == .stopping {
            if let completion = completion {
                caffeinateStopWaiters.append(completion)
            }
            stateLock.unlock()
            return
        }

        caffeinateState = .stopping
        let proc = caffeinateProcess
        let exitSem = caffeinateExitSemaphore
        let token = caffeinateToken
        let graceTimeout = caffeinateGraceTimeout
        let signalSender = caffeinateSignalSender
        if let completion = completion {
            caffeinateStopWaiters.append(completion)
        }
        stateLock.unlock()

        if let proc = proc, proc.isRunning {
            proc.terminate()
        }

        caffeinateStopQueue.async { [weak self] in
            var exitConfirmed = false
            if let proc = proc, let exitSem = exitSem {
                if !proc.isRunning {
                    exitConfirmed = true
                } else if exitSem.wait(timeout: .now() + graceTimeout) == .success {
                    exitConfirmed = true
                } else if !proc.isRunning {
                    exitConfirmed = true
                } else {
                    let pid = proc.processIdentifier
                    if pid > 0 {
                        _ = signalSender(pid, SIGKILL)
                    }
                    if exitSem.wait(timeout: .now() + graceTimeout) == .success || !proc.isRunning {
                        exitConfirmed = true
                    }
                }
            } else {
                exitConfirmed = true
            }

            guard let self = self, exitConfirmed else { return }
            self.finalizeCaffeinateStop(token: token)
        }
    }

    @discardableResult
    func stopCaffeinateAndWait(timeout: TimeInterval = 2.0) -> Bool {
        if Thread.isMainThread {
            stopCaffeinate()
            return false
        }
        let done = DispatchSemaphore(value: 0)
        stopCaffeinate {
            done.signal()
        }
        return done.wait(timeout: .now() + max(0.05, timeout)) == .success
    }

    private func performDeleteSnapshot(at url: URL) -> (success: Bool, error: String?) {
        if let deleter = snapshotDeleter {
            return deleter(url)
        }
        return Self.deleteSnapshot(at: url)
    }

    private static func loadSnapshot(from url: URL) -> PowerSettingsSnapshot? {
        guard let data = try? Data(contentsOf: url),
              let decoded = try? JSONDecoder().decode(PowerSettingsSnapshot.self, from: data),
              decoded.hasAnyValue else {
            return nil
        }
        return decoded
    }

    private static func saveSnapshot(_ snapshot: PowerSettingsSnapshot, to url: URL) -> (success: Bool, error: String?) {
        let dir = url.deletingLastPathComponent()
        do {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            let data = try JSONEncoder().encode(snapshot)
            try data.write(to: url, options: .atomic)
            let verifyData = try Data(contentsOf: url)
            let decoded = try JSONDecoder().decode(PowerSettingsSnapshot.self, from: verifyData)
            guard decoded == snapshot else {
                return (false, "Verifikasi decode snapshot tidak cocok.")
            }
            return (true, nil)
        } catch {
            return (false, error.localizedDescription)
        }
    }

    @discardableResult
    private static func deleteSnapshot(at url: URL) -> (success: Bool, error: String?) {
        guard FileManager.default.fileExists(atPath: url.path) else {
            return (true, nil)
        }
        do {
            try FileManager.default.removeItem(at: url)
            return (true, nil)
        } catch {
            return (false, error.localizedDescription)
        }
    }
}
