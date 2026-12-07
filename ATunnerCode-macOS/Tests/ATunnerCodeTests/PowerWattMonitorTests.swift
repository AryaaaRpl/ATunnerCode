import Foundation
import Darwin

@main
struct PowerWattMonitorTestRunner {
    static func expect(_ condition: Bool, _ msg: String) {
        if !condition {
            fputs("FAIL: \(msg)\n", stderr)
            exit(1)
        }
    }

    static func makeTempDir() -> URL {
        let dir = FileManager.default.temporaryDirectory
            .appendingPathComponent("ATunnerCode_LivePkgTests_\(UUID().uuidString)")
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    static func waitUntil(timeout: TimeInterval = 2.0, _ predicate: () -> Bool) -> Bool {
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            if predicate() { return true }
            RunLoop.current.run(until: Date().addingTimeInterval(0.01))
        }
        return predicate()
    }

    static func main() {
        test1_DuplicateStartRejection()
        test2_StopDuringAuthorization()
        test3_StopDuringStartupHandshake()
        test4_SuccessfulStartupHandshake()
        test5_StartupTimeout()
        test6_FifoEofOnNormalStop()
        test7_FifoEofOnSimulatedCrash()
        test8_FifoOpenRaceTimeout()
        test9_FifoReplacementAndSymlinkRejection()
        test10_PidIdentityMismatch()
        test11_ExactChildPidTermination()
        test12_SigtermToSigkillEscalation()
        test13_UnconfirmedTerminationRetainsOwnership()
        test14_StaleGenerationIsolation()
        test15_BoundedTailReading()
        test16_AppendTruncateWithoutSparseGrowth()
        test17_NoMainActorFileIO()
        test18_DuplicateOneShotMeasurementRejection()
        test19_StopBeforeShellOpensFifoDefersCloseUntilAck()
        test20_StopImmediatelyAfterFifoAck()
        test21_ShellExitsBeforeAcknowledgement()
        test22_HandshakeTimeoutBeforeFifoAck()
        test23_StaleAcknowledgementFromPreviousSession()
        test24_RepeatedStopWhileWaitingForAck()
        test25_EmptyFifoAcknowledgementRejected()
        test26_AckTimeoutDoesNotCloseFifoAndPreservesOwnership()
        test27_StaleStopContinuationDoesNotMutateNewerSession()
        print("ALL 27 PowerWattMonitorTests PASSED")
    }

    static func fifoAckShellLine(runDir: String) -> String {
        let sid = (runDir as NSString).lastPathComponent.replacingOccurrences(of: "atunnercode_", with: "")
        return "printf '%s' '\(sid)' > '\(runDir)/fifo_opened' || exit 1"
    }

    // 1. Duplicate start rejection
    static func test1_DuplicateStartRejection() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var factoryCalls = 0
        var trackedPids: [pid_t] = []
        defer { for p in trackedPids where p > 0 { _ = Darwin.kill(p, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            processFactory: { _, _ in
                factoryCalls += 1
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sleep")
                p.arguments = ["10"]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "First start must succeed")
        if let pid = mgr.currentPid { trackedPids.append(pid) }
        expect(!mgr.start(onStop: {}), "Second start while authorizing must be rejected")
        expect(factoryCalls == 1, "Factory must only be called once (got \(factoryCalls))")

        let done = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            _ = mgr.stopAndWait(timeout: 2.0)
            done.signal()
        }
        expect(done.wait(timeout: .now() + 2.5) == .success, "Stop must complete")
        trackedPids.removeAll()
        print("PASS: test1_DuplicateStartRejection")
    }

    // 2. Stop during authorization
    static func test2_StopDuringAuthorization() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            stopGraceTimeout: 0.2,
            processFactory: { _, _ in
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sleep")
                p.arguments = ["10"]
                return p
            }
        )

        var stopCalled = false
        expect(mgr.start(onStop: { stopCalled = true }), "Start must succeed")
        childPid = mgr.currentPid ?? 0
        expect(mgr.currentState == .authorizing, "State must be .authorizing")

        var stopped = false
        let waitDone = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            stopped = mgr.stopAndWait(timeout: 2.0)
            waitDone.signal()
        }
        expect(waitDone.wait(timeout: .now() + 2.5) == .success && stopped, "Stop during authorization must succeed")
        expect(waitUntil(timeout: 1.0) { stopCalled }, "onStop must fire")
        expect(mgr.currentState == .stopped, "State must be .stopped")
        expect(mgr.currentPid == nil, "PID must be cleared")
        childPid = 0
        print("PASS: test2_StopDuringAuthorization")
    }

    // 3. Stop during startup handshake (after shell_started, before ready)
    static func test3_StopDuringStartupHandshake() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 2.0,
            stopGraceTimeout: 0.2,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                \(fifoAckShellLine(runDir: runDir))
                /bin/cat <&3 >/dev/null 2>&1
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "Start must succeed")
        childPid = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .launchingPowermetrics }, "Must reach .launchingPowermetrics")

        var stopped = false
        let done = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            stopped = mgr.stopAndWait(timeout: 2.0)
            done.signal()
        }
        expect(done.wait(timeout: .now() + 2.5) == .success && stopped, "Stop during handshake must confirm exit")
        expect(mgr.currentState == .stopped, "State must be .stopped")
        childPid = 0
        print("PASS: test3_StopDuringStartupHandshake")
    }

    // 4. Successful startup handshake
    static func test4_SuccessfulStartupHandshake() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var observedStates: [LivePkgStreamState] = []
        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 2.0,
            stopGraceTimeout: 0.5,
            logPollInterval: 0.05,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/power.log' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                \(fifoAckShellLine(runDir: runDir))
                /usr/bin/touch '\(runDir)/pm_launched' || exit 1
                /usr/bin/touch '\(runDir)/ready' || exit 1
                /bin/cat <&3 >/dev/null 2>&1
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStateChange: { observedStates.append($0) }, onStop: {}), "Start must succeed")
        childPid = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .running }, "Must reach .running")
        expect(observedStates.contains(.authorizing), "Must observe .authorizing")
        expect(observedStates.contains(.launchingPowermetrics), "Must observe .launchingPowermetrics")
        expect(observedStates.contains(.running), "Must observe .running")

        let done = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            _ = mgr.stopAndWait(timeout: 2.0)
            done.signal()
        }
        expect(done.wait(timeout: .now() + 2.5) == .success, "Stop must succeed")
        childPid = 0
        print("PASS: test4_SuccessfulStartupHandshake")
    }

    // 5. Startup timeout
    static func test5_StartupTimeout() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 0.15,
            stopGraceTimeout: 0.2,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                \(fifoAckShellLine(runDir: runDir))
                /bin/cat <&3 >/dev/null 2>&1
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        var stopped = false
        expect(mgr.start(onStop: { stopped = true }), "Start must succeed")
        childPid = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.5) { stopped }, "Startup timeout must trigger cleanup and onStop")
        if case .failed = mgr.currentState {
            // expected
        } else {
            expect(false, "Expected .failed state on timeout, got \(mgr.currentState)")
        }
        expect(mgr.currentPid == nil, "PID must be cleared after timeout cleanup")
        childPid = 0
        print("PASS: test5_StartupTimeout")
    }

    // 6. FIFO EOF on normal stop
    static func test6_FifoEofOnNormalStop() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var capturedRunDir = ""
        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 2.0,
            stopGraceTimeout: 1.0,
            processFactory: { _, runDir in
                capturedRunDir = runDir
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/power.log' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                \(fifoAckShellLine(runDir: runDir))
                /usr/bin/touch '\(runDir)/ready' || exit 1
                /bin/cat <&3 >/dev/null 2>&1
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "Start must succeed")
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .running }, "Must reach .running")

        var ok = false
        let done = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            ok = mgr.stopAndWait(timeout: 2.0)
            done.signal()
        }
        expect(done.wait(timeout: .now() + 2.5) == .success && ok, "FIFO EOF must allow clean stop")
        expect(!FileManager.default.fileExists(atPath: capturedRunDir), "Session dir must be removed on exit")
        print("PASS: test6_FifoEofOnNormalStop")
    }

    // 7. FIFO EOF on simulated application crash
    static func test7_FifoEofOnSimulatedCrash() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var capturedRunDir = ""
        var stopped = false
        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 2.0,
            processFactory: { _, runDir in
                capturedRunDir = runDir
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/power.log' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                \(fifoAckShellLine(runDir: runDir))
                /usr/bin/touch '\(runDir)/ready' || exit 1
                /bin/cat <&3 >/dev/null 2>&1
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStop: { stopped = true }), "Start must succeed")
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .running }, "Must reach .running")

        // Simulate kernel closing app's O_RDWR FIFO descriptor on SIGKILL crash
        mgr.closeFifoDescriptorForTesting()
        expect(waitUntil(timeout: 2.0) { stopped }, "Watchdog must exit on FIFO EOF after crash")
        expect(!FileManager.default.fileExists(atPath: capturedRunDir), "Session dir must be cleaned up")
        print("PASS: test7_FifoEofOnSimulatedCrash")
    }

    // 8. FIFO open-race timeout (writer disappears before reader opens FIFO)
    static func test8_FifoOpenRaceTimeout() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        // Spawn a short-lived dummy app process that exits immediately
        let dummy = Process()
        dummy.executableURL = URL(fileURLWithPath: "/usr/bin/true")
        try? dummy.run()
        let deadPid = dummy.processIdentifier
        dummy.waitUntilExit()

        let runDir = dir.appendingPathComponent("open_race_\(UUID().uuidString)").path
        let fifoPath = (runDir as NSString).appendingPathComponent("control.fifo")
        let sh = """
        /bin/mkdir -m 0755 '\(runDir)' || exit 1
        /usr/bin/mkfifo -m 0600 '\(fifoPath)' || exit 1
        SH_PID=$$
        ( /bin/sleep 1; /bin/kill -0 \(deadPid) 2>/dev/null || /bin/kill -TERM "$SH_PID" 2>/dev/null ) &
        GUARD_PID=$!
        exec 3< '\(fifoPath)'
        /bin/kill -TERM "$GUARD_PID" 2>/dev/null || true
        """

        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/bin/sh")
        p.arguments = ["-c", sh]
        let t0 = Date()
        try? p.run()
        p.waitUntilExit()
        let elapsed = Date().timeIntervalSince(t0)
        expect(elapsed < 2.5, "Open-race guard must terminate shell without hanging (elapsed=\(elapsed)s)")
        expect(p.terminationStatus != 0, "Guarded shell must exit non-zero when writer vanished")
        print("PASS: test8_FifoOpenRaceTimeout")
    }

    // 9. FIFO replacement and symlink rejection
    static func test9_FifoReplacementAndSymlinkRejection() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        let target = dir.appendingPathComponent("real_file.txt")
        try? Data("x".utf8).write(to: target)

        let symlinkFifo = dir.appendingPathComponent("sym.fifo")
        try? FileManager.default.createSymbolicLink(at: symlinkFifo, withDestinationURL: target)

        expect(!LivePkgStreamManager.isRegularFifoWithoutSymlink(atPath: symlinkFifo.path), "Swift lstat must reject symlink")
        expect(!LivePkgStreamManager.isRegularFifoWithoutSymlink(atPath: target.path), "Swift lstat must reject regular file")

        let sh = Process()
        sh.executableURL = URL(fileURLWithPath: "/bin/sh")
        sh.arguments = ["-c", "[ -p '\(symlinkFifo.path)' ] && [ ! -L '\(symlinkFifo.path)' ]"]
        try? sh.run()
        sh.waitUntilExit()
        expect(sh.terminationStatus != 0, "Shell [ -p ] && [ ! -L ] must reject symlink")
        print("PASS: test9_FifoReplacementAndSymlinkRejection")
    }

    // 10. PID identity mismatch
    static func test10_PidIdentityMismatch() {
        let appPid = ProcessInfo.processInfo.processIdentifier
        let appUid = Darwin.getuid()
        let wrongLstart = "Thu Jan  1 00:00:00 1970"

        let sh = Process()
        sh.executableURL = URL(fileURLWithPath: "/bin/sh")
        sh.arguments = [
            "-c",
            "CUR_ID=$(/bin/ps -p \(appPid) -o uid=,lstart= 2>/dev/null | /usr/bin/awk '{$1=$1;print}'); [ \"$CUR_ID\" = \"\(appUid) \(wrongLstart)\" ]"
        ]
        try? sh.run()
        sh.waitUntilExit()
        expect(sh.terminationStatus != 0, "Mismatched lstart must fail identity check")

        let realLstart = LivePkgStreamManager.queryProcessLstart(pid: appPid) ?? ""
        expect(!realLstart.isEmpty, "Real lstart must be non-empty")
        let shOk = Process()
        shOk.executableURL = URL(fileURLWithPath: "/bin/sh")
        shOk.arguments = [
            "-c",
            "CUR_ID=$(/bin/ps -p \(appPid) -o uid=,lstart= 2>/dev/null | /usr/bin/awk '{$1=$1;print}'); [ \"$CUR_ID\" = \"\(appUid) \(realLstart)\" ]"
        ]
        try? shOk.run()
        shOk.waitUntilExit()
        expect(shOk.terminationStatus == 0, "Matching uid+lstart must pass identity check")
        print("PASS: test10_PidIdentityMismatch")
    }

    // 11. Exact child PID termination
    static func test11_ExactChildPidTermination() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 2.0,
            stopGraceTimeout: 1.0,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/power.log' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                \(fifoAckShellLine(runDir: runDir))
                /bin/sleep 20 &
                PM_PID=$!
                echo "$PM_PID" > '\(runDir)/child.pid'
                /usr/bin/touch '\(runDir)/ready' || exit 1
                ( /bin/cat <&3 >/dev/null 2>&1 ) &
                EOF_PID=$!
                while /bin/kill -0 "$EOF_PID" 2>/dev/null && /bin/kill -0 "$PM_PID" 2>/dev/null; do /bin/sleep 0.05; done
                /bin/kill -TERM "$PM_PID" 2>/dev/null || true
                wait "$PM_PID" 2>/dev/null || true
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "Start must succeed")
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .running }, "Must reach .running")

        let pidFile = dir.contentsOfDirectoryPathPrefix("atunnercode_")?.appendingPathComponent("child.pid")
        if let pf = pidFile, let text = try? String(contentsOf: pf, encoding: .utf8) {
            childPid = pid_t(text.trimmingCharacters(in: .whitespacesAndNewlines)) ?? 0
        }
        expect(childPid > 0 && Darwin.kill(childPid, 0) == 0, "Direct child sleep PID must be alive")

        let done = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            _ = mgr.stopAndWait(timeout: 2.0)
            done.signal()
        }
        expect(done.wait(timeout: .now() + 2.5) == .success, "Stop must succeed")
        expect(Darwin.kill(childPid, 0) != 0 && errno == ESRCH, "Exact child PID must be terminated")
        childPid = 0
        print("PASS: test11_ExactChildPidTermination")
    }

    // 12. SIGTERM to SIGKILL escalation
    static func test12_SigtermToSigkillEscalation() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        let pyReady = dir.appendingPathComponent("py_ready.txt").path
        var stubPid: pid_t = 0
        defer { if stubPid > 0 { _ = Darwin.kill(stubPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 3.0,
            stopGraceTimeout: 2.0,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/power.log' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                \(fifoAckShellLine(runDir: runDir))
                /usr/bin/python3 -c "import os,signal,time; signal.signal(signal.SIGTERM,signal.SIG_IGN); open('\(pyReady)','w').write(str(os.getpid())); time.sleep(20)" &
                PM_PID=$!
                /usr/bin/touch '\(runDir)/ready' || exit 1
                /bin/cat <&3 >/dev/null 2>&1
                /bin/kill -TERM "$PM_PID" 2>/dev/null || true
                /bin/sleep 0.15
                if /bin/kill -0 "$PM_PID" 2>/dev/null; then
                  /bin/kill -KILL "$PM_PID" 2>/dev/null || true
                fi
                wait "$PM_PID" 2>/dev/null || true
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "Start must succeed")
        expect(waitUntil(timeout: 3.0) { mgr.currentState == .running && FileManager.default.fileExists(atPath: pyReady) }, "Python SIG_IGN child must be ready")
        if let text = try? String(contentsOfFile: pyReady, encoding: .utf8) {
            stubPid = pid_t(text.trimmingCharacters(in: .whitespacesAndNewlines)) ?? 0
        }
        expect(stubPid > 0, "Stub PID must be valid")

        var ok = false
        let done = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            ok = mgr.stopAndWait(timeout: 2.5)
            done.signal()
        }
        expect(done.wait(timeout: .now() + 3.0) == .success && ok, "SIGKILL escalation must finish cleanly")
        expect(Darwin.kill(stubPid, 0) != 0 && errno == ESRCH, "SIGTERM-resistant child must be dead via SIGKILL")
        stubPid = 0
        print("PASS: test12_SigtermToSigkillEscalation")
    }

    // 13. Unconfirmed termination retains ownership
    static func test13_UnconfirmedTerminationRetainsOwnership() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }
        let readyFile = dir.appendingPathComponent("unconfirmed_ready.txt").path

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            stopGraceTimeout: 0.05,
            processFactory: { _, _ in
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/usr/bin/python3")
                p.arguments = ["-c", "import os,signal,time; signal.signal(signal.SIGTERM,signal.SIG_IGN); open('\(readyFile)','w').write(str(os.getpid())); time.sleep(20)"]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "Start must succeed")
        expect(waitUntil(timeout: 2.0) { FileManager.default.fileExists(atPath: readyFile) }, "Child installed SIG_IGN")
        childPid = mgr.currentPid ?? 0
        expect(childPid > 0, "Child PID must be valid")

        var waitRes = true
        let done = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            waitRes = mgr.stopAndWait(timeout: 0.2)
            done.signal()
        }
        expect(done.wait(timeout: .now() + 2.0) == .success, "stopAndWait must return on caller timeout")
        expect(!waitRes, "stopAndWait must return false when exit is unconfirmed")
        expect(mgr.currentState == .stopping, "State must stay .stopping while exit unconfirmed")
        expect(mgr.currentPid == childPid, "Ownership must remain retained")
        expect(!mgr.start(onStop: {}), "New start must be rejected while .stopping")

        _ = Darwin.kill(childPid, SIGKILL)
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .stopped && mgr.currentPid == nil }, "Eventual kill must transition to .stopped")
        childPid = 0
        print("PASS: test13_UnconfirmedTerminationRetainsOwnership")
    }

    // 14. Stale generation isolation
    static func test14_StaleGenerationIsolation() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var launchIdx = 0
        var trackedPids: [pid_t] = []
        defer { for p in trackedPids where p > 0 { _ = Darwin.kill(p, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 2.0,
            stopGraceTimeout: 0.2,
            processFactory: { _, runDir in
                launchIdx += 1
                let idx = launchIdx
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/power.log' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                \(fifoAckShellLine(runDir: runDir))
                /usr/bin/touch '\(runDir)/ready' || exit 1
                /bin/cat <&3 >/dev/null 2>&1
                if [ "\(idx)" = "1" ]; then /bin/sleep 0.1; fi
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "Start 1 must succeed")
        if let p1 = mgr.currentPid { trackedPids.append(p1) }
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .running }, "Session 1 must reach .running")

        let d1 = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            _ = mgr.stopAndWait(timeout: 2.0)
            d1.signal()
        }
        expect(d1.wait(timeout: .now() + 2.5) == .success, "Session 1 must stop")

        expect(mgr.start(onStop: {}), "Start 2 must succeed")
        let p2 = mgr.currentPid ?? 0
        trackedPids.append(p2)
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .running }, "Session 2 must reach .running")
        Thread.sleep(forTimeInterval: 0.2)
        expect(mgr.currentState == .running && mgr.currentPid == p2, "Session 2 must remain running and owned")

        let d2 = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            _ = mgr.stopAndWait(timeout: 2.0)
            d2.signal()
        }
        expect(d2.wait(timeout: .now() + 2.5) == .success, "Session 2 stop must succeed")
        trackedPids.removeAll()
        print("PASS: test14_StaleGenerationIsolation")
    }

    // 15. Bounded tail reading
    static func test15_BoundedTailReading() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }
        let logFile = dir.appendingPathComponent("big.log")

        var content = String(repeating: "CPU 0 frequency: 1900 MHz\n", count: 5000) // > 125 KB
        content += "Package Power: 6.42 W\n"
        try? Data(content.utf8).write(to: logFile)

        let parsed = LivePkgStreamManager.readTailSample(from: logFile.path, maxTailBytes: 16_384)
        expect(parsed != nil, "Tail reader must parse sample")
        expect(abs((parsed?.watts ?? 0) - 6.42) < 0.001, "Expected 6.42 W, got \(parsed?.watts ?? -1)")

        let mwLog = dir.appendingPathComponent("mw.log")
        try? Data("Combined Power (CPU + GPU + ANE): 4510 mW\n".utf8).write(to: mwLog)
        let parsedMw = LivePkgStreamManager.readTailSample(from: mwLog.path, maxTailBytes: 16_384)
        expect(abs((parsedMw?.watts ?? 0) - 4.51) < 0.001, "Expected 4.51 W from mW, got \(parsedMw?.watts ?? -1)")
        print("PASS: test15_BoundedTailReading")
    }

    // 16. Append/truncate behavior without sparse-file growth
    static func test16_AppendTruncateWithoutSparseGrowth() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }
        let logPath = dir.appendingPathComponent("append.log").path

        let sh = """
        LOG_PATH='\(logPath)'
        : > "$LOG_PATH"
        LINE="0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        i=0
        while [ $i -lt 300 ]; do
          echo "$LINE" >> "$LOG_PATH"
          i=$((i+1))
        done
        : > "$LOG_PATH"
        echo "Package Power: 4.10 W" >> "$LOG_PATH"
        """
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/bin/sh")
        p.arguments = ["-c", sh]
        try? p.run()
        p.waitUntilExit()

        let data = try? Data(contentsOf: URL(fileURLWithPath: logPath))
        expect((data?.count ?? 0) > 0 && (data?.count ?? 9999) < 256, "Truncated O_APPEND log must stay small (bytes=\(data?.count ?? -1))")
        expect(data?.first != 0, "Truncated O_APPEND log must not start with sparse NUL bytes")
        let parsed = LivePkgStreamManager.readTailSample(from: logPath)
        expect(abs((parsed?.watts ?? 0) - 4.10) < 0.001, "Must parse 4.10 W after truncate")
        print("PASS: test16_AppendTruncateWithoutSparseGrowth")
    }

    // 17. No MainActor file I/O
    static func test17_NoMainActorFileIO() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }
        var logFilePath = ""

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 2.0,
            stopGraceTimeout: 0.5,
            logPollInterval: 0.05,
            processFactory: { _, runDir in
                logFilePath = (runDir as NSString).appendingPathComponent("power.log")
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                echo "Package Power: 8.88 W" >> '\(runDir)/power.log'
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                \(fifoAckShellLine(runDir: runDir))
                /usr/bin/touch '\(runDir)/ready' || exit 1
                /bin/cat <&3 >/dev/null 2>&1
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "Start must succeed")
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .running && mgr.cachedLivePkgWatts != nil }, "Background log reader must populate cache")

        // Delete log file on disk; MainThread read must still return cached in-memory sample without disk I/O
        try? FileManager.default.removeItem(atPath: logFilePath)
        expect(Thread.isMainThread, "Check must run on MainThread")
        let cached = mgr.cachedLivePkgWatts
        expect(abs((cached?.watts ?? 0) - 8.88) < 0.001, "MainThread must read cached value without touching disk")

        let done = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            _ = mgr.stopAndWait(timeout: 2.0)
            done.signal()
        }
        expect(done.wait(timeout: .now() + 2.5) == .success, "Stop must succeed")
        print("PASS: test17_NoMainActorFileIO")
    }

    // 18. Duplicate one-shot measurement rejection
    static func test18_DuplicateOneShotMeasurementRejection() {
        final class Counter: @unchecked Sendable {
            private let lock = NSLock()
            private var value = 0
            func inc() { lock.lock(); value += 1; lock.unlock() }
            var current: Int { lock.lock(); defer { lock.unlock() }; return value }
        }
        let gate = DispatchSemaphore(value: 0)
        let started = DispatchSemaphore(value: 0)
        let counter = Counter()

        let tm = MainActor.assumeIsolated {
            TelemetryManager(
                hardware: HardwareProfile(manufacturer: "Apple Inc.", modelIdentifier: "Mac", osVersion: "macOS", architecture: "x86_64", cpuName: "CPU", physicalCores: 4, logicalProcessors: 8, totalRamGB: 16, gpuSummary: "GPU", baseFreqGhz: 1.9, isAppleSilicon: false),
                capabilities: PowerCapabilities(supportsLowPowerMode: true, supportsPowerNap: true, supportsTcpKeepAlive: true, supportsProximityWake: true, supportsCpuFrequencyCap: false, xcpmMode: 1, xcpmLpmEnabled: false, xcpmLpmMaxGhz: 2.6, xcpmMinGhz: 0.4, xcpmMaxGhz: 4.2),
                cpuSample: CpuSample(loadPercent: 10, estimatedGhz: 1.4, thermalState: .nominal, thermalLabel: "Nominal", estimatedTempC: 48.0, powerSource: .ac(batteryPercent: 80, isCharging: false)),
                memory: MemorySnapshot(totalGB: 16, usedGB: 8, freeGB: 8, activeGB: 4, wiredGB: 2, compressedGB: 2, inactiveGB: 1, loadPercent: 50, pressureLabel: "Normal"),
                powerState: LivePowerState(lowPowerMode: false, powerNap: true, tcpKeepAlive: true, proximityWake: true, caffeinateActive: false, detectedModeLabel: "Balanced", summaryDetail: "OK"),
                powerWatt: PowerWattSample(systemWatts: 10, batteryWatts: 0, adapterInputWatts: 10, adapterRatedWatts: 65, voltageVolts: 12, amperageAmps: 0, sourceLabel: "Test", isHardwareSensor: false),
                healthReport: HardwareHealthReport(healthScore: 95, batteryHealthPercent: 92, batteryCycleCount: 150, batteryCondition: "Normal", thermalDiagnostic: "Nominal", thermalAdvice: "OK", diskFreeGB: 120.0, diskTotalGB: 256.0, userCacheSizeMB: 250.0),
                cpuMonitor: CpuMonitor(),
                pkgOnceMeasurer: {
                    counter.inc()
                    started.signal()
                    _ = gate.wait(timeout: .now() + 2.0)
                    return (true, "Package Power: 7.00 W")
                }
            )
        }

        MainActor.assumeIsolated {
            tm.measurePkgPowerOnce()
        }
        expect(started.wait(timeout: .now() + 2.0) == .success, "First one-shot measurement must start")
        MainActor.assumeIsolated {
            tm.measurePkgPowerOnce() // duplicate while in-flight
        }
        let countDuring = counter.current
        expect(countDuring == 1, "Duplicate one-shot measurement must be rejected (count=\(countDuring))")

        gate.signal()
        expect(waitUntil(timeout: 2.0) { MainActor.assumeIsolated { tm.pkgPowerSummary == "Package Power: 7.00 W" } }, "First measurement must complete")
        print("PASS: test18_DuplicateOneShotMeasurementRejection")
    }

    // 19. Stop requested before the shell opens the FIFO (defers close until fifo_opened ack)
    static func test19_StopBeforeShellOpensFifoDefersCloseUntilAck() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }
        let allowOpenFile = dir.appendingPathComponent("allow_open").path
        let eofSeenFile = dir.appendingPathComponent("eof_seen").path

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 3.0,
            stopGraceTimeout: 2.0,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                while [ ! -f '\(allowOpenFile)' ]; do /bin/sleep 0.01; done
                exec 3< '\(runDir)/control.fifo'
                \(fifoAckShellLine(runDir: runDir))
                /bin/cat <&3 >/dev/null 2>&1
                /usr/bin/touch '\(eofSeenFile)'
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "Start must succeed")
        childPid = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .launchingPowermetrics }, "Must reach .launchingPowermetrics (app opened O_RDWR)")

        let stopDone = DispatchSemaphore(value: 0)
        var stopFiredEarly = false
        mgr.stop {
            stopFiredEarly = true
            stopDone.signal()
        }
        expect(mgr.currentState == .stopping, "State must be .stopping while awaiting fifo_opened ack")
        expect(!stopFiredEarly, "Stop must not complete before shell acknowledges FIFO open")

        // Now allow the shell to execute exec 3< and write fifo_opened
        FileManager.default.createFile(atPath: allowOpenFile, contents: Data())
        expect(stopDone.wait(timeout: .now() + 3.0) == .success, "Stop must complete once shell acks fifo_opened and receives EOF")
        expect(FileManager.default.fileExists(atPath: eofSeenFile), "Shell must have observed clean EOF on cat <&3")
        expect(mgr.currentState == .stopped, "State must transition to .stopped")
        childPid = 0
        print("PASS: test19_StopBeforeShellOpensFifoDefersCloseUntilAck")
    }

    // 20. Stop requested immediately after FIFO-open acknowledgement
    static func test20_StopImmediatelyAfterFifoAck() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }
        let ackMarker = dir.appendingPathComponent("ack_written").path

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 2.0,
            stopGraceTimeout: 1.0,
            processFactory: { _, runDir in
                let sessionId = (runDir as NSString).lastPathComponent.replacingOccurrences(of: "atunnercode_", with: "")
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                printf '%s' '\(sessionId)' > '\(runDir)/fifo_opened' || exit 1
                /usr/bin/touch '\(ackMarker)'
                /bin/cat <&3 >/dev/null 2>&1
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "Start must succeed")
        childPid = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.0) { FileManager.default.fileExists(atPath: ackMarker) }, "Shell must write session-scoped fifo_opened ack")

        var stopped = false
        let done = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            stopped = mgr.stopAndWait(timeout: 2.0)
            done.signal()
        }
        expect(done.wait(timeout: .now() + 2.5) == .success && stopped, "Immediate stop after fifo_opened ack must succeed")
        expect(mgr.currentState == .stopped, "State must be .stopped")
        childPid = 0
        print("PASS: test20_StopImmediatelyAfterFifoAck")
    }

    // 21. Shell exits before acknowledgement
    static func test21_ShellExitsBeforeAcknowledgement() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 5.0,
            stopGraceTimeout: 1.0,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                /bin/sleep 0.05
                exit 1
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        var onStopCalled = false
        expect(mgr.start(onStop: { onStopCalled = true }), "Start must succeed")
        expect(waitUntil(timeout: 2.0) { onStopCalled }, "Early shell exit before ack must trigger onStop promptly")
        if case .failed = mgr.currentState {
            // expected
        } else {
            expect(false, "Expected .failed when shell exits non-zero before ack, got \(mgr.currentState)")
        }
        expect(mgr.currentPid == nil, "PID must be cleared")
        print("PASS: test21_ShellExitsBeforeAcknowledgement")
    }

    // 22. Handshake timeout before FIFO acknowledgement
    static func test22_HandshakeTimeoutBeforeFifoAck() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 0.15,
            stopGraceTimeout: 0.3,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                /bin/sleep 10
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        var stopped = false
        expect(mgr.start(onStop: { stopped = true }), "Start must succeed")
        childPid = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.0) { stopped }, "Handshake timeout before fifo_opened must terminate and fire onStop")
        if case .failed = mgr.currentState {
            // expected
        } else {
            expect(false, "Expected .failed on handshake timeout, got \(mgr.currentState)")
        }
        expect(mgr.currentPid == nil, "PID must be cleared after timeout")
        childPid = 0
        print("PASS: test22_HandshakeTimeoutBeforeFifoAck")
    }

    // 23. Stale/mismatched acknowledgement from another session cannot advance current session
    static func test23_StaleAcknowledgementFromPreviousSession() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 0.25,
            stopGraceTimeout: 0.3,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                printf '%s' 'stale-previous-session-id' > '\(runDir)/fifo_opened' || exit 1
                /usr/bin/touch '\(runDir)/ready' || exit 1
                /bin/cat <&3 >/dev/null 2>&1
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        var stopped = false
        expect(mgr.start(onStop: { stopped = true }), "Start must succeed")
        childPid = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.0) { stopped }, "Mismatched session ack must be rejected and time out")
        if case .failed = mgr.currentState {
            // expected
        } else {
            expect(false, "Mismatched ack must not transition to .running; got \(mgr.currentState)")
        }
        childPid = 0
        print("PASS: test23_StaleAcknowledgementFromPreviousSession")
    }

    // 24. Repeated stop requests while waiting for acknowledgement
    static func test24_RepeatedStopWhileWaitingForAck() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }
        let allowOpenFile = dir.appendingPathComponent("allow_open_multi").path

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 3.0,
            stopGraceTimeout: 2.0,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                while [ ! -f '\(allowOpenFile)' ]; do /bin/sleep 0.01; done
                exec 3< '\(runDir)/control.fifo'
                \(fifoAckShellLine(runDir: runDir))
                /bin/cat <&3 >/dev/null 2>&1
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "Start must succeed")
        childPid = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .launchingPowermetrics }, "Must reach .launchingPowermetrics")

        let lock = NSLock()
        var c1 = 0, c2 = 0, c3 = 0
        let w1 = DispatchSemaphore(value: 0)
        let w2 = DispatchSemaphore(value: 0)
        let w3 = DispatchSemaphore(value: 0)

        mgr.stop { lock.lock(); c1 += 1; lock.unlock(); w1.signal() }
        mgr.stop { lock.lock(); c2 += 1; lock.unlock(); w2.signal() }
        mgr.stop { lock.lock(); c3 += 1; lock.unlock(); w3.signal() }

        lock.lock(); let pre = (c1, c2, c3); lock.unlock()
        expect(pre == (0, 0, 0), "No waiter may fire before fifo_opened ack: \(pre)")

        FileManager.default.createFile(atPath: allowOpenFile, contents: Data())
        expect(w1.wait(timeout: .now() + 3.0) == .success, "Waiter 1 must fire")
        expect(w2.wait(timeout: .now() + 3.0) == .success, "Waiter 2 must fire")
        expect(w3.wait(timeout: .now() + 3.0) == .success, "Waiter 3 must fire")
        lock.lock(); let post = (c1, c2, c3); lock.unlock()
        expect(post == (1, 1, 1), "Each joined stop waiter must fire exactly once: \(post)")
        expect(mgr.currentState == .stopped, "State must be .stopped")
        childPid = 0
        print("PASS: test24_RepeatedStopWhileWaitingForAck")
    }

    // 25. Empty fifo_opened acknowledgement must be rejected
    static func test25_EmptyFifoAcknowledgementRejected() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 0.2,
            stopGraceTimeout: 0.3,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                exec 3< '\(runDir)/control.fifo'
                /usr/bin/touch '\(runDir)/fifo_opened' || exit 1
                /usr/bin/touch '\(runDir)/ready' || exit 1
                /bin/cat <&3 >/dev/null 2>&1
                /bin/rm -rf '\(runDir)'
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        var stopped = false
        expect(mgr.start(onStop: { stopped = true }), "Start must succeed")
        childPid = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.0) { stopped }, "Empty fifo_opened ack must be rejected and time out")
        if case .failed = mgr.currentState {
            // expected
        } else {
            expect(false, "Empty fifo_opened must not transition to .running; got \(mgr.currentState)")
        }
        childPid = 0
        print("PASS: test25_EmptyFifoAcknowledgementRejected")
    }

    // 26. Ack timeout does not close FIFO descriptor and preserves .stopping ownership
    static func test26_AckTimeoutDoesNotCloseFifoAndPreservesOwnership() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var childPid: pid_t = 0
        defer { if childPid > 0 { _ = Darwin.kill(childPid, SIGKILL) } }

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 0.15,
            stopGraceTimeout: 0.2,
            processFactory: { _, runDir in
                let sh = """
                /bin/mkdir -m 0755 '\(runDir)' || exit 1
                /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                /usr/bin/touch '\(runDir)/shell_started' || exit 1
                /bin/sleep 10
                """
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                p.arguments = ["-c", sh]
                return p
            }
        )

        expect(mgr.start(onStop: {}), "Start must succeed")
        childPid = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .launchingPowermetrics }, "Must reach .launchingPowermetrics with open FIFO")
        expect(mgr.hasOpenFifoDescriptor, "FIFO descriptor must be open")

        var waitRes = true
        let done = DispatchSemaphore(value: 0)
        DispatchQueue.global().async {
            waitRes = mgr.stopAndWait(timeout: 0.35)
            done.signal()
        }
        expect(done.wait(timeout: .now() + 2.0) == .success, "stopAndWait must return after timeout")
        expect(!waitRes, "stopAndWait must return false when fifo_opened ack timed out")
        expect(mgr.currentState == .stopping, "State must stay .stopping when ack times out (got \(mgr.currentState))")
        expect(mgr.hasOpenFifoDescriptor, "FIFO descriptor must NOT be closed solely due to ack timeout")
        expect(mgr.currentPid == childPid, "Process ownership must remain retained")
        expect(!mgr.start(onStop: {}), "New start must be rejected while .stopping")

        // Now kill child process; terminationHandler finalizes and closes FIFO
        _ = Darwin.kill(childPid, SIGKILL)
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .stopped && mgr.currentPid == nil }, "Confirmed exit must finalize to .stopped")
        expect(!mgr.hasOpenFifoDescriptor, "FIFO descriptor must be closed after confirmed exit")
        childPid = 0
        print("PASS: test26_AckTimeoutDoesNotCloseFifoAndPreservesOwnership")
    }

    // 27. Stale stopQueue continuation from an older session must not mutate a newer session's FIFO/pending-close state
    static func test27_StaleStopContinuationDoesNotMutateNewerSession() {
        let dir = makeTempDir()
        defer { try? FileManager.default.removeItem(at: dir) }

        var pid1: pid_t = 0
        var pid2: pid_t = 0
        defer {
            if pid1 > 0 { _ = Darwin.kill(pid1, SIGKILL) }
            if pid2 > 0 { _ = Darwin.kill(pid2, SIGKILL) }
        }

        var sessionCount = 0
        var runDir2 = ""

        let mgr = LivePkgStreamManager(
            runBaseDir: dir.path,
            startupTimeout: 0.4,
            stopGraceTimeout: 0.2,
            processFactory: { _, runDir in
                sessionCount += 1
                let p = Process()
                p.executableURL = URL(fileURLWithPath: "/bin/sh")
                if sessionCount == 1 {
                    let sh = """
                    /bin/mkdir -m 0755 '\(runDir)' || exit 1
                    /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                    /usr/bin/touch '\(runDir)/shell_started' || exit 1
                    /bin/sleep 10
                    """
                    p.arguments = ["-c", sh]
                } else {
                    runDir2 = runDir
                    let ackLine = fifoAckShellLine(runDir: runDir)
                    let sh = """
                    /bin/mkdir -m 0755 '\(runDir)' || exit 1
                    /usr/bin/mkfifo -m 0600 '\(runDir)/control.fifo' || exit 1
                    /usr/bin/touch '\(runDir)/shell_started' || exit 1
                    while [ ! -f '\(runDir)/allow_ack' ]; do /bin/sleep 0.02; done
                    exec 3< '\(runDir)/control.fifo'
                    \(ackLine)
                    /bin/cat <&3 >/dev/null 2>&1
                    /bin/rm -rf '\(runDir)'
                    """
                    p.arguments = ["-c", sh]
                }
                return p
            }
        )

        // Start session 1 and initiate stop so its stopQueue continuation blocks on ackSem.wait(0.4s)
        expect(mgr.start(onStop: {}), "Session 1 start must succeed")
        pid1 = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .launchingPowermetrics }, "Session 1 must reach .launchingPowermetrics")
        expect(mgr.hasOpenFifoDescriptor, "Session 1 FIFO descriptor must be open")

        mgr.stop()
        expect(mgr.currentState == .stopping, "Session 1 must enter .stopping")
        expect(mgr.hasPendingFifoCloseAfterAck, "Session 1 must set pendingFifoCloseAfterAck")

        // Kill session 1 so terminationHandler finalizes it to .stopped while session 1's stopQueue closure is still waiting on ackSem
        _ = Darwin.kill(pid1, SIGKILL)
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .stopped }, "Session 1 must finalize to .stopped on exit")
        pid1 = 0

        // Let part of session 1's 0.4s ackSem.wait elapse so session 1 times out BEFORE session 2's 0.4s startupTimeout
        Thread.sleep(forTimeInterval: 0.22)

        // Start session 2 before session 1's 0.4s ackSem.wait expires
        var session2Stopped = false
        expect(mgr.start(onStop: { session2Stopped = true }), "Session 2 start must succeed")
        pid2 = mgr.currentPid ?? 0
        expect(waitUntil(timeout: 2.0) { mgr.currentState == .launchingPowermetrics }, "Session 2 must reach .launchingPowermetrics")
        expect(mgr.hasOpenFifoDescriptor, "Session 2 FIFO descriptor must be open")

        // Stop session 2 before its fifo_opened ack so session 2 also owns pendingFifoCloseAfterAck
        mgr.stop()
        expect(mgr.currentState == .stopping, "Session 2 must enter .stopping")
        expect(mgr.hasPendingFifoCloseAfterAck, "Session 2 must set pendingFifoCloseAfterAck")
        expect(mgr.hasOpenFifoDescriptor, "Session 2 FIFO descriptor must remain open while waiting for ack")

        // Wait past session 1's 0.4s ackSem.wait timeout (while session 2's startupTimeout has not yet expired)
        Thread.sleep(forTimeInterval: 0.25)

        expect(mgr.currentState == .stopping, "Stale session 1 continuation must not alter session 2 state (got \(mgr.currentState))")
        expect(mgr.currentPid == pid2, "Stale session 1 continuation must not alter session 2 process ownership")
        expect(mgr.hasOpenFifoDescriptor, "Stale session 1 continuation must not close session 2 FIFO descriptor")
        expect(mgr.hasPendingFifoCloseAfterAck, "Stale session 1 continuation must not clear session 2 pendingFifoCloseAfterAck")
        expect(!session2Stopped, "Stale session 1 continuation must not fire session 2 onStop")

        // Allow session 2 shell to open FIFO and write fifo_opened; deferred close must now complete cleanly
        FileManager.default.createFile(atPath: (runDir2 as NSString).appendingPathComponent("allow_ack"), contents: Data())
        expect(waitUntil(timeout: 2.0) { session2Stopped && mgr.currentState == .stopped }, "Session 2 must complete deferred close after ack")
        expect(!mgr.hasOpenFifoDescriptor, "Session 2 FIFO descriptor must be closed after ack")
        expect(!mgr.hasPendingFifoCloseAfterAck, "Session 2 pendingFifoCloseAfterAck must be cleared after ack")
        pid2 = 0
        print("PASS: test27_StaleStopContinuationDoesNotMutateNewerSession")
    }
}

private extension URL {
    func contentsOfDirectoryPathPrefix(_ prefix: String) -> URL? {
        let items = (try? FileManager.default.contentsOfDirectory(at: self, includingPropertiesForKeys: nil)) ?? []
        return items.first { $0.lastPathComponent.hasPrefix(prefix) }
    }
}
