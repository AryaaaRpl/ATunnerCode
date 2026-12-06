import Foundation
import Darwin

@main
struct PowerTunerTestRunner {
    static let allCaps = PowerCapabilities(
        supportsLowPowerMode: true,
        supportsPowerNap: true,
        supportsTcpKeepAlive: true,
        supportsProximityWake: true,
        supportsCpuFrequencyCap: false,
        xcpmMode: 1,
        xcpmLpmEnabled: false,
        xcpmLpmMaxGhz: 2.6,
        xcpmMinGhz: 0.4,
        xcpmMaxGhz: 4.2
    )

    static let initialSnap = PowerSettingsSnapshot(
        battery: PmsetSectionValues(lowPowerMode: 0, powerNap: 1, tcpKeepAlive: 1, proximityWake: 1),
        ac: PmsetSectionValues(lowPowerMode: 0, powerNap: 1, tcpKeepAlive: 1, proximityWake: 1)
    )

    static let ultraPreset = PowerPresetConfig(
        id: "ultrasave", name: "Ultra Efficient — Sequoia", subtitle: "",
        lowPowerMode: true, powerNap: false, preventSleepOnAC: false, autoCleanRamThreshold: 72
    )

    static let efficientPreset = PowerPresetConfig(
        id: "quiet", name: "Efficient", subtitle: "",
        lowPowerMode: true, powerNap: false, preventSleepOnAC: false, autoCleanRamThreshold: 78
    )

    static let perfPreset = PowerPresetConfig(
        id: "gaming", name: "Performance", subtitle: "",
        lowPowerMode: false, powerNap: false, preventSleepOnAC: true, autoCleanRamThreshold: 88
    )

    static func expect(_ condition: Bool, _ msg: String) {
        if !condition {
            fputs("FAIL: \(msg)\n", stderr)
            exit(1)
        }
    }

    static func main() {
        test1_ExistingPartialSnapshotCannotBypassApplyValidation()
        test2_MissingSupportedACFieldPreventsFullRestorationSuccess()
        test3_MissingSupportedBatteryFieldPreventsFullRestorationSuccess()
        test4_MissingUnsupportedFieldsDoNotBlockRestoration()
        test5_SnapshotIsRetainedWhenFileDeletionFails()
        test6_SnapshotCleanupCanBeRetriedSafelyWithoutReMutatingPmset()
        test7_CompleteSnapshotRestorationSucceedsAndRemovesSnapshot()
        test8_ExistingOriginalSnapshotIsNeverOverwritten()
        test9_PartialApplicationFollowedByAnotherPresetCannotCorruptState()
        test10_SnapshotPersistenceFailurePreventsAllPmsetMutations()
        test11_CaffeinateLaunchFailureIsReportedCorrectly()
        test12_CaffeinateStartDeduplicatesAndStopWaitsOffMainActor()
        test13_CaffeinateRepeatedStopIsIdempotent()
        test14_CaffeinateStartDuringStopAndRestartAfterStop()
        test15_CaffeinateLaunchFailureLeavesNoFalseState()
        test16_CaffeinateSigtermResistantEscalatesToSigkill()
        test17_CaffeinateUnexpectedExitClearsStaleReference()
        test18_CaffeinateStopTimeoutRetainsOwnershipAndStoppingState()
        test19_CaffeinateDelayedExitCompletesJoinedWaitersExactlyOnce()
        test20_CaffeinateStaleStopCompletionDoesNotClearLaterProcess()
        test21_CaffeinateMainThreadStopWaitReturnsFalseWithoutBlocking()
        print("ALL 21 PowerTunerTests PASSED")
    }

    static func makeTempSnapshotURL() -> (URL, URL) {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("ATunnerCodeTests_\(UUID().uuidString)")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return (dir, dir.appendingPathComponent("power_snapshot.json"))
    }

    static func test1_ExistingPartialSnapshotCannotBypassApplyValidation() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        // Existing partial snapshot missing tcpKeepAlive on Battery
        let partialExisting = PowerSettingsSnapshot(
            battery: PmsetSectionValues(lowPowerMode: 0, powerNap: 1, tcpKeepAlive: nil, proximityWake: 1),
            ac: PmsetSectionValues(lowPowerMode: 0, powerNap: 1, tcpKeepAlive: 1, proximityWake: 1)
        )
        if let data = try? JSONEncoder().encode(partialExisting) {
            try? data.write(to: url)
        }

        var executed: [String] = []
        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { cmd in executed.append(cmd); return (true, "ok") },
            pmsetReader: { initialSnap }
        )

        let res = tuner.applyPreset(ultraPreset, capabilities: allCaps)
        expect(!res.success, "Partial existing snapshot must block applyPreset requiring tcpKeepAlive")
        expect(executed.isEmpty, "No pmset mutation allowed when existing snapshot is incomplete")
        expect(tuner.previousSnapshot == partialExisting, "Existing snapshot must not be overwritten")
        print("PASS: test1_ExistingPartialSnapshotCannotBypassApplyValidation")
    }

    static func test2_MissingSupportedACFieldPreventsFullRestorationSuccess() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        let partial = PowerSettingsSnapshot(
            battery: PmsetSectionValues(lowPowerMode: 0, powerNap: 1, tcpKeepAlive: 1, proximityWake: 1),
            ac: PmsetSectionValues(lowPowerMode: nil, powerNap: 1, tcpKeepAlive: 1, proximityWake: 1)
        )
        if let data = try? JSONEncoder().encode(partial) {
            try? data.write(to: url)
        }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            pmsetReader: { partial }
        )

        let res = tuner.restorePreviousOrDefault(capabilities: allCaps)
        expect(!res.success, "Missing supported AC field must prevent full restoration success")
        expect(res.message.contains("ac.lowpowermode"), "Error must identify missing supported AC field")
        expect(tuner.previousSnapshot == partial, "Partial snapshot must be preserved")
        expect(FileManager.default.fileExists(atPath: url.path), "Partial snapshot file must not be deleted")
        print("PASS: test2_MissingSupportedACFieldPreventsFullRestorationSuccess")
    }

    static func test3_MissingSupportedBatteryFieldPreventsFullRestorationSuccess() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        let partial = PowerSettingsSnapshot(
            battery: PmsetSectionValues(lowPowerMode: 0, powerNap: nil, tcpKeepAlive: 1, proximityWake: 1),
            ac: PmsetSectionValues(lowPowerMode: 0, powerNap: 1, tcpKeepAlive: 1, proximityWake: 1)
        )
        if let data = try? JSONEncoder().encode(partial) {
            try? data.write(to: url)
        }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            pmsetReader: { partial }
        )

        let res = tuner.restorePreviousOrDefault(capabilities: allCaps)
        expect(!res.success, "Missing supported Battery field must prevent full restoration success")
        expect(res.message.contains("battery.powernap"), "Error must identify missing supported Battery field")
        expect(tuner.previousSnapshot == partial, "Partial snapshot must be preserved")
        expect(FileManager.default.fileExists(atPath: url.path), "Partial snapshot file must not be deleted")
        print("PASS: test3_MissingSupportedBatteryFieldPreventsFullRestorationSuccess")
    }

    static func test4_MissingUnsupportedFieldsDoNotBlockRestoration() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        let limitedCaps = PowerCapabilities(
            supportsLowPowerMode: true,
            supportsPowerNap: true,
            supportsTcpKeepAlive: false,
            supportsProximityWake: false,
            supportsCpuFrequencyCap: false,
            xcpmMode: 1, xcpmLpmEnabled: false, xcpmLpmMaxGhz: 2.6, xcpmMinGhz: 0.4, xcpmMaxGhz: 4.2
        )

        let snapWithoutUnsupported = PowerSettingsSnapshot(
            battery: PmsetSectionValues(lowPowerMode: 0, powerNap: 1, tcpKeepAlive: nil, proximityWake: nil),
            ac: PmsetSectionValues(lowPowerMode: 0, powerNap: 1, tcpKeepAlive: nil, proximityWake: nil)
        )
        if let data = try? JSONEncoder().encode(snapWithoutUnsupported) {
            try? data.write(to: url)
        }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            pmsetReader: { snapWithoutUnsupported }
        )

        let res = tuner.restorePreviousOrDefault(capabilities: limitedCaps)
        expect(res.success, "Missing unsupported fields must not block restoration when all supported fields exist")
        expect(tuner.previousSnapshot == nil, "Snapshot must be cleared after complete restoration")
        expect(!FileManager.default.fileExists(atPath: url.path), "Snapshot file must be deleted")
        print("PASS: test4_MissingUnsupportedFieldsDoNotBlockRestoration")
    }

    static func test5_SnapshotIsRetainedWhenFileDeletionFails() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        if let data = try? JSONEncoder().encode(initialSnap) {
            try? data.write(to: url)
        }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            pmsetReader: { initialSnap },
            snapshotDeleter: { _ in (false, "EACCES permission denied") }
        )

        let res = tuner.restorePreviousOrDefault(capabilities: allCaps)
        expect(!res.success, "Must not report complete success when snapshot deletion fails")
        expect(res.message.contains("gagal menghapus file snapshot"), "Must report pmset succeeded but cleanup failed")
        expect(tuner.previousSnapshot != nil, "Snapshot must be retained in memory when deletion fails")
        expect(tuner.previousSnapshot?.restorationCompleted == true, "Snapshot must record restorationCompleted=true")
        expect(FileManager.default.fileExists(atPath: url.path), "Snapshot file must remain on disk when deletion fails")
        print("PASS: test5_SnapshotIsRetainedWhenFileDeletionFails")
    }

    static func test6_SnapshotCleanupCanBeRetriedSafelyWithoutReMutatingPmset() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        if let data = try? JSONEncoder().encode(initialSnap) {
            try? data.write(to: url)
        }

        var pmsetCalls = 0
        var allowDelete = false
        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in pmsetCalls += 1; return (true, "ok") },
            pmsetReader: { initialSnap },
            snapshotDeleter: { target in
                if allowDelete {
                    try? FileManager.default.removeItem(at: target)
                    return (true, nil)
                }
                return (false, "locked")
            }
        )

        let first = tuner.restorePreviousOrDefault(capabilities: allCaps)
        expect(!first.success, "First restore fails at cleanup")
        expect(pmsetCalls == 2, "First restore should run AC + Battery pmset once")

        // Simulate app restart after failed cleanup
        allowDelete = true
        let restarted = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in pmsetCalls += 1; return (true, "ok") },
            pmsetReader: { initialSnap },
            snapshotDeleter: { target in
                try? FileManager.default.removeItem(at: target)
                return (true, nil)
            }
        )

        let retry = restarted.restorePreviousOrDefault(capabilities: allCaps)
        expect(retry.success, "Retry cleanup must succeed")
        expect(pmsetCalls == 2, "Retry cleanup must NOT re-mutate pmset when restorationCompleted=true")
        expect(restarted.previousSnapshot == nil, "previousSnapshot must be cleared after successful cleanup")
        expect(!FileManager.default.fileExists(atPath: url.path), "Snapshot file must be removed")
        print("PASS: test6_SnapshotCleanupCanBeRetriedSafelyWithoutReMutatingPmset")
    }

    static func test7_CompleteSnapshotRestorationSucceedsAndRemovesSnapshot() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            pmsetReader: { initialSnap }
        )

        expect(tuner.applyPreset(ultraPreset, capabilities: allCaps).success, "Apply should succeed")
        expect(FileManager.default.fileExists(atPath: url.path), "Snapshot should exist")

        let restoreRes = tuner.restorePreviousOrDefault(capabilities: allCaps)
        expect(restoreRes.success, "Complete restoration should succeed")
        expect(tuner.previousSnapshot == nil, "previousSnapshot must be nil")
        expect(!FileManager.default.fileExists(atPath: url.path), "Snapshot file must be deleted")
        print("PASS: test7_CompleteSnapshotRestorationSucceedsAndRemovesSnapshot")
    }

    static func test8_ExistingOriginalSnapshotIsNeverOverwritten() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var hostState = initialSnap
        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            pmsetReader: { hostState },
            caffeinateStarter: { (true, nil) },
            caffeinateStopper: {}
        )

        expect(tuner.applyPreset(ultraPreset, capabilities: allCaps).success, "First apply should succeed")
        hostState = PowerSettingsSnapshot(
            battery: PmsetSectionValues(lowPowerMode: 1, powerNap: 0, tcpKeepAlive: 0, proximityWake: 0),
            ac: PmsetSectionValues(lowPowerMode: 1, powerNap: 0, tcpKeepAlive: 0, proximityWake: 0)
        )
        expect(tuner.applyPreset(perfPreset, capabilities: allCaps).success, "Second apply should succeed")
        expect(tuner.previousSnapshot == initialSnap, "Original snapshot must never be overwritten")
        print("PASS: test8_ExistingOriginalSnapshotIsNeverOverwritten")
    }

    static func test9_PartialApplicationFollowedByAnotherPresetCannotCorruptState() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var hostState = initialSnap
        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { cmd in
                if cmd.contains("pmset -c") {
                    // Simulate AC succeeding while Battery fails on first apply
                    hostState = PowerSettingsSnapshot(
                        battery: hostState.battery,
                        ac: PmsetSectionValues(lowPowerMode: 1, powerNap: 0, tcpKeepAlive: 0, proximityWake: 0)
                    )
                    return (true, "ac ok")
                }
                return (false, "battery failed")
            },
            pmsetReader: { hostState }
        )

        let first = tuner.applyPreset(ultraPreset, capabilities: allCaps)
        expect(!first.success, "Partial apply must fail")
        expect(tuner.previousSnapshot == initialSnap, "Original snapshot must be retained after partial apply")

        // Apply another preset; original snapshot must still be initialSnap
        _ = tuner.applyPreset(efficientPreset, capabilities: allCaps)
        expect(tuner.previousSnapshot == initialSnap, "Original snapshot must remain uncorrupted after subsequent preset")
        print("PASS: test9_PartialApplicationFollowedByAnotherPresetCannotCorruptState")
    }

    static func test10_SnapshotPersistenceFailurePreventsAllPmsetMutations() {
        let (dir, _) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        let blockingFile = dir.appendingPathComponent("blocker")
        try? Data("x".utf8).write(to: blockingFile)
        let badURL = blockingFile.appendingPathComponent("power_snapshot.json")

        var executed: [String] = []
        let tuner = PowerTuner(
            snapshotFileURL: badURL,
            adminExecutor: { cmd in executed.append(cmd); return (true, "ok") },
            pmsetReader: { initialSnap }
        )

        let res = tuner.applyPreset(ultraPreset, capabilities: allCaps)
        expect(!res.success, "Apply must fail if snapshot persistence fails")
        expect(executed.isEmpty, "No pmset calls allowed when persistence fails")
        print("PASS: test10_SnapshotPersistenceFailurePreventsAllPmsetMutations")
    }

    static func test11_CaffeinateLaunchFailureIsReportedCorrectly() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            pmsetReader: { initialSnap },
            caffeinateStarter: { (false, "spawn failed") },
            caffeinateStopper: {}
        )

        let res = tuner.applyPreset(perfPreset, capabilities: allCaps)
        expect(!res.success, "Performance preset must fail when caffeinate fails")
        expect(!tuner.isCaffeinateRunning, "Caffeinate must not be active")
        print("PASS: test11_CaffeinateLaunchFailureIsReportedCorrectly")
    }

    static func test12_CaffeinateStartDeduplicatesAndStopWaitsOffMainActor() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var factoryCount = 0
        var spawnedPid: pid_t = 0
        defer {
            if spawnedPid > 0 { _ = Darwin.kill(spawnedPid, SIGKILL) }
        }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            managedPmsetReader: { _ in initialSnap },
            caffeinateProcessFactory: {
                factoryCount += 1
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sleep")
                p.arguments = ["10"]
                return p
            }
        )

        let r1 = tuner.startCaffeinate()
        expect(r1.success, "First startCaffeinate should succeed")
        expect(tuner.isCaffeinateRunning, "isCaffeinateRunning should be true")
        let pid1 = tuner.currentCaffeinatePid ?? 0
        expect(pid1 > 0, "Expected valid PID")
        spawnedPid = pid1

        let r2 = tuner.startCaffeinate()
        expect(r2.success, "Repeated startCaffeinate should succeed idempotently")
        expect(factoryCount == 1, "Repeated start must not launch duplicate process (count=\(factoryCount))")
        expect(tuner.currentCaffeinatePid == pid1, "Same PID must remain owned")

        var callbackOffMain = false
        let stopDone = DispatchSemaphore(value: 0)
        DispatchQueue.global(qos: .userInitiated).async {
            let ok = tuner.stopCaffeinateAndWait(timeout: 2.0)
            callbackOffMain = !Thread.isMainThread && ok
            stopDone.signal()
        }
        expect(stopDone.wait(timeout: .now() + 2.5) == .success, "stopCaffeinateAndWait should complete within timeout")
        expect(callbackOffMain, "Stop wait must execute off MainActor and succeed")
        expect(!tuner.isCaffeinateRunning, "isCaffeinateRunning must be false after stop")
        expect(tuner.currentCaffeinatePid == nil, "currentCaffeinatePid must be nil after stop")

        let alive = (Darwin.kill(pid1, 0) == 0)
        expect(!alive && errno == ESRCH, "Stopped process PID \(pid1) must be terminated")
        spawnedPid = 0
        print("PASS: test12_CaffeinateStartDeduplicatesAndStopWaitsOffMainActor")
    }

    static func test13_CaffeinateRepeatedStopIsIdempotent() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            managedPmsetReader: { _ in initialSnap },
            caffeinateProcessFactory: {
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sleep")
                p.arguments = ["10"]
                return p
            }
        )

        // Stop while already stopped
        let s0 = DispatchSemaphore(value: 0)
        tuner.stopCaffeinate { s0.signal() }
        expect(s0.wait(timeout: .now() + 1.0) == .success, "Stopping while already stopped should invoke completion")

        expect(tuner.startCaffeinate().success, "Start should succeed")
        let pid = tuner.currentCaffeinatePid ?? 0
        defer { if pid > 0 { _ = Darwin.kill(pid, SIGKILL) } }

        let s1 = DispatchSemaphore(value: 0)
        let s2 = DispatchSemaphore(value: 0)
        tuner.stopCaffeinate { s1.signal() }
        tuner.stopCaffeinate { s2.signal() }
        expect(s1.wait(timeout: .now() + 2.0) == .success, "First stop completion must fire")
        expect(s2.wait(timeout: .now() + 2.0) == .success, "Second concurrent stop completion must fire")
        expect(!tuner.isCaffeinateRunning, "Must remain stopped")
        print("PASS: test13_CaffeinateRepeatedStopIsIdempotent")
    }

    static func test14_CaffeinateStartDuringStopAndRestartAfterStop() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }
        let readyFile = dir.appendingPathComponent("ready.txt")

        let pyScript = """
        import os, signal, time
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        with open('\(readyFile.path)', 'w') as f:
            f.write(str(os.getpid()))
            f.flush()
        while True:
            time.sleep(0.05)
        """

        var launchIndex = 0
        var trackedPids: [pid_t] = []
        defer {
            for pid in trackedPids where pid > 0 { _ = Darwin.kill(pid, SIGKILL) }
        }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            managedPmsetReader: { _ in initialSnap },
            caffeinateProcessFactory: {
                launchIndex += 1
                let p = Process()
                if launchIndex == 1 {
                    p.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
                    p.arguments = ["-c", pyScript]
                } else {
                    p.executableURL = URL(fileURLWithPath: "/bin/sleep")
                    p.arguments = ["10"]
                }
                return p
            },
            caffeinateGraceTimeout: 0.2
        )

        expect(tuner.startCaffeinate().success, "First start must succeed")
        let pid1 = tuner.currentCaffeinatePid ?? 0
        trackedPids.append(pid1)

        // Wait for SIG_IGN readiness
        let deadline = Date().addingTimeInterval(2.0)
        var ready = false
        while Date() < deadline {
            if let text = try? String(contentsOf: readyFile, encoding: .utf8),
               Int32(text.trimmingCharacters(in: .whitespacesAndNewlines)) == pid1 {
                ready = true
                break
            }
            Thread.sleep(forTimeInterval: 0.01)
        }
        expect(ready, "Child 1 installed SIG_IGN")

        let stopDone = DispatchSemaphore(value: 0)
        tuner.stopCaffeinate { stopDone.signal() }

        // Immediate start while .stopping must be rejected cleanly without creating duplicate
        let duringStop = tuner.startCaffeinate()
        expect(!duringStop.success, "startCaffeinate during stopping must fail deterministically")
        expect(launchIndex == 1, "No duplicate process may launch during stop (launchIndex=\(launchIndex))")

        expect(stopDone.wait(timeout: .now() + 2.0) == .success, "Stop must complete")
        expect(Darwin.kill(pid1, 0) != 0 && errno == ESRCH, "Child 1 must be terminated")

        // Restart after confirmed stop must succeed
        let restart = tuner.startCaffeinate()
        expect(restart.success, "Restart after confirmed stop must succeed")
        let pid2 = tuner.currentCaffeinatePid ?? 0
        trackedPids.append(pid2)
        expect(pid2 > 0 && pid2 != pid1, "Restart must launch a new process")

        let cleanupDone = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            _ = tuner.stopCaffeinateAndWait(timeout: 2.0)
            cleanupDone.signal()
        }
        expect(cleanupDone.wait(timeout: .now() + 2.5) == .success, "Cleanup stop must succeed")
        print("PASS: test14_CaffeinateStartDuringStopAndRestartAfterStop")
    }

    static func test15_CaffeinateLaunchFailureLeavesNoFalseState() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            managedPmsetReader: { _ in initialSnap },
            caffeinateProcessFactory: {
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/nonexistent/caffeinate_binary")
                return p
            }
        )

        let res = tuner.startCaffeinate()
        expect(!res.success, "Launch failure must return false")
        expect(!tuner.isCaffeinateRunning, "isCaffeinateRunning must remain false")
        expect(tuner.currentCaffeinatePid == nil, "currentCaffeinatePid must remain nil")
        print("PASS: test15_CaffeinateLaunchFailureLeavesNoFalseState")
    }

    static func test16_CaffeinateSigtermResistantEscalatesToSigkill() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }
        let readyFile = dir.appendingPathComponent("sigkill_ready.txt")

        let pyScript = """
        import os, signal, time
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        with open('\(readyFile.path)', 'w') as f:
            f.write(str(os.getpid()))
            f.flush()
        while True:
            time.sleep(0.05)
        """

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            managedPmsetReader: { _ in initialSnap },
            caffeinateProcessFactory: {
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
                p.arguments = ["-c", pyScript]
                return p
            },
            caffeinateGraceTimeout: 0.15
        )

        expect(tuner.startCaffeinate().success, "Start must succeed")
        childPid = tuner.currentCaffeinatePid ?? 0
        expect(childPid > 0, "Child PID must be valid")

        let deadline = Date().addingTimeInterval(2.0)
        var ready = false
        while Date() < deadline {
            if let text = try? String(contentsOf: readyFile, encoding: .utf8),
               Int32(text.trimmingCharacters(in: .whitespacesAndNewlines)) == childPid {
                ready = true
                break
            }
            Thread.sleep(forTimeInterval: 0.01)
        }
        expect(ready, "Child installed SIGTERM handler")

        let stopDone = DispatchSemaphore(value: 0)
        var stopped = false
        let t0 = Date()
        DispatchQueue.global(qos: .userInitiated).async {
            stopped = tuner.stopCaffeinateAndWait(timeout: 2.0)
            stopDone.signal()
        }
        expect(stopDone.wait(timeout: .now() + 2.5) == .success && stopped, "SIGKILL escalation must complete within timeout")
        let elapsed = Date().timeIntervalSince(t0)
        expect(elapsed < 1.5, "SIGKILL escalation must remain bounded (took \(elapsed)s)")
        expect(Darwin.kill(childPid, 0) != 0 && errno == ESRCH, "SIGTERM-resistant child must be dead via SIGKILL")
        expect(!tuner.isCaffeinateRunning, "isCaffeinateRunning must be false")
        childPid = 0
        print("PASS: test16_CaffeinateSigtermResistantEscalatesToSigkill")
    }

    static func test17_CaffeinateUnexpectedExitClearsStaleReference() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var launchIndex = 0
        var secondPid: pid_t = 0
        defer { if secondPid > 0 { _ = Darwin.kill(secondPid, SIGKILL) } }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            managedPmsetReader: { _ in initialSnap },
            caffeinateProcessFactory: {
                launchIndex += 1
                let p = Process()
                if launchIndex == 1 {
                    p.executableURL = URL(fileURLWithPath: "/usr/bin/true")
                } else {
                    p.executableURL = URL(fileURLWithPath: "/bin/sleep")
                    p.arguments = ["10"]
                }
                return p
            }
        )

        _ = tuner.startCaffeinate()
        // Wait briefly for /usr/bin/true to exit naturally
        let deadline = Date().addingTimeInterval(1.0)
        while tuner.isCaffeinateRunning && Date() < deadline {
            Thread.sleep(forTimeInterval: 0.01)
        }
        expect(!tuner.isCaffeinateRunning, "Exited process must clear running state")

        let r2 = tuner.startCaffeinate()
        expect(r2.success && tuner.isCaffeinateRunning, "New process must start cleanly after previous natural exit")
        secondPid = tuner.currentCaffeinatePid ?? 0
        expect(secondPid > 0, "Second process must have valid PID")

        let stopDone = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            _ = tuner.stopCaffeinateAndWait(timeout: 2.0)
            stopDone.signal()
        }
        expect(stopDone.wait(timeout: .now() + 2.5) == .success, "Second process stop must succeed")
        secondPid = 0
        print("PASS: test17_CaffeinateUnexpectedExitClearsStaleReference")
    }

    static func test18_CaffeinateStopTimeoutRetainsOwnershipAndStoppingState() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }
        let readyFile = dir.appendingPathComponent("timeout_ready.txt")

        let pyScript = """
        import os, signal, time
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        with open('\(readyFile.path)', 'w') as f:
            f.write(str(os.getpid()))
            f.flush()
        while True:
            time.sleep(0.05)
        """

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let sigkillLock = NSLock()
        var sigkillInterceptCount = 0
        let sigkillIntercepted = DispatchSemaphore(value: 0)

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            managedPmsetReader: { _ in initialSnap },
            caffeinateProcessFactory: {
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
                p.arguments = ["-c", pyScript]
                return p
            },
            caffeinateGraceTimeout: 0.05,
            caffeinateSignalSender: { pid, sig in
                if sig == SIGKILL {
                    sigkillLock.lock()
                    sigkillInterceptCount += 1
                    sigkillLock.unlock()
                    sigkillIntercepted.signal()
                    return 0
                }
                return Darwin.kill(pid, sig)
            }
        )

        expect(tuner.startCaffeinate().success, "Start must succeed")
        childPid = tuner.currentCaffeinatePid ?? 0
        expect(childPid > 0, "Child PID must be valid")

        let deadline = Date().addingTimeInterval(2.0)
        var ready = false
        while Date() < deadline {
            if let text = try? String(contentsOf: readyFile, encoding: .utf8),
               Int32(text.trimmingCharacters(in: .whitespacesAndNewlines)) == childPid {
                ready = true
                break
            }
            Thread.sleep(forTimeInterval: 0.01)
        }
        expect(ready, "Child installed SIG_IGN")

        var waitResult = true
        let waitDone = DispatchSemaphore(value: 0)
        DispatchQueue.global(qos: .userInitiated).async {
            waitResult = tuner.stopCaffeinateAndWait(timeout: 0.25)
            waitDone.signal()
        }

        expect(sigkillIntercepted.wait(timeout: .now() + 2.0) == .success, "SIGKILL escalation must be attempted")
        expect(waitDone.wait(timeout: .now() + 2.0) == .success, "stopCaffeinateAndWait must return after caller timeout")
        expect(!waitResult, "stopCaffeinateAndWait must return false when exit is not confirmed")

        sigkillLock.lock()
        let countAfterTimeout = sigkillInterceptCount
        sigkillLock.unlock()
        expect(countAfterTimeout == 1, "Expected 1 SIGKILL attempt, got \(countAfterTimeout)")
        expect(tuner.currentCaffeinatePid == childPid, "Owned PID must remain retained while .stopping")
        expect(!tuner.isCaffeinateRunning, "isCaffeinateRunning must be false while .stopping")
        expect(!tuner.startCaffeinate().success, "startCaffeinate must still reject while .stopping")

        // Now deliver real SIGKILL and verify eventual exit transitions to .stopped
        _ = Darwin.kill(childPid, SIGKILL)
        let exitDeadline = Date().addingTimeInterval(2.0)
        while tuner.currentCaffeinatePid != nil && Date() < exitDeadline {
            Thread.sleep(forTimeInterval: 0.01)
        }
        expect(tuner.currentCaffeinatePid == nil, "Owned PID must clear after confirmed exit")
        childPid = 0
        print("PASS: test18_CaffeinateStopTimeoutRetainsOwnershipAndStoppingState")
    }

    static func test19_CaffeinateDelayedExitCompletesJoinedWaitersExactlyOnce() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }
        let readyFile = dir.appendingPathComponent("waiters_ready.txt")

        let pyScript = """
        import os, signal, time
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        with open('\(readyFile.path)', 'w') as f:
            f.write(str(os.getpid()))
            f.flush()
        while True:
            time.sleep(0.05)
        """

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let lock = NSLock()
        var sigkillCount = 0
        var c1 = 0
        var c2 = 0
        var c3 = 0
        let sigkillIntercepted = DispatchSemaphore(value: 0)
        let w1 = DispatchSemaphore(value: 0)
        let w2 = DispatchSemaphore(value: 0)
        let w3 = DispatchSemaphore(value: 0)

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            managedPmsetReader: { _ in initialSnap },
            caffeinateProcessFactory: {
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
                p.arguments = ["-c", pyScript]
                return p
            },
            caffeinateGraceTimeout: 0.05,
            caffeinateSignalSender: { pid, sig in
                if sig == SIGKILL {
                    lock.lock()
                    sigkillCount += 1
                    lock.unlock()
                    sigkillIntercepted.signal()
                    return 0
                }
                return Darwin.kill(pid, sig)
            }
        )

        expect(tuner.startCaffeinate().success, "Start must succeed")
        childPid = tuner.currentCaffeinatePid ?? 0
        expect(childPid > 0, "Child PID must be valid")

        let deadline = Date().addingTimeInterval(2.0)
        var ready = false
        while Date() < deadline {
            if let text = try? String(contentsOf: readyFile, encoding: .utf8),
               Int32(text.trimmingCharacters(in: .whitespacesAndNewlines)) == childPid {
                ready = true
                break
            }
            Thread.sleep(forTimeInterval: 0.01)
        }
        expect(ready, "Child installed SIG_IGN")

        tuner.stopCaffeinate {
            lock.lock(); c1 += 1; lock.unlock()
            w1.signal()
        }
        expect(sigkillIntercepted.wait(timeout: .now() + 2.0) == .success, "First stop worker must reach SIGKILL")

        // Give the stop worker a brief moment to finish its bounded wait without exit confirmation
        Thread.sleep(forTimeInterval: 0.1)

        // Subsequent stop callers must join the same stop operation without creating a competing worker
        tuner.stopCaffeinate {
            lock.lock(); c2 += 1; lock.unlock()
            w2.signal()
        }
        tuner.stopCaffeinate {
            lock.lock(); c3 += 1; lock.unlock()
            w3.signal()
        }

        lock.lock()
        let preExitCounts = (c1, c2, c3, sigkillCount)
        lock.unlock()
        expect(preExitCounts == (0, 0, 0, 1), "No waiter may fire before exit and no competing worker may run: \(preExitCounts)")

        // Now actually kill the process; terminationHandler must finalize and invoke all 3 waiters once
        _ = Darwin.kill(childPid, SIGKILL)
        expect(w1.wait(timeout: .now() + 2.0) == .success, "Waiter 1 must fire on eventual exit")
        expect(w2.wait(timeout: .now() + 2.0) == .success, "Waiter 2 must fire on eventual exit")
        expect(w3.wait(timeout: .now() + 2.0) == .success, "Waiter 3 must fire on eventual exit")

        Thread.sleep(forTimeInterval: 0.05)
        lock.lock()
        let postExitCounts = (c1, c2, c3, sigkillCount)
        lock.unlock()
        expect(postExitCounts == (1, 1, 1, 1), "Each waiter must fire exactly once with 1 worker: \(postExitCounts)")
        expect(tuner.currentCaffeinatePid == nil, "PID must be cleared after exit")
        childPid = 0
        print("PASS: test19_CaffeinateDelayedExitCompletesJoinedWaitersExactlyOnce")
    }

    static func test20_CaffeinateStaleStopCompletionDoesNotClearLaterProcess() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }
        let readyFile = dir.appendingPathComponent("stale_ready.txt")

        let pyScript = """
        import os, signal, time
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        with open('\(readyFile.path)', 'w') as f:
            f.write(str(os.getpid()))
            f.flush()
        while True:
            time.sleep(0.05)
        """

        var launchIndex = 0
        var trackedPids: [pid_t] = []
        defer { for p in trackedPids where p > 0 { _ = Darwin.kill(p, SIGKILL) } }

        let sigkillIntercepted = DispatchSemaphore(value: 0)
        var firstPid: pid_t = 0

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            managedPmsetReader: { _ in initialSnap },
            caffeinateProcessFactory: {
                launchIndex += 1
                let p = Process()
                if launchIndex == 1 {
                    p.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
                    p.arguments = ["-c", pyScript]
                } else {
                    p.executableURL = URL(fileURLWithPath: "/bin/sleep")
                    p.arguments = ["10"]
                }
                return p
            },
            caffeinateGraceTimeout: 0.05,
            caffeinateSignalSender: { pid, sig in
                if sig == SIGKILL && pid == firstPid {
                    sigkillIntercepted.signal()
                    return 0
                }
                return Darwin.kill(pid, sig)
            }
        )

        expect(tuner.startCaffeinate().success, "First start must succeed")
        firstPid = tuner.currentCaffeinatePid ?? 0
        trackedPids.append(firstPid)

        let deadline = Date().addingTimeInterval(2.0)
        var ready = false
        while Date() < deadline {
            if let text = try? String(contentsOf: readyFile, encoding: .utf8),
               Int32(text.trimmingCharacters(in: .whitespacesAndNewlines)) == firstPid {
                ready = true
                break
            }
            Thread.sleep(forTimeInterval: 0.01)
        }
        expect(ready, "Child 1 installed SIG_IGN")

        let w1 = DispatchSemaphore(value: 0)
        tuner.stopCaffeinate { w1.signal() }
        expect(sigkillIntercepted.wait(timeout: .now() + 2.0) == .success, "Stop worker 1 must reach SIGKILL")

        _ = Darwin.kill(firstPid, SIGKILL)
        expect(w1.wait(timeout: .now() + 2.0) == .success, "Waiter 1 must complete after kill")

        expect(tuner.startCaffeinate().success, "Second start must succeed")
        let secondPid = tuner.currentCaffeinatePid ?? 0
        trackedPids.append(secondPid)
        expect(secondPid > 0 && secondPid != firstPid, "Second process must have distinct PID")
        expect(tuner.isCaffeinateRunning && tuner.currentCaffeinatePid == secondPid, "Second process must remain owned")

        let cleanupDone = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            _ = tuner.stopCaffeinateAndWait(timeout: 2.0)
            cleanupDone.signal()
        }
        expect(cleanupDone.wait(timeout: .now() + 2.5) == .success, "Second process cleanup must succeed")
        trackedPids.removeAll()
        print("PASS: test20_CaffeinateStaleStopCompletionDoesNotClearLaterProcess")
    }

    static func test21_CaffeinateMainThreadStopWaitReturnsFalseWithoutBlocking() {
        let (dir, url) = makeTempSnapshotURL()
        defer { try? FileManager.default.removeItem(at: dir) }

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let tuner = PowerTuner(
            snapshotFileURL: url,
            adminExecutor: { _ in (true, "ok") },
            managedPmsetReader: { _ in initialSnap },
            caffeinateProcessFactory: {
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sleep")
                p.arguments = ["10"]
                return p
            }
        )

        expect(Thread.isMainThread, "Test must run on MainThread")
        expect(tuner.startCaffeinate().success, "Start must succeed")
        childPid = tuner.currentCaffeinatePid ?? 0
        expect(childPid > 0, "Child PID must be valid")

        let res = tuner.stopCaffeinateAndWait(timeout: 2.0)
        expect(!res, "MainThread stopCaffeinateAndWait must return false without blocking")

        let deadline = Date().addingTimeInterval(2.0)
        while tuner.currentCaffeinatePid != nil && Date() < deadline {
            Thread.sleep(forTimeInterval: 0.01)
        }
        expect(tuner.currentCaffeinatePid == nil, "Background stop must still terminate child")
        childPid = 0
        print("PASS: test21_CaffeinateMainThreadStopWaitReturnsFalseWithoutBlocking")
    }
}
