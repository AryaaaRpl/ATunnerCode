import Foundation

final class LockedValue<T>: @unchecked Sendable {
    private let lock = NSLock()
    private var _value: T

    init(_ value: T) {
        self._value = value
    }

    func withLock<R>(_ body: (inout T) -> R) -> R {
        lock.lock()
        defer { lock.unlock() }
        return body(&_value)
    }

    var value: T {
        withLock { $0 }
    }
}

@main
struct TelemetryManagerTests {
    static let stats = LockedValue((passed: 0, failed: 0))

    static func assert(_ condition: Bool, _ message: String) {
        stats.withLock {
            if condition {
                $0.passed += 1
                print("  PASS: \(message)")
            } else {
                $0.failed += 1
                print("  FAIL: \(message)")
            }
        }
    }

    static func makeCapabilities(lpmEnabled: Bool = false) -> PowerCapabilities {
        PowerCapabilities(
            supportsLowPowerMode: true,
            supportsPowerNap: true,
            supportsTcpKeepAlive: true,
            supportsProximityWake: true,
            supportsCpuFrequencyCap: false,
            xcpmMode: 0,
            xcpmLpmEnabled: lpmEnabled,
            xcpmLpmMaxGhz: nil,
            xcpmMinGhz: 0.8,
            xcpmMaxGhz: 1.9
        )
    }

    static func makeFixture(
        isStartupInitialized: Bool = true,
        batteryFallbackTTL: TimeInterval = 10.0,
        powerStatePollTTL: TimeInterval = 20.0,
        uptimeProvider: @escaping @Sendable () -> TimeInterval = { ProcessInfo.processInfo.systemUptime },
        lowPowerModeProvider: @escaping @Sendable () -> Bool = { ProcessInfo.processInfo.isLowPowerModeEnabled },
        notificationCenter: NotificationCenter = .default,
        cpuMonitor: CpuMonitor = CpuMonitor(baseGhz: 1.9),
        hardwareDetector: @escaping @Sendable () -> HardwareProfile = {
            HardwareProfile(
                manufacturer: "Apple Inc.",
                modelIdentifier: "MacBookPro15,2",
                osVersion: "macOS 15.8.3",
                architecture: "x86_64",
                cpuName: "Intel Core i7-8650U",
                physicalCores: 4,
                logicalProcessors: 8,
                totalRamGB: 16.0,
                gpuSummary: "Intel UHD 620",
                baseFreqGhz: 1.9,
                isAppleSilicon: false
            )
        },
        healthAuditor: @escaping @Sendable (ProcessInfo.ThermalState) -> HardwareHealthReport = { _ in
            HardwareHealthReport(
                healthScore: 95,
                batteryHealthPercent: 92,
                batteryCycleCount: 150,
                batteryCondition: "Normal",
                thermalDiagnostic: "Nominal",
                thermalAdvice: "OK",
                diskFreeGB: 120.0,
                diskTotalGB: 256.0,
                userCacheSizeMB: 250.0
            )
        },
        batteryFallbackReader: @escaping @Sendable () -> PowerSourceState? = {
            .ac(batteryPercent: 85, isCharging: false)
        },
        managedBatteryFallbackReader: (@Sendable (ManagedProcessHandle) -> PowerSourceState?)? = nil,
        managedHardwareDetector: (@Sendable (ManagedProcessHandle) -> HardwareProfile)? = nil,
        managedHealthAuditor: (@Sendable (ProcessInfo.ThermalState, ManagedProcessHandle) -> HardwareHealthReport)? = nil,
        managedLiveStateReader: (@Sendable (Bool, ManagedProcessHandle) -> LivePowerState)? = nil,
        managedCapabilitiesDetector: (@Sendable (ManagedProcessHandle) -> PowerCapabilities)? = nil,
        liveStateReader: @escaping @Sendable (Bool) -> LivePowerState = { isOnAc in
            LivePowerState(
                lowPowerMode: false,
                powerNap: true,
                tcpKeepAlive: true,
                proximityWake: true,
                caffeinateActive: false,
                detectedModeLabel: isOnAc ? "Balanced (AC)" : "Balanced (Battery)",
                summaryDetail: "LPM: OFF"
            )
        },
        capabilitiesDetector: @escaping @Sendable () -> PowerCapabilities = {
            makeCapabilities(lpmEnabled: false)
        },
        presetApplier: @escaping @Sendable (PowerPresetConfig, PowerCapabilities) -> (success: Bool, message: String) = { preset, _ in
            (true, "Applied \(preset.name)")
        },
        ultraApplier: @escaping @Sendable (PowerCapabilities) -> (success: Bool, message: String) = { _ in
            (true, "Applied Ultra")
        },
        powerRestorer: @escaping @Sendable (PowerCapabilities) -> (success: Bool, message: String) = { _ in
            (true, "Restored")
        },
        cpuSampler: (@Sendable (CpuMonitor, Bool) -> CpuSample)? = nil,
        memorySampler: (@Sendable () -> MemorySnapshot)? = nil,
        wattSampler: (@Sendable (Double, Bool, Bool) -> PowerWattSample)? = nil,
        appSettingsProvider: (@MainActor () -> AppSettingsModel)? = nil,
        activePresetSaver: @escaping @MainActor (String) -> Void = { _ in },
        notifier: @escaping @MainActor (String, String) -> Void = { _, _ in }
    ) async -> TelemetryManager {
        await MainActor.run {
            let hw = HardwareProfile(
                manufacturer: "Apple Inc.",
                modelIdentifier: "MacBookPro15,2",
                osVersion: "macOS 15.8.3",
                architecture: "x86_64",
                cpuName: "Intel Core i7-8650U",
                physicalCores: 4,
                logicalProcessors: 8,
                totalRamGB: 16.0,
                gpuSummary: "Intel UHD 620",
                baseFreqGhz: 1.9,
                isAppleSilicon: false
            )
            let caps = makeCapabilities(lpmEnabled: false)
            let cpu = CpuSample(
                loadPercent: 12.0,
                estimatedGhz: 1.4,
                thermalState: .nominal,
                thermalLabel: "Nominal",
                estimatedTempC: 48.0,
                powerSource: .ac(batteryPercent: 85, isCharging: false)
            )
            let mem = MemorySnapshot(
                totalGB: 16.0,
                usedGB: 6.0,
                freeGB: 10.0,
                activeGB: 4.0,
                wiredGB: 1.5,
                compressedGB: 0.5,
                inactiveGB: 1.0,
                loadPercent: 38,
                pressureLabel: "Normal"
            )
            let pwr = LivePowerState(
                lowPowerMode: false,
                powerNap: true,
                tcpKeepAlive: true,
                proximityWake: true,
                caffeinateActive: false,
                detectedModeLabel: "Balanced (AC)",
                summaryDetail: "LPM: OFF"
            )
            let watt = PowerWattSample(
                systemWatts: 8.5,
                batteryWatts: 0,
                adapterInputWatts: 8.5,
                adapterRatedWatts: 65,
                voltageVolts: 12.0,
                amperageAmps: 0.7,
                sourceLabel: "Model",
                isHardwareSensor: false
            )
            let health = HardwareHealthReport(
                healthScore: 95,
                batteryHealthPercent: 92,
                batteryCycleCount: 150,
                batteryCondition: "Normal",
                thermalDiagnostic: "Nominal",
                thermalAdvice: "OK",
                diskFreeGB: 120.0,
                diskTotalGB: 256.0,
                userCacheSizeMB: 250.0
            )
            return TelemetryManager(
                hardware: hw,
                capabilities: caps,
                cpuSample: cpu,
                memory: mem,
                powerState: pwr,
                powerWatt: watt,
                healthReport: health,
                cpuMonitor: cpuMonitor,
                isStartupInitialized: isStartupInitialized,
                batteryFallbackTTL: batteryFallbackTTL,
                powerStatePollTTL: powerStatePollTTL,
                uptimeProvider: uptimeProvider,
                lowPowerModeProvider: lowPowerModeProvider,
                notificationCenter: notificationCenter,
                hardwareDetector: managedHardwareDetector ?? { _ in hardwareDetector() },
                healthAuditor: managedHealthAuditor ?? { thermal, _ in healthAuditor(thermal) },
                batteryFallbackReader: managedBatteryFallbackReader ?? { _ in batteryFallbackReader() },
                liveStateReader: managedLiveStateReader ?? { isOnAc, _ in liveStateReader(isOnAc) },
                capabilitiesDetector: managedCapabilitiesDetector ?? { _ in capabilitiesDetector() },
                presetApplier: presetApplier,
                ultraApplier: ultraApplier,
                powerRestorer: powerRestorer,
                memorySampler: memorySampler ?? { MemoryEngine.getSnapshot() },
                cpuSampler: cpuSampler ?? { mon, lpm in mon.sample(lowPowerMode: lpm, allowSynchronousFallback: false) },
                wattSampler: wattSampler ?? { load, ac, chg in PowerWattMonitor.sample(cpuLoadPercent: load, isOnAc: ac, isCharging: chg) },
                appSettingsProvider: appSettingsProvider ?? { AppSettingsStore.shared.settings },
                activePresetSaver: activePresetSaver,
                notifier: notifier
            )
        }
    }

    static func waitUntil(timeoutSeconds: TimeInterval = 2.0, _ predicate: @escaping @MainActor () -> Bool) async -> Bool {
        let deadline = Date().addingTimeInterval(timeoutSeconds)
        while Date() < deadline {
            let done = await MainActor.run { predicate() }
            if done { return true }
            try? await Task.sleep(nanoseconds: 10_000_000)
        }
        return await MainActor.run { predicate() }
    }

    static func main() async {
        print("=== Phase 6.2A TelemetryManager & Concurrency Tests ===")

        // Test 1: Background polling is non-blocking and prevents overlapping polls
        do {
            print("\n[Test 1] Non-blocking polling & no overlapping pmset polls")
            let gate = DispatchSemaphore(value: 0)
            let started = LockedValue(false)
            let callCount = LockedValue(0)

            let tm = await makeFixture(liveStateReader: { _ in
                let currentCall = callCount.withLock { c -> Int in
                    c += 1
                    return c
                }
                if currentCall == 1 {
                    started.withLock { $0 = true }
                    gate.wait()
                }
                return LivePowerState(
                    lowPowerMode: true,
                    powerNap: false,
                    tcpKeepAlive: false,
                    proximityWake: false,
                    caffeinateActive: false,
                    detectedModeLabel: "Ultra Efficient — Sequoia",
                    summaryDetail: "LPM: ON"
                )
            })

            let t0 = Date()
            await MainActor.run {
                tm.schedulePowerStateRefresh(isOnAc: true)
                tm.schedulePowerStateRefresh(isOnAc: true)
                tm.schedulePowerStateRefresh(isOnAc: true)
            }
            let elapsed = Date().timeIntervalSince(t0)
            assert(elapsed < 0.2, "schedulePowerStateRefresh returned immediately on MainActor (\(String(format: "%.3f", elapsed))s)")

            let didStart = await waitUntil { started.value }
            assert(didStart, "First background poll started")
            try? await Task.sleep(nanoseconds: 50_000_000)
            let countWhileBlocked = callCount.value
            assert(countWhileBlocked == 1, "Overlapping polls suppressed while first poll in flight (count=\(countWhileBlocked))")

            gate.signal()
            let updated = await waitUntil { tm.powerState.lowPowerMode == true }
            assert(updated, "powerState updated on MainActor after background poll completed")

            await MainActor.run {
                tm.schedulePowerStateRefresh(isOnAc: true)
            }
            let secondRan = await waitUntil { callCount.value == 2 }
            assert(secondRan, "Subsequent poll runs after previous poll completed")
        }

        // Test 2: Stale poll result cannot overwrite newer power operation state
        do {
            print("\n[Test 2] Stale poll result rejection")
            let pollStarted = LockedValue(false)
            let pollRelease = DispatchSemaphore(value: 0)
            let pollIndex = LockedValue(0)

            let tm = await makeFixture(
                liveStateReader: { _ in
                    let idx = pollIndex.withLock { p -> Int in
                        p += 1
                        return p
                    }
                    if idx == 1 {
                        pollStarted.withLock { $0 = true }
                        pollRelease.wait()
                        return LivePowerState(
                            lowPowerMode: false,
                            powerNap: true,
                            tcpKeepAlive: true,
                            proximityWake: true,
                            caffeinateActive: false,
                            detectedModeLabel: "STALE_POLL",
                            summaryDetail: "STALE"
                        )
                    }
                    return LivePowerState(
                        lowPowerMode: true,
                        powerNap: false,
                        tcpKeepAlive: false,
                        proximityWake: false,
                        caffeinateActive: false,
                        detectedModeLabel: "NEW_APPLIED_STATE",
                        summaryDetail: "NEW"
                    )
                },
                presetApplier: { _, _ in
                    (true, "Applied Ultra")
                }
            )

            await MainActor.run {
                tm.schedulePowerStateRefresh(isOnAc: true)
            }
            _ = await waitUntil { pollStarted.value }

            let preset = PowerPresetConfig(id: "ultrasave", name: "Ultra", subtitle: "", lowPowerMode: true, powerNap: false, preventSleepOnAC: false, autoCleanRamThreshold: 72)
            await MainActor.run {
                tm.applyPreset(preset)
            }
            let appliedDone = await waitUntil { !tm.isPowerOperationInProgress }
            assert(appliedDone, "applyPreset completed")
            let labelAfterApply = await MainActor.run { tm.powerState.detectedModeLabel }
            assert(labelAfterApply == "NEW_APPLIED_STATE", "State after applyPreset is NEW_APPLIED_STATE")

            pollRelease.signal()
            try? await Task.sleep(nanoseconds: 100_000_000)
            let labelAfterStale = await MainActor.run { tm.powerState.detectedModeLabel }
            assert(labelAfterStale == "NEW_APPLIED_STATE", "Stale poll result did not overwrite newer state (label=\(labelAfterStale))")
        }

        // Test 3: Duplicate apply/restore operations are guarded and non-blocking
        do {
            print("\n[Test 3] Serialized apply/restore & duplicate guard")
            let opStarted = LockedValue(false)
            let opRelease = DispatchSemaphore(value: 0)
            let applyCount = LockedValue(0)
            let restoreCount = LockedValue(0)
            let notifications = LockedValue([String]())

            let tm = await makeFixture(
                presetApplier: { preset, _ in
                    applyCount.withLock { $0 += 1 }
                    opStarted.withLock { $0 = true }
                    opRelease.wait()
                    return (true, "Applied \(preset.name)")
                },
                powerRestorer: { _ in
                    restoreCount.withLock { $0 += 1 }
                    return (true, "Restored")
                },
                notifier: { title, msg in
                    notifications.withLock { $0.append("\(title): \(msg)") }
                }
            )

            let preset = PowerPresetConfig(id: "sweet", name: "Balanced", subtitle: "", lowPowerMode: false, powerNap: false, preventSleepOnAC: false, autoCleanRamThreshold: 78)
            let t0 = Date()
            let busyDuringOp = await MainActor.run { () -> Bool in
                tm.applyPreset(preset)
                let busy = tm.isPowerOperationInProgress
                tm.applyUltraPowerSave()
                tm.restorePowerSettings()
                return busy
            }
            let elapsed = Date().timeIntervalSince(t0)
            assert(elapsed < 0.2, "applyPreset returned immediately on MainActor")
            assert(busyDuringOp, "isPowerOperationInProgress is true immediately after triggering applyPreset")

            _ = await waitUntil { opStarted.value }
            opRelease.signal()

            let finished = await waitUntil { !tm.isPowerOperationInProgress }
            assert(finished, "isPowerOperationInProgress reset to false on completion")
            let finalApplyCount = applyCount.value
            let finalRestoreCount = restoreCount.value
            assert(finalApplyCount == 1 && finalRestoreCount == 0, "Duplicate operations blocked while in progress (apply=\(finalApplyCount), restore=\(finalRestoreCount))")
            let banner = await MainActor.run { tm.statusBanner }
            assert(banner == "Applied Balanced", "statusBanner updated to success message")
            assert(notifications.value.count == 1, "Notifier called once on success")
        }

        // Test 4: Failure propagation to UI state
        do {
            print("\n[Test 4] Failure propagation to UI state")
            let notified = LockedValue(false)
            let tm = await makeFixture(
                powerRestorer: { _ in
                    (false, "Pemulihan gagal: permission denied")
                },
                notifier: { _, _ in
                    notified.withLock { $0 = true }
                }
            )

            await MainActor.run {
                tm.restorePowerSettings()
            }
            let finished = await waitUntil { !tm.isPowerOperationInProgress }
            assert(finished, "Failure operation completed and cleared in-progress flag")
            let banner = await MainActor.run { tm.statusBanner }
            assert(banner == "Pemulihan gagal: permission denied", "Failure message propagated to statusBanner")
            assert(!notified.value, "Notifier not called on failure")
        }

        // Test 5: PowerTuner operationLock serializes concurrent apply/restore calls
        do {
            print("\n[Test 5] PowerTuner concurrent apply/restore serialization")
            let tmpDir = FileManager.default.temporaryDirectory.appendingPathComponent("ATunnerPhase62ATest_\(UUID().uuidString)")
            try? FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
            defer { try? FileManager.default.removeItem(at: tmpDir) }
            let snapURL = tmpDir.appendingPathComponent("snapshot.json")

            let activeCounts = LockedValue((active: 0, maxConcurrent: 0))

            let tuner = PowerTuner(
                snapshotFileURL: snapURL,
                adminExecutor: { _ in
                    activeCounts.withLock {
                        $0.active += 1
                        if $0.active > $0.maxConcurrent {
                            $0.maxConcurrent = $0.active
                        }
                    }
                    Thread.sleep(forTimeInterval: 0.05)
                    activeCounts.withLock {
                        $0.active -= 1
                    }
                    return (true, "ok")
                },
                pmsetReader: {
                    PowerSettingsSnapshot(
                        battery: PmsetSectionValues(lowPowerMode: 0, powerNap: 0, tcpKeepAlive: 1, proximityWake: 1),
                        ac: PmsetSectionValues(lowPowerMode: 0, powerNap: 1, tcpKeepAlive: 1, proximityWake: 1),
                        restorationCompleted: nil
                    )
                },
                caffeinateStarter: { (true, nil) },
                caffeinateStopper: { }
            )

            let caps = makeCapabilities(lpmEnabled: false)
            let preset = PowerPresetConfig(id: "ultrasave", name: "Ultra", subtitle: "", lowPowerMode: true, powerNap: false, preventSleepOnAC: false, autoCleanRamThreshold: 72)

            await withTaskGroup(of: Void.self) { group in
                for _ in 0..<4 {
                    group.addTask {
                        _ = tuner.applyPreset(preset, capabilities: caps)
                    }
                }
            }

            let maxConcurrent = activeCounts.value.maxConcurrent
            assert(maxConcurrent == 1, "PowerTuner serialized concurrent adminExecutor calls (maxConcurrent=\(maxConcurrent))")
        }

        // Test 6: stopMonitoring() while a power-state poll is in flight
        do {
            print("\n[Test 6] stopMonitoring() discards in-flight poll and does not restart polling")
            let pollStarted = LockedValue(false)
            let pollFinished = LockedValue(false)
            let pollGate = DispatchSemaphore(value: 0)
            let pollCount = LockedValue(0)

            let tm = await makeFixture(liveStateReader: { _ in
                pollCount.withLock { $0 += 1 }
                pollStarted.withLock { $0 = true }
                pollGate.wait()
                pollFinished.withLock { $0 = true }
                return LivePowerState(
                    lowPowerMode: true,
                    powerNap: false,
                    tcpKeepAlive: false,
                    proximityWake: false,
                    caffeinateActive: false,
                    detectedModeLabel: "STALE_AFTER_STOP",
                    summaryDetail: "LPM: ON"
                )
            })

            await MainActor.run {
                tm.startMonitoring()
                tm.schedulePowerStateRefresh(isOnAc: true)
            }

            let didStart = await waitUntil { pollStarted.value }
            assert(didStart, "In-flight poll started while monitoring active")

            await MainActor.run {
                tm.stopMonitoring()
            }
            pollGate.signal()

            let didFinish = await waitUntil { pollFinished.value }
            assert(didFinish, "In-flight poll finished after stopMonitoring()")

            // Allow MainActor Task from poll completion to drain deterministically via MainActor hop
            await MainActor.run { }
            let finalLabel = await MainActor.run { tm.powerState.detectedModeLabel }
            assert(finalLabel == "Balanced (AC)", "Stale poll after stopMonitoring() did not overwrite powerState (label=\(finalLabel))")
            assert(pollCount.value == 1, "Polling did not restart after stopMonitoring() (pollCount=\(pollCount.value))")
        }

        // Test 7: applyUltraPowerSave() background execution, duplicate rejection, and failure propagation
        do {
            print("\n[Test 7] applyUltraPowerSave() background dispatch, duplicate guard & failure propagation")
            let opStarted = LockedValue(false)
            let opGate = DispatchSemaphore(value: 0)
            let ranOffMainThread = LockedValue(false)
            let ultraCount = LockedValue(0)
            let presetCount = LockedValue(0)
            let restoreCount = LockedValue(0)
            let notifications = LockedValue([String]())

            let tm = await makeFixture(
                liveStateReader: { _ in
                    LivePowerState(
                        lowPowerMode: true,
                        powerNap: false,
                        tcpKeepAlive: false,
                        proximityWake: false,
                        caffeinateActive: false,
                        detectedModeLabel: "Ultra Efficient — Sequoia",
                        summaryDetail: "LPM: ON"
                    )
                },
                presetApplier: { _, _ in
                    presetCount.withLock { $0 += 1 }
                    return (true, "Preset")
                },
                ultraApplier: { _ in
                    ultraCount.withLock { $0 += 1 }
                    ranOffMainThread.withLock { $0 = !Thread.isMainThread }
                    opStarted.withLock { $0 = true }
                    opGate.wait()
                    return (true, "Ultra applied")
                },
                powerRestorer: { _ in
                    restoreCount.withLock { $0 += 1 }
                    return (true, "Restored")
                },
                notifier: { title, msg in
                    notifications.withLock { $0.append("\(title): \(msg)") }
                }
            )

            let preset = PowerPresetConfig(id: "sweet", name: "Balanced", subtitle: "", lowPowerMode: false, powerNap: false, preventSleepOnAC: false, autoCleanRamThreshold: 78)
            let busyDuringOp = await MainActor.run { () -> Bool in
                tm.applyUltraPowerSave()
                let busy = tm.isPowerOperationInProgress
                tm.applyUltraPowerSave()
                tm.applyPreset(preset)
                tm.restorePowerSettings()
                return busy
            }
            assert(busyDuringOp, "applyUltraPowerSave sets isPowerOperationInProgress immediately on MainActor")

            let started = await waitUntil { opStarted.value }
            assert(started, "ultraApplier started on background queue")
            assert(ranOffMainThread.value, "ultraApplier executed off MainThread")

            opGate.signal()
            let completed = await waitUntil { !tm.isPowerOperationInProgress }
            assert(completed, "applyUltraPowerSave cleared isPowerOperationInProgress on completion")

            let (label, banner) = await MainActor.run { (tm.powerState.detectedModeLabel, tm.statusBanner) }
            assert(label == "Ultra Efficient — Sequoia", "powerState updated on MainActor after applyUltraPowerSave")
            assert(banner == "Ultra applied", "statusBanner updated on MainActor after applyUltraPowerSave")
            assert(ultraCount.value == 1 && presetCount.value == 0 && restoreCount.value == 0, "Duplicate operations rejected while applyUltraPowerSave active")
            assert(notifications.value.count == 1, "Notifier called once on applyUltraPowerSave success")

            // Failure propagation for applyUltraPowerSave
            let failNotified = LockedValue(false)
            let tmFail = await makeFixture(
                ultraApplier: { _ in
                    (false, "Ultra gagal: admin cancelled")
                },
                notifier: { _, _ in
                    failNotified.withLock { $0 = true }
                }
            )
            await MainActor.run {
                tmFail.applyUltraPowerSave()
            }
            let failDone = await waitUntil { !tmFail.isPowerOperationInProgress }
            assert(failDone, "Failed applyUltraPowerSave cleared isPowerOperationInProgress")
            let failBanner = await MainActor.run { tmFail.statusBanner }
            assert(failBanner == "Ultra gagal: admin cancelled", "applyUltraPowerSave failure propagated to statusBanner")
            assert(!failNotified.value, "Notifier not called when applyUltraPowerSave fails")
        }

        // Test 8: Startup initialization off MainActor, UI gating & duplicate prevention
        do {
            print("\n[Test 8] Asynchronous startup initialization, UI gating & duplicate prevention")
            let startupStarted = LockedValue(false)
            let startupGate = DispatchSemaphore(value: 0)
            let startupCount = LockedValue(0)
            let applyCount = LockedValue(0)

            let tm = await makeFixture(
                isStartupInitialized: false,
                hardwareDetector: {
                    startupCount.withLock { $0 += 1 }
                    startupStarted.withLock { $0 = true }
                    startupGate.wait()
                    return HardwareProfile(
                        manufacturer: "Apple Inc.",
                        modelIdentifier: "MacBookPro15,2",
                        osVersion: "macOS 15.8.3",
                        architecture: "x86_64",
                        cpuName: "Intel Core i7-8650U",
                        physicalCores: 4,
                        logicalProcessors: 8,
                        totalRamGB: 16.0,
                        gpuSummary: "Intel UHD 620 (Detected)",
                        baseFreqGhz: 1.9,
                        isAppleSilicon: false
                    )
                },
                healthAuditor: { _ in
                    HardwareHealthReport(
                        healthScore: 88,
                        batteryHealthPercent: 90,
                        batteryCycleCount: 200,
                        batteryCondition: "Normal",
                        thermalDiagnostic: "Nominal",
                        thermalAdvice: "OK",
                        diskFreeGB: 100.0,
                        diskTotalGB: 256.0,
                        userCacheSizeMB: 120.0
                    )
                },
                liveStateReader: { _ in
                    LivePowerState(
                        lowPowerMode: true,
                        powerNap: false,
                        tcpKeepAlive: false,
                        proximityWake: false,
                        caffeinateActive: false,
                        detectedModeLabel: "STARTUP_DETECTED_STATE",
                        summaryDetail: "LPM: ON"
                    )
                },
                presetApplier: { preset, _ in
                    applyCount.withLock { $0 += 1 }
                    return (true, "Applied \(preset.name)")
                }
            )

            let preset = PowerPresetConfig(id: "sweet", name: "Balanced", subtitle: "", lowPowerMode: false, powerNap: false, preventSleepOnAC: false, autoCleanRamThreshold: 78)
            let (disabledBefore, t0Elapsed) = await MainActor.run { () -> (Bool, TimeInterval) in
                let disabled = tm.arePowerControlsDisabled
                tm.applyPreset(preset)
                let t0 = Date()
                tm.performStartupInitialization()
                tm.performStartupInitialization()
                return (disabled, Date().timeIntervalSince(t0))
            }
            assert(disabledBefore, "Power controls are disabled before startup initialization completes")
            assert(applyCount.value == 0, "applyPreset rejected before startup initialization completes")
            assert(t0Elapsed < 0.2, "performStartupInitialization returned immediately on MainActor (\(String(format: "%.3f", t0Elapsed))s)")

            let didStart = await waitUntil { startupStarted.value }
            assert(didStart, "Background startup initialization started")
            assert(startupCount.value == 1, "Duplicate startup initialization requests suppressed (count=\(startupCount.value))")

            startupGate.signal()
            let initialized = await waitUntil { tm.isStartupInitialized }
            assert(initialized, "isStartupInitialized became true after async completion")

            let (disabledAfter, gpu, score, label) = await MainActor.run {
                (tm.arePowerControlsDisabled, tm.hardware.gpuSummary, tm.healthReport.healthScore, tm.powerState.detectedModeLabel)
            }
            assert(!disabledAfter, "Power controls enabled after startup initialization")
            assert(gpu == "Intel UHD 620 (Detected)", "Hardware profile updated on MainActor")
            assert(score == 88, "Health report updated on MainActor")
            assert(label == "STARTUP_DETECTED_STATE", "Power state updated on MainActor")
        }

        // Test 9: stopMonitoring() rejects stale in-flight startup result
        do {
            print("\n[Test 9] stopMonitoring() rejects stale startup result")
            let startupStarted = LockedValue(false)
            let startupFinished = LockedValue(false)
            let startupGate = DispatchSemaphore(value: 0)

            let tm = await makeFixture(
                isStartupInitialized: false,
                hardwareDetector: {
                    startupStarted.withLock { $0 = true }
                    startupGate.wait()
                    startupFinished.withLock { $0 = true }
                    return HardwareProfile(
                        manufacturer: "Apple Inc.",
                        modelIdentifier: "STALE_HW",
                        osVersion: "macOS 15.8.3",
                        architecture: "x86_64",
                        cpuName: "Intel Core i7-8650U",
                        physicalCores: 4,
                        logicalProcessors: 8,
                        totalRamGB: 16.0,
                        gpuSummary: "STALE_GPU",
                        baseFreqGhz: 1.9,
                        isAppleSilicon: false
                    )
                }
            )

            await MainActor.run {
                tm.performStartupInitialization()
            }
            let started = await waitUntil { startupStarted.value }
            assert(started, "Startup started before stopMonitoring()")

            await MainActor.run {
                tm.stopMonitoring()
            }
            startupGate.signal()
            let finished = await waitUntil { startupFinished.value }
            assert(finished, "Background startup closure finished")

            await MainActor.run { }
            let (isInit, gpu) = await MainActor.run { (tm.isStartupInitialized, tm.hardware.gpuSummary) }
            assert(!isInit && gpu != "STALE_GPU", "Stale startup result rejected after stopMonitoring()")
        }

        // Test 10: Asynchronous battery fallback, explicit unknown state, duplicate prevention, caching & stopMonitoring() rejection
        do {
            print("\n[Test 10] Explicit unknown state, async battery fallback, duplicate prevention & stopMonitoring()")
            let fallbackStarted = LockedValue(false)
            let fallbackGate = DispatchSemaphore(value: 0)
            let fallbackCount = LockedValue(0)

            let monitor = CpuMonitor(baseGhz: 1.9, iokitPowerReader: { nil })
            let initialSample = monitor.sample(lowPowerMode: false, allowSynchronousFallback: false)
            assert(!initialSample.isPowerSourceKnown, "No-cache fallback returns explicit .unknown state")
            assert(initialSample.batteryPercent == nil && !initialSample.isOnAc && !initialSample.isCharging, "Unknown state does not fabricate AC/100%/charging")

            let tm = await makeFixture(
                batteryFallbackTTL: 60.0,
                cpuMonitor: monitor,
                batteryFallbackReader: {
                    fallbackCount.withLock { $0 += 1 }
                    fallbackStarted.withLock { $0 = true }
                    fallbackGate.wait()
                    return .battery(batteryPercent: 64)
                }
            )

            let elapsed = await MainActor.run { () -> TimeInterval in
                let t0 = Date()
                tm.tick()
                tm.tick()
                tm.tick()
                return Date().timeIntervalSince(t0)
            }
            assert(elapsed < 0.2, "tick() with unavailable IOKit returned immediately on MainActor (\(String(format: "%.3f", elapsed))s)")
            let unknownDuringWait = await MainActor.run { tm.cpuSample.powerSource == .unknown }
            assert(unknownDuringWait, "cpuSample.powerSource remains .unknown while fallback is in flight")

            let didStart = await waitUntil { fallbackStarted.value }
            assert(didStart, "Async battery fallback started")
            assert(fallbackCount.value == 1, "Duplicate battery fallback suppressed while in flight (count=\(fallbackCount.value))")

            fallbackGate.signal()
            let updated = await waitUntil { tm.cpuSample.powerSource == .battery(batteryPercent: 64) }
            assert(updated, "cpuSample updated on MainActor from async battery fallback")

            // Subsequent tick within TTL uses cached fallback without launching another subprocess
            await MainActor.run {
                tm.tick()
            }
            await MainActor.run { }
            assert(fallbackCount.value == 1, "Cached battery fallback reused within TTL (count=\(fallbackCount.value))")

            // Test stopMonitoring() rejects stale battery fallback
            let staleStarted = LockedValue(false)
            let staleFinished = LockedValue(false)
            let staleGate = DispatchSemaphore(value: 0)
            let tmStop = await makeFixture(
                batteryFallbackTTL: 60.0,
                cpuMonitor: CpuMonitor(baseGhz: 1.9, iokitPowerReader: { nil }),
                batteryFallbackReader: {
                    staleStarted.withLock { $0 = true }
                    staleGate.wait()
                    staleFinished.withLock { $0 = true }
                    return .battery(batteryPercent: 12)
                }
            )
            await MainActor.run {
                tmStop.tick()
            }
            _ = await waitUntil { staleStarted.value }
            await MainActor.run {
                tmStop.stopMonitoring()
            }
            staleGate.signal()
            _ = await waitUntil { staleFinished.value }
            await MainActor.run { }
            let srcAfterStop = await MainActor.run { tmStop.cpuSample.powerSource }
            assert(srcAfterStop == .unknown, "Stale battery fallback rejected after stopMonitoring() (src=\(srcAfterStop))")
        }

        // Test 11: pmset -g batt validation (exit codes, timeouts, malformed output, out-of-range %)
        do {
            print("\n[Test 11] pmset -g batt validation & parsing")
            let nonZero = CpuMonitor.parsePmsetBatt(ManagedProcessResult(exitCode: 1, stdout: "Now drawing from 'AC Power'\n -InternalBattery-0\t88%; charging;", stderr: "err", reason: .exited(1)))
            assert(nonZero == nil, "Non-zero exit rejected")

            let timedOut = CpuMonitor.parsePmsetBatt(ManagedProcessResult(exitCode: -1, stdout: "Now drawing from 'AC Power'\n 88%;", stderr: "", reason: .timedOut))
            assert(timedOut == nil, "Timed-out pmset rejected")

            let cancelled = CpuMonitor.parsePmsetBatt(ManagedProcessResult(exitCode: -1, stdout: "Now drawing from 'AC Power'\n 88%;", stderr: "", reason: .cancelled))
            assert(cancelled == nil, "Cancelled pmset rejected")

            let launchFailed = CpuMonitor.parsePmsetBatt(ManagedProcessResult(exitCode: -1, stdout: "", stderr: "not found", reason: .launchFailed("not found")))
            assert(launchFailed == nil, "Launch failure rejected")

            let emptyOut = CpuMonitor.parsePmsetBatt(ManagedProcessResult(exitCode: 0, stdout: "   \n ", stderr: "", reason: .exited(0)))
            assert(emptyOut == nil, "Empty pmset output rejected")

            let malformed = CpuMonitor.parsePmsetBatt(ManagedProcessResult(exitCode: 0, stdout: "No power source header 88%", stderr: "", reason: .exited(0)))
            assert(malformed == nil, "Malformed pmset output without AC/Battery header rejected")

            let negativePct = CpuMonitor.parsePmsetBatt(ManagedProcessResult(exitCode: 0, stdout: "Now drawing from 'Battery Power'\n -InternalBattery-0\t-5%; discharging;", stderr: "", reason: .exited(0)))
            assert(negativePct == nil, "Negative percentage (-5%) rejected")

            let over100Pct = CpuMonitor.parsePmsetBatt(ManagedProcessResult(exitCode: 0, stdout: "Now drawing from 'AC Power'\n -InternalBattery-0\t105%; charging;", stderr: "", reason: .exited(0)))
            assert(over100Pct == nil, "Over-100% percentage (105%) rejected")

            let validAc = CpuMonitor.parsePmsetBatt(ManagedProcessResult(exitCode: 0, stdout: "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t88%; charging; 0:25 remaining", stderr: "", reason: .exited(0)))
            assert(validAc == .ac(batteryPercent: 88, isCharging: true), "Valid AC charging parsed correctly")

            let validAcNotCharging = CpuMonitor.parsePmsetBatt(ManagedProcessResult(exitCode: 0, stdout: "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t80%; AC attached; not charging;", stderr: "", reason: .exited(0)))
            assert(validAcNotCharging == .ac(batteryPercent: 80, isCharging: false), "Valid AC not charging parsed correctly")

            let validBatt = CpuMonitor.parsePmsetBatt(ManagedProcessResult(exitCode: 0, stdout: "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t45%; discharging; 2:10 remaining", stderr: "", reason: .exited(0)))
            assert(validBatt == .battery(batteryPercent: 45), "Valid Battery discharging parsed correctly")
        }

        // Test 12: Failed fallback does not poison cache or TTL, and subsequent valid fallback succeeds
        do {
            print("\n[Test 12] Failed fallback recovery without cache/TTL poisoning")
            let callCount = LockedValue(0)
            let tm = await makeFixture(
                batteryFallbackTTL: 60.0,
                cpuMonitor: CpuMonitor(baseGhz: 1.9, iokitPowerReader: { nil }),
                batteryFallbackReader: {
                    let idx = callCount.withLock { c -> Int in
                        c += 1
                        return c
                    }
                    return idx == 1 ? nil : .ac(batteryPercent: 77, isCharging: true)
                }
            )

            await MainActor.run { tm.tick() }
            let firstDone = await waitUntil { callCount.value == 1 }
            assert(firstDone, "First (failing) fallback executed")
            await MainActor.run { }
            let stillUnknown = await MainActor.run { tm.cpuSample.powerSource == .unknown }
            assert(stillUnknown, "Failed fallback kept powerSource as .unknown")

            // Because failed fallback did not advance TTL, immediate next tick retries and succeeds
            await MainActor.run { tm.tick() }
            let recovered = await waitUntil { tm.cpuSample.powerSource == .ac(batteryPercent: 77, isCharging: true) }
            assert(recovered, "Subsequent valid fallback succeeded immediately after prior failure (calls=\(callCount.value))")
        }

        // Test 13: IOKit recovery invalidates an in-flight pmset fallback result
        do {
            print("\n[Test 13] IOKit recovery invalidates in-flight fallback")
            let iokitState = LockedValue<PowerSourceState?>(nil)
            let fallbackStarted = LockedValue(false)
            let fallbackFinished = LockedValue(false)
            let fallbackGate = DispatchSemaphore(value: 0)

            let monitor = CpuMonitor(baseGhz: 1.9, iokitPowerReader: { iokitState.value })
            let tm = await makeFixture(
                batteryFallbackTTL: 60.0,
                cpuMonitor: monitor,
                batteryFallbackReader: {
                    fallbackStarted.withLock { $0 = true }
                    fallbackGate.wait()
                    fallbackFinished.withLock { $0 = true }
                    return .battery(batteryPercent: 15)
                }
            )

            await MainActor.run { tm.tick() }
            _ = await waitUntil { fallbackStarted.value }

            // IOKit recovers on next tick while fallback is still blocked
            iokitState.withLock { $0 = .ac(batteryPercent: 91, isCharging: false) }
            await MainActor.run { tm.tick() }
            let iokitSample = await MainActor.run { tm.cpuSample.powerSource }
            assert(iokitSample == .ac(batteryPercent: 91, isCharging: false), "IOKit recovery updated cpuSample immediately")

            // Release stale fallback and verify it does not overwrite IOKit state
            fallbackGate.signal()
            _ = await waitUntil { fallbackFinished.value }
            await MainActor.run { }
            let afterStale = await MainActor.run { tm.cpuSample.powerSource }
            assert(afterStale == .ac(batteryPercent: 91, isCharging: false), "Stale fallback invalidated by IOKit recovery (src=\(afterStale))")
        }

        // Test 14: Monotonic TTL expiration triggers a new fallback request
        do {
            print("\n[Test 14] Monotonic TTL expiration triggers new fallback")
            let nowUptime = LockedValue<TimeInterval>(100.0)
            let fallbackCount = LockedValue(0)

            let tm = await makeFixture(
                batteryFallbackTTL: 10.0,
                uptimeProvider: { nowUptime.value },
                cpuMonitor: CpuMonitor(baseGhz: 1.9, iokitPowerReader: { nil }),
                batteryFallbackReader: {
                    let idx = fallbackCount.withLock { c -> Int in
                        c += 1
                        return c
                    }
                    return .battery(batteryPercent: idx == 1 ? 55 : 52)
                }
            )

            await MainActor.run { tm.tick() }
            let first = await waitUntil { tm.cpuSample.powerSource == .battery(batteryPercent: 55) }
            assert(first, "Initial fallback populated 55%")

            nowUptime.withLock { $0 = 109.0 } // 9s < 10s TTL
            await MainActor.run { tm.tick() }
            await MainActor.run { }
            assert(fallbackCount.value == 1, "Fallback not re-triggered before monotonic TTL expires")

            nowUptime.withLock { $0 = 110.5 } // 10.5s >= 10s TTL
            await MainActor.run { tm.tick() }
            let second = await waitUntil { tm.cpuSample.powerSource == .battery(batteryPercent: 52) }
            assert(second && fallbackCount.value == 2, "Fallback re-triggered after monotonic TTL expired (count=\(fallbackCount.value))")
        }

        // Test 15: Active startup subprocess cancelled by stopMonitoring(), then restart succeeds
        do {
            print("\n[Test 15] Active startup subprocess cancelled by stopMonitoring(), restart allowed")
            let startupStarted = LockedValue(false)
            let startupFinished = LockedValue(false)
            let startupResult = LockedValue<ManagedProcessResult?>(nil)
            let capturedHandle = LockedValue<ManagedProcessHandle?>(nil)
            let callCount = LockedValue(0)
            let restartGate = DispatchSemaphore(value: 0)

            let tm = await makeFixture(
                isStartupInitialized: false,
                managedHardwareDetector: { handle in
                    let idx = callCount.withLock { c -> Int in
                        c += 1
                        return c
                    }
                    if idx == 1 {
                        capturedHandle.withLock { $0 = handle }
                        startupStarted.withLock { $0 = true }
                        let res = ShellRunner.runManaged("/bin/sleep", arguments: ["5"], timeout: 5.0, handle: handle)
                        startupResult.withLock { $0 = res }
                        startupFinished.withLock { $0 = true }
                        return HardwareProfile(manufacturer: "Apple", modelIdentifier: "CANCELLED_HW", osVersion: "15", architecture: "x86_64", cpuName: "i7", physicalCores: 4, logicalProcessors: 8, totalRamGB: 16, gpuSummary: "CANCELLED_GPU", baseFreqGhz: 1.9, isAppleSilicon: false)
                    }
                    restartGate.wait()
                    return HardwareProfile(manufacturer: "Apple", modelIdentifier: "RESTART_HW", osVersion: "15", architecture: "x86_64", cpuName: "i7", physicalCores: 4, logicalProcessors: 8, totalRamGB: 16, gpuSummary: "RESTART_GPU", baseFreqGhz: 1.9, isAppleSilicon: false)
                }
            )

            await MainActor.run { tm.performStartupInitialization() }
            _ = await waitUntil { startupStarted.value }
            let countWhileActive = await MainActor.run { tm.activeManagedProcessCount }
            assert(countWhileActive == 1, "Active startup handle registered (count=\(countWhileActive))")

            let stopElapsed = await MainActor.run { () -> TimeInterval in
                let t0 = Date()
                tm.stopMonitoring()
                tm.stopMonitoring() // repeated stop is safe
                return Date().timeIntervalSince(t0)
            }
            assert(stopElapsed < 0.2, "stopMonitoring() returned immediately without blocking MainActor (\(String(format: "%.3f", stopElapsed))s)")
            assert(capturedHandle.value?.isCancelled == true, "Startup ManagedProcessHandle was cancelled")

            let finished = await waitUntil { startupFinished.value }
            assert(finished, "Cancelled startup subprocess exited promptly")
            assert(startupResult.value?.reason == .cancelled, "Startup subprocess returned .cancelled")
            let countAfterStop = await MainActor.run { tm.activeManagedProcessCount }
            assert(countAfterStop == 0, "Registry cleared after cancelled startup completion (count=\(countAfterStop))")

            // Restart allows new startup work
            await MainActor.run { tm.performStartupInitialization() }
            restartGate.signal()
            let restarted = await waitUntil { tm.isStartupInitialized }
            let gpuAfterRestart = await MainActor.run { tm.hardware.gpuSummary }
            assert(restarted && gpuAfterRestart == "RESTART_GPU", "Restart after stopMonitoring() completed new startup work (gpu=\(gpuAfterRestart))")
        }

        // Test 16: Active battery fallback subprocess cancelled by stopMonitoring()
        do {
            print("\n[Test 16] Active battery fallback subprocess cancelled by stopMonitoring()")
            let started = LockedValue(false)
            let finished = LockedValue(false)
            let fallbackRes = LockedValue<ManagedProcessResult?>(nil)

            let tm = await makeFixture(
                batteryFallbackTTL: 60.0,
                cpuMonitor: CpuMonitor(baseGhz: 1.9, iokitPowerReader: { nil }),
                managedBatteryFallbackReader: { handle in
                    started.withLock { $0 = true }
                    let res = ShellRunner.runManaged("/bin/sleep", arguments: ["5"], timeout: 5.0, handle: handle)
                    fallbackRes.withLock { $0 = res }
                    finished.withLock { $0 = true }
                    return .battery(batteryPercent: 33)
                }
            )

            await MainActor.run { tm.tick() }
            _ = await waitUntil { started.value }
            await MainActor.run { tm.stopMonitoring() }

            let done = await waitUntil { finished.value }
            assert(done, "Cancelled battery fallback subprocess exited promptly")
            assert(fallbackRes.value?.reason == .cancelled, "Battery fallback subprocess returned .cancelled")
            await MainActor.run { }
            let (src, count) = await MainActor.run { (tm.cpuSample.powerSource, tm.activeManagedProcessCount) }
            assert(src == .unknown && count == 0, "Stale cancelled fallback did not overwrite .unknown and registry is empty (count=\(count))")
        }

        // Test 17: Active power poll subprocess cancelled by stopMonitoring() & restart allowed
        do {
            print("\n[Test 17] Active power poll subprocess cancelled by stopMonitoring()")
            let started = LockedValue(false)
            let finished = LockedValue(false)
            let pollRes = LockedValue<ManagedProcessResult?>(nil)
            let pollCount = LockedValue(0)

            let tm = await makeFixture(
                managedLiveStateReader: { _, handle in
                    let idx = pollCount.withLock { c -> Int in
                        c += 1
                        return c
                    }
                    if idx == 1 {
                        started.withLock { $0 = true }
                        let res = ShellRunner.runManaged("/bin/sleep", arguments: ["5"], timeout: 5.0, handle: handle)
                        pollRes.withLock { $0 = res }
                        finished.withLock { $0 = true }
                        return LivePowerState(lowPowerMode: true, powerNap: false, tcpKeepAlive: false, proximityWake: false, caffeinateActive: false, detectedModeLabel: "STALE_CANCELLED_POLL", summaryDetail: "STALE")
                    }
                    return LivePowerState(lowPowerMode: true, powerNap: false, tcpKeepAlive: false, proximityWake: false, caffeinateActive: false, detectedModeLabel: "FRESH_POLL", summaryDetail: "FRESH")
                }
            )

            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: true) }
            _ = await waitUntil { started.value }
            await MainActor.run { tm.stopMonitoring() }

            let done = await waitUntil { finished.value }
            assert(done && pollRes.value?.reason == .cancelled, "Power poll subprocess cancelled promptly")
            await MainActor.run { }
            let labelAfterStop = await MainActor.run { tm.powerState.detectedModeLabel }
            assert(labelAfterStop == "Balanced (AC)", "Cancelled poll did not publish stale state")

            // Restart allows new poll
            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: true) }
            let restarted = await waitUntil { tm.powerState.detectedModeLabel == "FRESH_POLL" }
            let countAfter = await MainActor.run { tm.activeManagedProcessCount }
            assert(restarted && countAfter == 0, "New poll succeeded after stop and registry is empty (count=\(countAfter))")
        }

        // Test 18: Old completion cannot remove a newer handle from registry
        do {
            print("\n[Test 18] Old completion cannot remove a newer handle")
            let poll1Started = LockedValue(false)
            let poll1Gate = DispatchSemaphore(value: 0)
            let poll1Finished = LockedValue(false)
            let audit2Started = LockedValue(false)
            let audit2Gate = DispatchSemaphore(value: 0)

            let tm = await makeFixture(
                managedHealthAuditor: { _, _ in
                    audit2Started.withLock { $0 = true }
                    audit2Gate.wait()
                    return HardwareHealthReport(healthScore: 81, batteryHealthPercent: 90, batteryCycleCount: 100, batteryCondition: "Good", thermalDiagnostic: "Nominal", thermalAdvice: "OK", diskFreeGB: 100, diskTotalGB: 256, userCacheSizeMB: 10)
                },
                managedLiveStateReader: { _, _ in
                    poll1Started.withLock { $0 = true }
                    poll1Gate.wait()
                    poll1Finished.withLock { $0 = true }
                    return LivePowerState(lowPowerMode: false, powerNap: true, tcpKeepAlive: true, proximityWake: true, caffeinateActive: false, detectedModeLabel: "POLL1", summaryDetail: "1")
                }
            )

            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: true) }
            _ = await waitUntil { poll1Started.value }
            await MainActor.run { tm.stopMonitoring() }

            // Start an independent operation (health audit) while poll 1 is still blocked
            await MainActor.run { tm.refreshHealthAudit() }
            _ = await waitUntil { audit2Started.value }
            let countWithAudit2 = await MainActor.run { tm.activeManagedProcessCount }
            assert(countWithAudit2 == 1, "Health audit handle registered (count=\(countWithAudit2))")

            // Release poll 1; its defer unregister(token1) must NOT remove audit 2's handle
            poll1Gate.signal()
            _ = await waitUntil { poll1Finished.value }
            let countAfterPoll1 = await MainActor.run { tm.activeManagedProcessCount }
            assert(countAfterPoll1 == 1, "Old poll 1 completion did not remove newer health audit handle (count=\(countAfterPoll1))")

            audit2Gate.signal()
            let audit2Done = await waitUntil { tm.healthReport.healthScore == 81 && tm.activeManagedProcessCount == 0 }
            assert(audit2Done, "Health audit completed and registry returned to 0")
        }

        // Test 19: Active health audit cancelled by stopMonitoring()
        do {
            print("\n[Test 19] Active health audit cancelled by stopMonitoring()")
            let started = LockedValue(false)
            let finished = LockedValue(false)
            let capturedHandle = LockedValue<ManagedProcessHandle?>(nil)

            let tm = await makeFixture(
                managedHealthAuditor: { _, handle in
                    capturedHandle.withLock { $0 = handle }
                    started.withLock { $0 = true }
                    _ = ShellRunner.runManaged("/bin/sleep", arguments: ["5"], timeout: 5.0, handle: handle)
                    finished.withLock { $0 = true }
                    return HardwareHealthReport(healthScore: 11, batteryHealthPercent: 50, batteryCycleCount: 999, batteryCondition: "STALE", thermalDiagnostic: "STALE", thermalAdvice: "STALE", diskFreeGB: 1, diskTotalGB: 10, userCacheSizeMB: 1)
                }
            )

            await MainActor.run { tm.refreshHealthAudit() }
            _ = await waitUntil { started.value }
            await MainActor.run { tm.stopMonitoring() }

            _ = await waitUntil { finished.value }
            await MainActor.run { }
            let (score, count) = await MainActor.run { (tm.healthReport.healthScore, tm.activeManagedProcessCount) }
            assert(capturedHandle.value?.isCancelled == true, "Health audit handle was cancelled")
            assert(score == 95 && count == 0, "Cancelled health audit did not overwrite healthReport and registry is empty (score=\(score), count=\(count))")
        }

        // Test 20: PowerCapabilities.detect(handle:) forwards handle to ShellRunner.runManaged
        do {
            print("\n[Test 20] PowerCapabilities.detect(handle:) forwards ManagedProcessHandle")
            let preCancelled = ManagedProcessHandle()
            preCancelled.cancel()
            let t0 = Date()
            let caps = PowerCapabilities.detect(handle: preCancelled)
            let elapsed = Date().timeIntervalSince(t0)
            assert(elapsed < 0.2, "Pre-cancelled PowerCapabilities.detect returned immediately without running pmset (\(String(format: "%.3f", elapsed))s)")
            assert(!caps.supportsLowPowerMode && !caps.supportsPowerNap && !caps.supportsTcpKeepAlive && !caps.supportsProximityWake, "Pre-cancelled PowerCapabilities.detect returned empty pmset capability flags")
        }

        // Test 21: PowerTuner.detectLiveState(isOnAc:handle:) forwards handle & cancels controlled subprocess via stopMonitoring()
        do {
            print("\n[Test 21] PowerTuner.detectLiveState(isOnAc:handle:) forwards handle & cancels on stopMonitoring()")
            let tmpDir = FileManager.default.temporaryDirectory.appendingPathComponent("ATunnerTest21_\(UUID().uuidString)")
            try? FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
            defer { try? FileManager.default.removeItem(at: tmpDir) }
            let snapURL = tmpDir.appendingPathComponent("snap.json")

            let readerStarted = LockedValue(false)
            let readerFinished = LockedValue(false)
            let readerResult = LockedValue<ManagedProcessResult?>(nil)
            let forwardedHandle = LockedValue<ManagedProcessHandle?>(nil)

            let tuner = PowerTuner(
                snapshotFileURL: snapURL,
                adminExecutor: { _ in (true, "ok") },
                managedPmsetReader: { handle in
                    forwardedHandle.withLock { $0 = handle }
                    readerStarted.withLock { $0 = true }
                    let res = ShellRunner.runManaged("/bin/sleep", arguments: ["5"], timeout: 5.0, handle: handle)
                    readerResult.withLock { $0 = res }
                    readerFinished.withLock { $0 = true }
                    return PowerSettingsSnapshot(
                        battery: PmsetSectionValues(lowPowerMode: 1, powerNap: 0, tcpKeepAlive: 0, proximityWake: 0),
                        ac: PmsetSectionValues(lowPowerMode: 1, powerNap: 0, tcpKeepAlive: 0, proximityWake: 0),
                        restorationCompleted: nil
                    )
                }
            )

            let tm = await makeFixture(
                managedLiveStateReader: { isOnAc, handle in
                    tuner.detectLiveState(isOnAc: isOnAc, handle: handle)
                }
            )

            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: true) }
            _ = await waitUntil { readerStarted.value }
            let activeCount = await MainActor.run { tm.activeManagedProcessCount }
            assert(activeCount == 1, "Polling handle registered (count=\(activeCount))")

            await MainActor.run { tm.stopMonitoring() }
            let finished = await waitUntil { readerFinished.value }
            assert(finished, "detectLiveState controlled subprocess exited promptly after stopMonitoring()")
            assert(forwardedHandle.value?.isCancelled == true, "Supplied ManagedProcessHandle was forwarded through detectLiveState and cancelled")
            assert(readerResult.value?.reason == .cancelled, "detectLiveState subprocess returned .cancelled")

            await MainActor.run { }
            let (label, countAfter) = await MainActor.run { (tm.powerState.detectedModeLabel, tm.activeManagedProcessCount) }
            assert(label == "Balanced (AC)" && countAfter == 0, "Cancelled detectLiveState did not publish stale state and registry cleared (label=\(label), count=\(countAfter))")
        }

        // Test 22: Cancelling startup during capabilitiesDetector cancels handle & clears registry
        do {
            print("\n[Test 22] Cancelling startup during capabilitiesDetector cancels handle & rejects stale state")
            let capStarted = LockedValue(false)
            let capFinished = LockedValue(false)
            let capRes = LockedValue<ManagedProcessResult?>(nil)
            let capturedHandle = LockedValue<ManagedProcessHandle?>(nil)

            let tm = await makeFixture(
                isStartupInitialized: false,
                managedCapabilitiesDetector: { handle in
                    capturedHandle.withLock { $0 = handle }
                    capStarted.withLock { $0 = true }
                    let res = ShellRunner.runManaged("/bin/sleep", arguments: ["5"], timeout: 5.0, handle: handle)
                    capRes.withLock { $0 = res }
                    capFinished.withLock { $0 = true }
                    return makeCapabilities(lpmEnabled: true)
                }
            )

            await MainActor.run { tm.performStartupInitialization() }
            _ = await waitUntil { capStarted.value }
            await MainActor.run { tm.stopMonitoring() }

            let finished = await waitUntil { capFinished.value }
            assert(finished, "capabilitiesDetector subprocess exited promptly on stopMonitoring()")
            assert(capturedHandle.value?.isCancelled == true && capRes.value?.reason == .cancelled, "capabilitiesDetector handle was cancelled")
            await MainActor.run { }
            let (isInit, countAfter) = await MainActor.run { (tm.isStartupInitialized, tm.activeManagedProcessCount) }
            assert(!isInit && countAfter == 0, "Cancelled startup did not mark initialized and registry cleared (count=\(countAfter))")
        }

        // Test 23: Immediate startMonitoring() while cancelled startup worker is still winding down
        do {
            print("\n[Test 23] Stop then immediate startMonitoring() defers startup until old worker completes")
            let w1Started = LockedValue(false)
            let w1Finished = LockedValue(false)
            let w1Gate = DispatchSemaphore(value: 0)
            let startupCount = LockedValue(0)
            let w1Handle = LockedValue<ManagedProcessHandle?>(nil)

            let tm = await makeFixture(
                isStartupInitialized: false,
                managedHardwareDetector: { handle in
                    let idx = startupCount.withLock { c -> Int in
                        c += 1
                        return c
                    }
                    if idx == 1 {
                        w1Handle.withLock { $0 = handle }
                        w1Started.withLock { $0 = true }
                        w1Gate.wait()
                        w1Finished.withLock { $0 = true }
                        return HardwareProfile(manufacturer: "Apple", modelIdentifier: "OLD", osVersion: "15", architecture: "x86_64", cpuName: "i7", physicalCores: 4, logicalProcessors: 8, totalRamGB: 16, gpuSummary: "OLD_GPU", baseFreqGhz: 1.9, isAppleSilicon: false)
                    }
                    return HardwareProfile(manufacturer: "Apple", modelIdentifier: "NEW", osVersion: "15", architecture: "x86_64", cpuName: "i7", physicalCores: 4, logicalProcessors: 8, totalRamGB: 16, gpuSummary: "NEW_GPU", baseFreqGhz: 1.9, isAppleSilicon: false)
                }
            )

            await MainActor.run { tm.performStartupInitialization() }
            _ = await waitUntil { w1Started.value }

            let restartElapsed = await MainActor.run { () -> TimeInterval in
                let t0 = Date()
                tm.stopMonitoring()
                tm.startMonitoring()
                return Date().timeIntervalSince(t0)
            }
            assert(restartElapsed < 0.2, "Stop + immediate startMonitoring() remained non-blocking on MainActor (\(String(format: "%.3f", restartElapsed))s)")
            assert(w1Handle.value?.isCancelled == true, "Old startup handle cancelled")
            assert(startupCount.value == 1, "No overlapping startup launched while old worker still winding down (count=\(startupCount.value))")

            w1Gate.signal()
            _ = await waitUntil { w1Finished.value }
            let deferredDone = await waitUntil { tm.isStartupInitialized && tm.hardware.gpuSummary == "NEW_GPU" }
            await MainActor.run { tm.stopMonitoring() }
            assert(deferredDone && startupCount.value == 2, "Deferred startup launched after old worker completed and published NEW_GPU (count=\(startupCount.value))")
        }

        // Test 24: stopMonitoring() invalidates a pending restart
        do {
            print("\n[Test 24] stopMonitoring() invalidates pending restart")
            let w1Started = LockedValue(false)
            let w1Finished = LockedValue(false)
            let w1Gate = DispatchSemaphore(value: 0)
            let startupCount = LockedValue(0)

            let tm = await makeFixture(
                isStartupInitialized: false,
                managedHardwareDetector: { _ in
                    startupCount.withLock { $0 += 1 }
                    w1Started.withLock { $0 = true }
                    w1Gate.wait()
                    w1Finished.withLock { $0 = true }
                    return HardwareProfile(manufacturer: "Apple", modelIdentifier: "OLD", osVersion: "15", architecture: "x86_64", cpuName: "i7", physicalCores: 4, logicalProcessors: 8, totalRamGB: 16, gpuSummary: "OLD_GPU", baseFreqGhz: 1.9, isAppleSilicon: false)
                }
            )

            await MainActor.run { tm.performStartupInitialization() }
            _ = await waitUntil { w1Started.value }

            await MainActor.run {
                tm.stopMonitoring()
                tm.startMonitoring()
                tm.stopMonitoring()
            }

            w1Gate.signal()
            _ = await waitUntil { w1Finished.value }
            await MainActor.run { }
            let isInit = await MainActor.run { tm.isStartupInitialized }
            assert(!isInit && startupCount.value == 1, "Second stopMonitoring() invalidated pending restart (count=\(startupCount.value), isInit=\(isInit))")
        }

        // Test 25: Immediate restart during a cancelled power poll
        do {
            print("\n[Test 25] Immediate restart during cancelled power poll")
            let p1Started = LockedValue(false)
            let p1Finished = LockedValue(false)
            let p1Gate = DispatchSemaphore(value: 0)
            let pollCount = LockedValue(0)

            let tm = await makeFixture(
                managedLiveStateReader: { _, _ in
                    let idx = pollCount.withLock { c -> Int in
                        c += 1
                        return c
                    }
                    if idx == 1 {
                        p1Started.withLock { $0 = true }
                        p1Gate.wait()
                        p1Finished.withLock { $0 = true }
                        return LivePowerState(lowPowerMode: false, powerNap: true, tcpKeepAlive: true, proximityWake: true, caffeinateActive: false, detectedModeLabel: "STALE_POLL1", summaryDetail: "1")
                    }
                    return LivePowerState(lowPowerMode: true, powerNap: false, tcpKeepAlive: false, proximityWake: false, caffeinateActive: false, detectedModeLabel: "FRESH_POLL2", summaryDetail: "2")
                }
            )

            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: true) }
            _ = await waitUntil { p1Started.value }

            await MainActor.run {
                tm.stopMonitoring()
                tm.schedulePowerStateRefresh(isOnAc: false)
            }
            assert(pollCount.value == 1, "No overlapping poll launched while poll 1 winding down")

            p1Gate.signal()
            _ = await waitUntil { p1Finished.value }
            let p2Done = await waitUntil { tm.powerState.detectedModeLabel == "FRESH_POLL2" }
            let activeCount = await MainActor.run { tm.activeManagedProcessCount }
            assert(p2Done && pollCount.value == 2 && activeCount == 0, "Deferred poll 2 ran after poll 1 finished and published FRESH_POLL2 (count=\(pollCount.value))")
        }

        // Test 26: Repeated stop/restart during battery fallback
        do {
            print("\n[Test 26] Repeated stop/restart during battery fallback")
            let f1Started = LockedValue(false)
            let f1Finished = LockedValue(false)
            let f1Gate = DispatchSemaphore(value: 0)
            let fallbackCount = LockedValue(0)

            let tm = await makeFixture(
                batteryFallbackTTL: 60.0,
                cpuMonitor: CpuMonitor(baseGhz: 1.9, iokitPowerReader: { nil }),
                managedBatteryFallbackReader: { _ in
                    let idx = fallbackCount.withLock { c -> Int in
                        c += 1
                        return c
                    }
                    if idx == 1 {
                        f1Started.withLock { $0 = true }
                        f1Gate.wait()
                        f1Finished.withLock { $0 = true }
                        return .battery(batteryPercent: 11)
                    }
                    return .battery(batteryPercent: 72)
                }
            )

            await MainActor.run { tm.tick() }
            _ = await waitUntil { f1Started.value }

            await MainActor.run {
                tm.stopMonitoring()
                tm.scheduleBatteryFallbackRefresh()
                tm.stopMonitoring()
                tm.scheduleBatteryFallbackRefresh()
            }

            f1Gate.signal()
            _ = await waitUntil { f1Finished.value }
            let f2Done = await waitUntil { tm.cpuSample.powerSource == .battery(batteryPercent: 72) }
            let activeCount = await MainActor.run { tm.activeManagedProcessCount }
            assert(f2Done && fallbackCount.value == 2 && activeCount == 0, "Deferred fallback 2 ran cleanly after repeated stop/restart (count=\(fallbackCount.value))")
        }

        // Test 27: IOKit recovery clears pending fallback restart & prevents deferred fallback
        do {
            print("\n[Test 27] IOKit recovery clears pending fallback restart")
            let iokitState = LockedValue<PowerSourceState?>(nil)
            let f1Started = LockedValue(false)
            let f1Finished = LockedValue(false)
            let f1Gate = DispatchSemaphore(value: 0)
            let fallbackCount = LockedValue(0)

            let monitor = CpuMonitor(baseGhz: 1.9, iokitPowerReader: { iokitState.value })
            let tm = await makeFixture(
                batteryFallbackTTL: 60.0,
                cpuMonitor: monitor,
                managedBatteryFallbackReader: { _ in
                    fallbackCount.withLock { $0 += 1 }
                    f1Started.withLock { $0 = true }
                    f1Gate.wait()
                    f1Finished.withLock { $0 = true }
                    return .battery(batteryPercent: 18)
                }
            )

            await MainActor.run { tm.tick() }
            _ = await waitUntil { f1Started.value }

            // Stop, schedule pending fallback restart, then IOKit recovers on tick() before f1 finishes
            await MainActor.run {
                tm.stopMonitoring()
                tm.scheduleBatteryFallbackRefresh(force: true)
                iokitState.withLock { $0 = .ac(batteryPercent: 94, isCharging: false) }
                tm.tick()
            }

            f1Gate.signal()
            _ = await waitUntil { f1Finished.value }
            await MainActor.run { }
            let src = await MainActor.run { tm.cpuSample.powerSource }
            assert(fallbackCount.value == 1, "IOKit recovery cleared pending fallback so f1 completion did not launch fallback 2 (count=\(fallbackCount.value))")
            assert(src == .ac(batteryPercent: 94, isCharging: false), "IOKit-derived state preserved (src=\(src))")
        }

        // Test 28: Deferred force: true preserved & non-forced request does not downgrade it
        do {
            print("\n[Test 28] Deferred force: true preserved across non-forced coalescing")
            let nowUptime = LockedValue<TimeInterval>(100.0)
            let f1Started = LockedValue(false)
            let f1Finished = LockedValue(false)
            let f1Gate = DispatchSemaphore(value: 0)
            let fallbackCount = LockedValue(0)
            let iokitState = LockedValue<PowerSourceState?>(.ac(batteryPercent: 90, isCharging: false))

            let monitor = CpuMonitor(baseGhz: 1.9, iokitPowerReader: { iokitState.value })
            let tm = await makeFixture(
                batteryFallbackTTL: 60.0,
                uptimeProvider: { nowUptime.value },
                cpuMonitor: monitor,
                managedBatteryFallbackReader: { _ in
                    let idx = fallbackCount.withLock { c -> Int in
                        c += 1
                        return c
                    }
                    if idx == 1 {
                        return .battery(batteryPercent: 50)
                    }
                    if idx == 2 {
                        f1Started.withLock { $0 = true }
                        f1Gate.wait()
                        f1Finished.withLock { $0 = true }
                        return .battery(batteryPercent: 49)
                    }
                    return .battery(batteryPercent: 48)
                }
            )

            // Populate lastBatteryFallbackUptime at 100.0s so TTL (60s) is active
            iokitState.withLock { $0 = nil }
            await MainActor.run { tm.tick() }
            _ = await waitUntil { tm.cpuSample.powerSource == .battery(batteryPercent: 50) }

            // Start a forced fallback at 105.0s, stop it, then defer force: true followed by force: false
            nowUptime.withLock { $0 = 105.0 }
            await MainActor.run { tm.scheduleBatteryFallbackRefresh(force: true) }
            _ = await waitUntil { f1Started.value }

            await MainActor.run {
                tm.stopMonitoring()
                tm.scheduleBatteryFallbackRefresh(force: true)
                tm.scheduleBatteryFallbackRefresh(force: false) // must NOT downgrade force: true
            }

            f1Gate.signal()
            _ = await waitUntil { f1Finished.value }
            let forcedRan = await waitUntil { tm.cpuSample.powerSource == .battery(batteryPercent: 48) }
            assert(forcedRan && fallbackCount.value == 3, "Deferred force: true bypassed TTL and was not downgraded by force: false (count=\(fallbackCount.value))")
        }

        // Test 29: stopMonitoring() clears pending forced fallback
        do {
            print("\n[Test 29] stopMonitoring() clears pending forced fallback")
            let f1Started = LockedValue(false)
            let f1Finished = LockedValue(false)
            let f1Gate = DispatchSemaphore(value: 0)
            let fallbackCount = LockedValue(0)

            let tm = await makeFixture(
                batteryFallbackTTL: 60.0,
                cpuMonitor: CpuMonitor(baseGhz: 1.9, iokitPowerReader: { nil }),
                managedBatteryFallbackReader: { _ in
                    fallbackCount.withLock { $0 += 1 }
                    f1Started.withLock { $0 = true }
                    f1Gate.wait()
                    f1Finished.withLock { $0 = true }
                    return .battery(batteryPercent: 40)
                }
            )

            await MainActor.run { tm.scheduleBatteryFallbackRefresh(force: true) }
            _ = await waitUntil { f1Started.value }

            await MainActor.run {
                tm.stopMonitoring()
                tm.scheduleBatteryFallbackRefresh(force: true)
                tm.stopMonitoring()
            }

            f1Gate.signal()
            _ = await waitUntil { f1Finished.value }
            await MainActor.run { }
            let finalSrc = await MainActor.run { tm.cpuSample.powerSource }
            assert(fallbackCount.value == 1 && finalSrc != .battery(batteryPercent: 40), "stopMonitoring() cleared pending forced fallback (count=\(fallbackCount.value), src=\(finalSrc))")
        }

        // Test 30: Power-state TTL suppression & AC/Battery transition bypass
        do {
            print("\n[Test 30] Power-state TTL suppression & AC/Battery transition bypass")
            let nowUptime = LockedValue<TimeInterval>(100.0)
            let pollCount = LockedValue(0)
            let tm = await makeFixture(
                powerStatePollTTL: 20.0,
                uptimeProvider: { nowUptime.value },
                liveStateReader: { isOnAc in
                    pollCount.withLock { $0 += 1 }
                    return LivePowerState(
                        lowPowerMode: false, powerNap: true, tcpKeepAlive: true, proximityWake: true,
                        caffeinateActive: false,
                        detectedModeLabel: isOnAc ? "Balanced (AC)" : "Balanced (Battery)",
                        summaryDetail: "LPM: OFF"
                    )
                }
            )

            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: true, force: false) }
            assert(await waitUntil { pollCount.value == 1 }, "Initial poll ran")

            // Within 20s TTL with same AC state -> suppressed
            nowUptime.withLock { $0 = 105.0 }
            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: true, force: false) }
            try? await Task.sleep(nanoseconds: 50_000_000)
            assert(pollCount.value == 1, "Same-AC poll within 20s TTL suppressed (count=\(pollCount.value))")

            // AC -> Battery transition -> bypasses TTL immediately
            nowUptime.withLock { $0 = 106.0 }
            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: false, force: false) }
            assert(await waitUntil { pollCount.value == 2 }, "AC->Battery transition bypassed TTL")

            // After 20s TTL expires -> non-forced poll runs again
            nowUptime.withLock { $0 = 127.0 }
            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: false, force: false) }
            assert(await waitUntil { pollCount.value == 3 }, "Poll ran after 20s TTL expired")
        }

        // Test 31: NSProcessInfoPowerStateDidChange immediate in-memory LPM update + forced pmset reconciliation
        do {
            print("\n[Test 31] NSProcessInfoPowerStateDidChange immediate LPM update & reconciliation")
            let nc = NotificationCenter()
            let lpmFlag = LockedValue(false)
            let pollGate = DispatchSemaphore(value: 0)
            let pollStarted = LockedValue(false)
            let pollCount = LockedValue(0)

            let tm = await makeFixture(
                powerStatePollTTL: 60.0,
                lowPowerModeProvider: { lpmFlag.value },
                notificationCenter: nc,
                liveStateReader: { _ in
                    let n = pollCount.withLock { c -> Int in c += 1; return c }
                    if n == 2 {
                        pollStarted.withLock { $0 = true }
                        pollGate.wait()
                    }
                    return LivePowerState(
                        lowPowerMode: lpmFlag.value, powerNap: !lpmFlag.value, tcpKeepAlive: true, proximityWake: true,
                        caffeinateActive: false,
                        detectedModeLabel: lpmFlag.value ? "Efficient (Low Power)" : "Balanced (AC)",
                        summaryDetail: "LPM: \(lpmFlag.value ? "ON" : "OFF")"
                    )
                }
            )

            await MainActor.run { tm.startMonitoring() }
            assert(await waitUntil { pollCount.value == 1 }, "Initial startup/poll ran")

            lpmFlag.withLock { $0 = true }
            nc.post(name: .NSProcessInfoPowerStateDidChange, object: nil)

            // Must update LPM in-memory immediately BEFORE pmset poll unblocks
            assert(await waitUntil { tm.powerState.lowPowerMode == true && pollStarted.value }, "LPM updated in-memory immediately while pmset reconciliation in flight")
            let napBeforePoll = await MainActor.run { tm.powerState.powerNap }
            assert(napBeforePoll == true, "powerNap remains prior value until pmset reconciles")

            pollGate.signal()
            assert(await waitUntil { tm.powerState.powerNap == false }, "Forced pmset reconciliation updated powerNap")
            await MainActor.run { tm.stopMonitoring() }
        }

        // Test 32: Force preservation across in-flight cancellation & non-forced coalescing
        do {
            print("\n[Test 32] Force preservation across cancelled power poll")
            let nowUptime = LockedValue<TimeInterval>(200.0)
            let p1Started = LockedValue(false)
            let p1Gate = DispatchSemaphore(value: 0)
            let p1Finished = LockedValue(false)
            let pollCount = LockedValue(0)

            let tm = await makeFixture(
                powerStatePollTTL: 60.0,
                uptimeProvider: { nowUptime.value },
                managedLiveStateReader: { isOnAc, _ in
                    let n = pollCount.withLock { c -> Int in c += 1; return c }
                    if n == 1 {
                        p1Started.withLock { $0 = true }
                        p1Gate.wait()
                        p1Finished.withLock { $0 = true }
                    }
                    return LivePowerState(
                        lowPowerMode: n == 2, powerNap: true, tcpKeepAlive: true, proximityWake: true,
                        caffeinateActive: false,
                        detectedModeLabel: n == 2 ? "RECONCILED_FORCED" : "OLD",
                        summaryDetail: "ok"
                    )
                }
            )

            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: true, force: true) }
            assert(await waitUntil { p1Started.value }, "Poll 1 started")

            await MainActor.run {
                tm.stopMonitoring()
                // Force=true followed by force=false while cancelled poll 1 is winding down
                tm.schedulePowerStateRefresh(isOnAc: true, force: true)
                tm.schedulePowerStateRefresh(isOnAc: true, force: false)
            }

            nowUptime.withLock { $0 = 201.0 }
            p1Gate.signal()
            assert(await waitUntil { p1Finished.value }, "Poll 1 finished")
            assert(await waitUntil { pollCount.value == 2 && tm.powerState.detectedModeLabel == "RECONCILED_FORCED" }, "Deferred forced poll ran and was not downgraded by force=false")
        }

        // Test 33: Observer cleanup across repeated start/stop cycles
        do {
            print("\n[Test 33] Notification observer cleanup across repeated start/stop")
            let nc = NotificationCenter()
            let lpmFlag = LockedValue(false)
            let pollCount = LockedValue(0)

            let tm = await makeFixture(
                powerStatePollTTL: 60.0,
                lowPowerModeProvider: { lpmFlag.value },
                notificationCenter: nc,
                liveStateReader: { _ in
                    pollCount.withLock { $0 += 1 }
                    return LivePowerState(
                        lowPowerMode: lpmFlag.value, powerNap: true, tcpKeepAlive: true, proximityWake: true,
                        caffeinateActive: false, detectedModeLabel: "Balanced", summaryDetail: "ok"
                    )
                }
            )

            await MainActor.run { tm.startMonitoring() }
            await MainActor.run { tm.stopMonitoring() }
            let countAfterStop = pollCount.value

            lpmFlag.withLock { $0 = true }
            nc.post(name: .NSProcessInfoPowerStateDidChange, object: nil)
            try? await Task.sleep(nanoseconds: 50_000_000)
            assert(pollCount.value == countAfterStop, "Notification after stopMonitoring() must be ignored")

            await MainActor.run {
                tm.startMonitoring()
                tm.startMonitoring() // idempotent duplicate start
            }
            let countBeforePost = pollCount.value
            lpmFlag.withLock { $0 = false }
            nc.post(name: .NSProcessInfoPowerStateDidChange, object: nil)
            assert(await waitUntil { pollCount.value == countBeforePost + 1 }, "Exactly one observer active after restart (expected \(countBeforePost + 1), got \(pollCount.value))")
            await MainActor.run { tm.stopMonitoring() }
        }

        // Test 34: Identical LivePowerState publication suppression
        do {
            print("\n[Test 34] Suppression of identical LivePowerState publications")
            let emitCount = LockedValue(0)
            let pollCount = LockedValue(0)
            let tm = await makeFixture(
                powerStatePollTTL: 0.0,
                liveStateReader: { _ in
                    pollCount.withLock { $0 += 1 }
                    return LivePowerState(
                        lowPowerMode: false, powerNap: true, tcpKeepAlive: true, proximityWake: true,
                        caffeinateActive: false, detectedModeLabel: "Balanced (AC)", summaryDetail: "LPM: OFF"
                    )
                }
            )

            let cancellable = await MainActor.run {
                tm.$powerState.dropFirst().sink { _ in
                    emitCount.withLock { $0 += 1 }
                }
            }
            _ = cancellable

            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: true, force: true) }
            assert(await waitUntil { pollCount.value == 1 }, "Poll 1 ran")
            await MainActor.run { tm.schedulePowerStateRefresh(isOnAc: true, force: true) }
            assert(await waitUntil { pollCount.value == 2 }, "Poll 2 ran")
            try? await Task.sleep(nanoseconds: 50_000_000)
            assert(emitCount.value == 0, "Identical LivePowerState must not re-publish (emits=\(emitCount.value))")
        }

        // Test 35: TelemetryHistoryStore updates and capacity preservation
        do {
            print("\n[Test 35] TelemetryHistoryStore capacity & ordering preservation")
            await MainActor.run {
                let store = TelemetryHistoryStore()
                let token = store.acquireConsumer()
                for i in 1...70 {
                    store.record(cpu: Double(i), temp: Double(40 + i), watt: Double(5 + i))
                }
                assert(store.cpuHistory.count == 60, "cpuHistory must preserve capacity 60")
                assert(store.tempHistory.count == 60, "tempHistory must preserve capacity 60")
                assert(store.wattHistory.count == 60, "wattHistory must preserve capacity 60")
                assert(store.cpuHistory.first == 11.0 && store.cpuHistory.last == 70.0, "cpuHistory must preserve FIFO order (first=\(store.cpuHistory.first ?? -1), last=\(store.cpuHistory.last ?? -1))")
                store.releaseConsumer(token)
            }
        }

        // Test 36: Multiple per-consumer visibility subscribers
        do {
            print("\n[Test 36] Multiple per-consumer visibility subscribers")
            await MainActor.run {
                let store = TelemetryHistoryStore()
                assert(!store.isPublishingActive, "Initially inactive with 0 consumers")
                let c1 = store.acquireConsumer(initiallyVisible: true)
                let c2 = store.acquireConsumer(initiallyVisible: true)
                assert(store.isPublishingActive && store.activeConsumerCount == 2, "Active with 2 visible consumers")

                // Hiding c2 must NOT disable publication while c1 remains visible
                store.setConsumer(c2, visible: false)
                assert(store.isPublishingActive, "Remains active while c1 is visible even when c2 is hidden")

                // Releasing c2 leaves c1 visible
                store.releaseConsumer(c2)
                store.releaseConsumer(c2) // idempotent duplicate release
                assert(store.isPublishingActive && store.activeConsumerCount == 1, "Remains active while c1 remains")

                // Hiding c1 makes store inactive
                store.setConsumer(c1, visible: false)
                store.setConsumer(c1, visible: false) // idempotent duplicate visibility update
                assert(!store.isPublishingActive, "Inactive when last visible consumer becomes hidden")

                // Restoring c1 reactivates
                store.setConsumer(c1, visible: true)
                assert(store.isPublishingActive, "Active again when c1 becomes visible")

                store.releaseConsumer(c1)
                assert(!store.isPublishingActive && store.activeConsumerCount == 0, "Inactive once all consumers released")
            }
        }

        // Test 37: No chart publication while inactive + immediate snapshot on reactivation
        do {
            print("\n[Test 37] Zero publication while inactive & immediate snapshot on reactivation")
            await MainActor.run {
                let store = TelemetryHistoryStore()
                var changeCount = 0
                let sub = store.objectWillChange.sink { _ in
                    changeCount += 1
                }
                _ = sub

                for i in 1...10 {
                    store.record(cpu: Double(i * 5), temp: 50.0, watt: 12.0)
                }
                assert(changeCount == 0, "Zero objectWillChange emissions while inactive (got \(changeCount))")
                assert(store.cpuHistory.last == 0.0, "Published cpuHistory unchanged while inactive")

                let token = store.acquireConsumer()
                assert(changeCount > 0, "Reactivation immediately publishes buffered snapshot")
                assert(store.cpuHistory.last == 50.0, "Reactivated cpuHistory contains latest buffered sample (got \(store.cpuHistory.last ?? -1))")
                store.releaseConsumer(token)
            }
        }

        // Test 38: Unchanged value publication suppression on tick() & isolated historyStore
        do {
            print("\n[Test 38] Unchanged value publication suppression & isolated historyStore")
            let fixedCpu = CpuSample(
                loadPercent: 18.0, estimatedGhz: 1.5, thermalState: .nominal,
                thermalLabel: "Nominal", estimatedTempC: 48.5, powerSource: .ac(batteryPercent: 85, isCharging: false)
            )
            let fixedMem = MemorySnapshot(
                totalGB: 16.0, usedGB: 6.0, freeGB: 10.0, activeGB: 4.0,
                wiredGB: 1.5, compressedGB: 0.5, inactiveGB: 1.0, loadPercent: 38, pressureLabel: "Normal"
            )
            let fixedWatt = PowerWattSample(
                systemWatts: 9.5, batteryWatts: 0, adapterInputWatts: 9.5, adapterRatedWatts: 65,
                voltageVolts: 12.0, amperageAmps: 0.0, sourceLabel: "Fixed", isHardwareSensor: true
            )
            let tm = await makeFixture(
                powerStatePollTTL: 60.0,
                cpuSampler: { _, _ in fixedCpu },
                memorySampler: { fixedMem },
                wattSampler: { _, _, _ in fixedWatt }
            )
            let tmEmits = LockedValue(0)
            let sub = await MainActor.run {
                tm.objectWillChange.sink { _ in
                    tmEmits.withLock { $0 += 1 }
                }
            }
            _ = sub

            // History store updates alone must not emit TelemetryManager.objectWillChange
            await MainActor.run {
                let token = tm.historyStore.acquireConsumer(initiallyVisible: true)
                tm.historyStore.record(cpu: 25.0, temp: 50.0, watt: 10.0)
                tm.historyStore.releaseConsumer(token)
            }
            assert(tmEmits.value == 0, "TelemetryHistoryStore updates must NOT trigger TelemetryManager.objectWillChange (got \(tmEmits.value))")

            // Prime first tick & poll
            await MainActor.run {
                tm.tick()
            }
            _ = await waitUntil { tm.powerState.lowPowerMode == false }
            await MainActor.run {
                tm.tick() // ensure stabilized
            }

            let cpuEmits = LockedValue(0)
            let memEmits = LockedValue(0)
            let wattEmits = LockedValue(0)
            let tickEmits = LockedValue(0)
            let subs = await MainActor.run {
                (
                    tm.$cpuSample.dropFirst().sink { _ in cpuEmits.withLock { $0 += 1 } },
                    tm.$memory.dropFirst().sink { _ in memEmits.withLock { $0 += 1 } },
                    tm.$powerWatt.dropFirst().sink { _ in wattEmits.withLock { $0 += 1 } },
                    tm.objectWillChange.sink { _ in tickEmits.withLock { $0 += 1 } }
                )
            }
            _ = subs

            await MainActor.run {
                tm.tick()
                tm.tick()
            }
            assert(cpuEmits.value == 0, "Unchanged CpuSample must not emit $cpuSample (got \(cpuEmits.value))")
            assert(memEmits.value == 0, "Unchanged MemorySnapshot must not emit $memory (got \(memEmits.value))")
            assert(wattEmits.value == 0, "Unchanged PowerWattSample must not emit $powerWatt (got \(wattEmits.value))")
            assert(tickEmits.value == 0, "Unchanged consecutive ticks must not emit TelemetryManager.objectWillChange (got \(tickEmits.value))")
        }

        // Test 39: Background sampling, history recording, auto-clean & battery alert active while Dashboard is hidden
        do {
            print("\n[Test 39] Background sampling, alerts & auto-clean active while Dashboard is hidden")
            let step = LockedValue(0)
            let alerts = LockedValue<[String]>([])
            let highMem = MemorySnapshot(
                totalGB: 8.0, usedGB: 7.4, freeGB: 0.6, activeGB: 4.5,
                wiredGB: 1.5, compressedGB: 1.4, inactiveGB: 0.4, loadPercent: 92, pressureLabel: "High Pressure"
            )
            var testSettings = AppSettingsModel()
            testSettings.autoCleanEnabled = true
            testSettings.autoCleanThresholdPercent = 85
            testSettings.autoCleanIntervalMinutes = 5
            testSettings.smartBatteryAlertEnabled = true
            testSettings.batteryLowAlertPercent = 25

            let tm = await makeFixture(
                powerStatePollTTL: 60.0,
                cpuSampler: { _, _ in
                    let n = step.withLock { v -> Int in v += 1; return v }
                    return CpuSample(
                        loadPercent: 20.0 + Double(n * 5),
                        estimatedGhz: 1.4,
                        thermalState: .nominal,
                        thermalLabel: "Nominal",
                        estimatedTempC: 50.0 + Double(n),
                        powerSource: .battery(batteryPercent: 18)
                    )
                },
                memorySampler: { highMem },
                wattSampler: { load, _, _ in
                    PowerWattSample(
                        systemWatts: 10.0 + (load - 20.0) / 5.0,
                        batteryWatts: 10.0,
                        adapterInputWatts: 0, adapterRatedWatts: 0,
                        voltageVolts: 11.4, amperageAmps: -1.0, sourceLabel: "Battery", isHardwareSensor: true
                    )
                },
                appSettingsProvider: { testSettings },
                notifier: { title, _ in
                    alerts.withLock { $0.append(title) }
                }
            )

            await MainActor.run {
                let hiddenToken = tm.historyStore.acquireConsumer(initiallyVisible: false)
                assert(!tm.historyStore.isPublishingActive, "History store must be inactive while consumer is hidden")
                tm.tick()
                tm.tick()
                assert(tm.historyStore.wattHistory.last == 10.0, "Published wattHistory stays frozen while hidden")

                // Reactivate consumer: buffered values from hidden ticks must publish immediately in order
                tm.historyStore.setConsumer(hiddenToken, visible: true)
                assert(Array(tm.historyStore.cpuHistory.suffix(2)) == [25.0, 30.0], "Reactivated cpuHistory must contain [25.0, 30.0], got \(Array(tm.historyStore.cpuHistory.suffix(2)))")
                assert(Array(tm.historyStore.tempHistory.suffix(2)) == [51.0, 52.0], "Reactivated tempHistory must contain [51.0, 52.0], got \(Array(tm.historyStore.tempHistory.suffix(2)))")
                assert(Array(tm.historyStore.wattHistory.suffix(2)) == [11.0, 12.0], "Reactivated wattHistory must contain [11.0, 12.0], got \(Array(tm.historyStore.wattHistory.suffix(2)))")
                assert(tm.historyStore.cpuHistory.count == 60 && tm.historyStore.tempHistory.count == 60, "Capacity preserved across hidden ticks")
                assert(tm.cpuSample.powerSource == .battery(batteryPercent: 18), "Background cpuSample updated while hidden")
                assert(alerts.value.contains("Smart Battery Care"), "Smart battery alert must still fire while Dashboard is hidden")
                tm.historyStore.releaseConsumer(hiddenToken)
            }
            assert(await waitUntil { tm.statusBanner.contains("RAM dibersihkan") }, "Auto-clean must still execute while Dashboard is hidden")
        }

        let finalStats = stats.value
        print("\n=== Summary: \(finalStats.passed) passed, \(finalStats.failed) failed ===")
        exit(finalStats.failed == 0 ? 0 : 1)
    }
}
