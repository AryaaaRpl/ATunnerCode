import Foundation
import Darwin

@main
struct ShellRunnerTestRunner {
    static func expect(_ condition: Bool, _ msg: String) {
        if !condition {
            fputs("FAIL: \(msg)\n", stderr)
            exit(1)
        }
    }

    static func main() {
        test1_SmallStdoutCaptured()
        test2_SmallStderrCaptured()
        test3_LargeStdoutExceedingPipeBuffer()
        test4_LargeStderrExceedingPipeBuffer()
        test5_SimultaneousLargeStdoutAndStderrWithoutDeadlock()
        test6_NonZeroExitCodePreserved()
        test7_InvalidExecutablePathReturnsMinusOneAndError()
        test8_EmptyOutputHandledCorrectly()
        test9_ManagedNormalCompletion()
        test10_ManagedTimeout()
        test11_ManagedExplicitCancellation()
        test12_ManagedNonZeroExitAfterNormalCompletion()
        test13_ManagedLargeStdoutStderrDuringCancellation()
        test14_ManagedCleanupAfterLaunchFailure()
        test15_ManagedRepeatedCancellation()
        test16_ManagedSigtermIgnoredEscalatesToSigkill()
        test17_ManagedDescendantHeldPipeDoesNotBlockReaders()
        print("ALL 17 ShellRunnerTests PASSED")
    }

    static func test1_SmallStdoutCaptured() {
        let res = ShellRunner.run("/bin/echo", arguments: ["  hello world  "])
        expect(res.exitCode == 0, "Expected exit code 0")
        expect(res.stdout == "hello world", "Expected trimmed stdout 'hello world', got '\(res.stdout)'")
        expect(res.stderr.isEmpty, "Expected empty stderr")
        print("PASS: test1_SmallStdoutCaptured")
    }

    static func test2_SmallStderrCaptured() {
        let res = ShellRunner.run("/bin/sh", arguments: ["-c", "echo '  err msg  ' >&2"])
        expect(res.exitCode == 0, "Expected exit code 0")
        expect(res.stdout.isEmpty, "Expected empty stdout")
        expect(res.stderr == "err msg", "Expected trimmed stderr 'err msg', got '\(res.stderr)'")
        print("PASS: test2_SmallStderrCaptured")
    }

    static func test3_LargeStdoutExceedingPipeBuffer() {
        // 256 KB > 64 KB pipe buffer
        let targetBytes = 262_144
        let res = ShellRunner.run("/usr/bin/python3", arguments: ["-c", "import sys; sys.stdout.write('A' * \(targetBytes))"])
        expect(res.exitCode == 0, "Expected exit code 0, got \(res.exitCode)")
        expect(res.stdout.count == targetBytes, "Expected \(targetBytes) bytes on stdout, got \(res.stdout.count)")
        expect(res.stderr.isEmpty, "Expected empty stderr")
        print("PASS: test3_LargeStdoutExceedingPipeBuffer")
    }

    static func test4_LargeStderrExceedingPipeBuffer() {
        // 256 KB > 64 KB pipe buffer
        let targetBytes = 262_144
        let res = ShellRunner.run("/usr/bin/python3", arguments: ["-c", "import sys; sys.stderr.write('B' * \(targetBytes))"])
        expect(res.exitCode == 0, "Expected exit code 0, got \(res.exitCode)")
        expect(res.stdout.isEmpty, "Expected empty stdout")
        expect(res.stderr.count == targetBytes, "Expected \(targetBytes) bytes on stderr, got \(res.stderr.count)")
        print("PASS: test4_LargeStderrExceedingPipeBuffer")
    }

    static func test5_SimultaneousLargeStdoutAndStderrWithoutDeadlock() {
        // Interleaved 256 KB stdout + 256 KB stderr (would deadlock sequential or waitUntilExit-first readers)
        let chunkSize = 4096
        let iterations = 64
        let expectedBytes = chunkSize * iterations
        let pyScript = """
        import sys
        for _ in range(\(iterations)):
            sys.stdout.write('X' * \(chunkSize))
            sys.stdout.flush()
            sys.stderr.write('Y' * \(chunkSize))
            sys.stderr.flush()
        """
        let res = ShellRunner.run("/usr/bin/python3", arguments: ["-c", pyScript])
        expect(res.exitCode == 0, "Expected exit code 0, got \(res.exitCode)")
        expect(res.stdout.count == expectedBytes, "Expected \(expectedBytes) stdout bytes, got \(res.stdout.count)")
        expect(res.stderr.count == expectedBytes, "Expected \(expectedBytes) stderr bytes, got \(res.stderr.count)")
        print("PASS: test5_SimultaneousLargeStdoutAndStderrWithoutDeadlock")
    }

    static func test6_NonZeroExitCodePreserved() {
        let res = ShellRunner.run("/bin/sh", arguments: ["-c", "echo out; echo err >&2; exit 42"])
        expect(res.exitCode == 42, "Expected exit code 42, got \(res.exitCode)")
        expect(res.stdout == "out", "Expected stdout 'out'")
        expect(res.stderr == "err", "Expected stderr 'err'")
        print("PASS: test6_NonZeroExitCodePreserved")
    }

    static func test7_InvalidExecutablePathReturnsMinusOneAndError() {
        let res = ShellRunner.run("/nonexistent/path/to/binary_that_does_not_exist")
        expect(res.exitCode == -1, "Expected exit code -1, got \(res.exitCode)")
        expect(res.stdout.isEmpty, "Expected empty stdout")
        expect(!res.stderr.isEmpty, "Expected non-empty error description in stderr")
        print("PASS: test7_InvalidExecutablePathReturnsMinusOneAndError")
    }

    static func test8_EmptyOutputHandledCorrectly() {
        let res = ShellRunner.run("/usr/bin/true")
        expect(res.exitCode == 0, "Expected exit code 0")
        expect(res.stdout.isEmpty, "Expected empty stdout")
        expect(res.stderr.isEmpty, "Expected empty stderr")
        print("PASS: test8_EmptyOutputHandledCorrectly")
    }

    static func test9_ManagedNormalCompletion() {
        let handle = ManagedProcessHandle()
        let res = ShellRunner.runManaged("/bin/echo", arguments: ["managed ok"], timeout: 2.0, handle: handle)
        expect(res.succeeded, "Expected succeeded == true")
        expect(res.reason == .exited(0), "Expected .exited(0)")
        expect(res.exitCode == 0, "Expected exitCode 0")
        expect(res.stdout == "managed ok", "Expected 'managed ok', got '\(res.stdout)'")
        expect(!handle.isRunning, "Expected handle.isRunning == false after completion")
        print("PASS: test9_ManagedNormalCompletion")
    }

    static func test10_ManagedTimeout() {
        let handle = ManagedProcessHandle()
        let start = Date()
        let res = ShellRunner.runManaged("/bin/sleep", arguments: ["5"], timeout: 0.15, handle: handle)
        let elapsed = Date().timeIntervalSince(start)
        expect(res.timedOut, "Expected timedOut == true")
        expect(res.reason == .timedOut, "Expected .timedOut")
        expect(res.exitCode == -1, "Expected exitCode -1 on timeout")
        expect(elapsed < 1.5, "Expected bounded timeout return, took \(elapsed)s")
        expect(!handle.isRunning, "Expected handle.isRunning == false after timeout")
        print("PASS: test10_ManagedTimeout")
    }

    static func test11_ManagedExplicitCancellation() {
        let handle = ManagedProcessHandle()
        let done = DispatchSemaphore(value: 0)
        var result: ManagedProcessResult?

        let start = Date()
        DispatchQueue.global(qos: .userInitiated).async {
            result = ShellRunner.runManaged("/bin/sleep", arguments: ["5"], timeout: 5.0, handle: handle)
            done.signal()
        }

        let deadline = Date().addingTimeInterval(1.0)
        while !handle.isRunning && Date() < deadline {
            Thread.sleep(forTimeInterval: 0.01)
        }
        handle.cancel()

        let waited = done.wait(timeout: .now() + 2.0)
        let elapsed = Date().timeIntervalSince(start)
        expect(waited == .success, "Expected runManaged to return promptly after cancel()")
        expect(result?.cancelled == true, "Expected cancelled == true")
        expect(result?.reason == .cancelled, "Expected .cancelled")
        expect(result?.exitCode == -1, "Expected exitCode -1 on cancellation")
        expect(elapsed < 1.5, "Expected bounded cancellation return, took \(elapsed)s")
        expect(!handle.isRunning, "Expected handle.isRunning == false after cancellation")
        print("PASS: test11_ManagedExplicitCancellation")
    }

    static func test12_ManagedNonZeroExitAfterNormalCompletion() {
        let res = ShellRunner.runManaged("/bin/sh", arguments: ["-c", "echo out; echo err >&2; exit 42"], timeout: 2.0)
        expect(!res.succeeded, "Expected succeeded == false")
        expect(!res.timedOut, "Expected timedOut == false")
        expect(!res.cancelled, "Expected cancelled == false")
        expect(res.reason == .exited(42), "Expected .exited(42)")
        expect(res.exitCode == 42, "Expected exitCode 42")
        expect(res.stdout == "out", "Expected stdout 'out'")
        expect(res.stderr == "err", "Expected stderr 'err'")
        print("PASS: test12_ManagedNonZeroExitAfterNormalCompletion")
    }

    static func test13_ManagedLargeStdoutStderrDuringCancellation() {
        let handle = ManagedProcessHandle()
        let done = DispatchSemaphore(value: 0)
        var result: ManagedProcessResult?

        let pyScript = """
        import sys, time
        for _ in range(200):
            sys.stdout.write('X' * 4096)
            sys.stdout.flush()
            sys.stderr.write('Y' * 4096)
            sys.stderr.flush()
            time.sleep(0.02)
        """
        DispatchQueue.global(qos: .userInitiated).async {
            result = ShellRunner.runManaged("/usr/bin/python3", arguments: ["-c", pyScript], timeout: 5.0, handle: handle)
            done.signal()
        }

        let deadline = Date().addingTimeInterval(1.0)
        while !handle.isRunning && Date() < deadline {
            Thread.sleep(forTimeInterval: 0.01)
        }
        Thread.sleep(forTimeInterval: 0.05)
        handle.cancel()

        let waited = done.wait(timeout: .now() + 2.0)
        expect(waited == .success, "Expected runManaged with large output to return cleanly on cancel")
        expect(result?.reason == .cancelled, "Expected .cancelled")
        expect(!handle.isRunning, "Expected handle.isRunning == false")
        print("PASS: test13_ManagedLargeStdoutStderrDuringCancellation")
    }

    static func test14_ManagedCleanupAfterLaunchFailure() {
        let handle = ManagedProcessHandle()
        let res = ShellRunner.runManaged("/nonexistent/path/to/binary_that_does_not_exist", timeout: 2.0, handle: handle)
        expect(res.exitCode == -1, "Expected exitCode -1")
        if case .launchFailed(let msg) = res.reason {
            expect(!msg.isEmpty, "Expected non-empty launchFailed message")
        } else {
            expect(false, "Expected .launchFailed reason")
        }
        expect(!handle.isRunning, "Expected handle.isRunning == false after launch failure")
        print("PASS: test14_ManagedCleanupAfterLaunchFailure")
    }

    static func test15_ManagedRepeatedCancellation() {
        // Cancel before launch
        let preHandle = ManagedProcessHandle()
        preHandle.cancel()
        preHandle.cancel()
        let preRes = ShellRunner.runManaged("/bin/echo", arguments: ["should not run"], timeout: 2.0, handle: preHandle)
        expect(preRes.reason == .cancelled, "Expected pre-cancelled handle to return .cancelled")
        expect(preRes.stdout.isEmpty, "Expected pre-cancelled process not to run")

        // Repeated cancel after normal completion
        let postHandle = ManagedProcessHandle()
        let postRes = ShellRunner.runManaged("/usr/bin/true", timeout: 2.0, handle: postHandle)
        expect(postRes.succeeded, "Expected normal completion")
        postHandle.cancel()
        postHandle.cancel()
        expect(!postHandle.isRunning, "Expected handle.isRunning == false after repeated post-completion cancel")
        print("PASS: test15_ManagedRepeatedCancellation")
    }

    static func test16_ManagedSigtermIgnoredEscalatesToSigkill() {
        let tmpDir = FileManager.default.temporaryDirectory.appendingPathComponent("ShellRunnerSigkillTest_\(UUID().uuidString)")
        try? FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
        let readyFile = tmpDir.appendingPathComponent("ready.txt")
        var trackedChildPid: pid_t = 0
        defer {
            if trackedChildPid > 0 {
                _ = Darwin.kill(trackedChildPid, SIGKILL)
            }
            try? FileManager.default.removeItem(at: tmpDir)
        }

        let pyScript = """
        import os, signal, time
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        with open('\(readyFile.path)', 'w') as f:
            f.write(str(os.getpid()))
            f.flush()
        while True:
            time.sleep(0.05)
        """

        let handle = ManagedProcessHandle()
        let done = DispatchSemaphore(value: 0)
        var result: ManagedProcessResult?

        DispatchQueue.global(qos: .userInitiated).async {
            result = ShellRunner.runManaged("/usr/bin/python3", arguments: ["-c", pyScript], timeout: 10.0, handle: handle)
            done.signal()
        }

        let readyDeadline = Date().addingTimeInterval(2.0)
        while Date() < readyDeadline {
            if let text = try? String(contentsOf: readyFile, encoding: .utf8),
               let pid = Int32(text.trimmingCharacters(in: .whitespacesAndNewlines)),
               pid > 0 {
                trackedChildPid = pid
                break
            }
            Thread.sleep(forTimeInterval: 0.01)
        }
        expect(trackedChildPid > 0, "Expected controlled child to write readiness PID")

        let cancelStart = Date()
        handle.cancel()
        let waited = done.wait(timeout: .now() + 2.0)
        let cancelElapsed = Date().timeIntervalSince(cancelStart)

        expect(waited == .success, "Expected runManaged to return after SIGKILL escalation")
        expect(result?.reason == .cancelled, "Expected .cancelled reason")
        expect(cancelElapsed < 1.5, "Expected bounded SIGKILL escalation, took \(cancelElapsed)s")
        expect(!handle.isRunning, "Expected handle.isRunning == false")

        // Verify controlled child is actually dead
        let alive = (Darwin.kill(trackedChildPid, 0) == 0)
        expect(!alive && errno == ESRCH, "Expected controlled child PID \(trackedChildPid) to be terminated")
        trackedChildPid = 0
        print("PASS: test16_ManagedSigtermIgnoredEscalatesToSigkill")
    }

    static func test17_ManagedDescendantHeldPipeDoesNotBlockReaders() {
        let tmpDir = FileManager.default.temporaryDirectory.appendingPathComponent("ShellRunnerDescendantTest_\(UUID().uuidString)")
        try? FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
        let pidFile = tmpDir.appendingPathComponent("descendant.pid")
        var trackedDescendantPid: pid_t = 0
        defer {
            if trackedDescendantPid > 0 {
                _ = Darwin.kill(trackedDescendantPid, SIGKILL)
            }
            try? FileManager.default.removeItem(at: tmpDir)
        }

        let pyScript = """
        import subprocess, time
        p = subprocess.Popen(['/bin/sleep', '10'], start_new_session=True)
        with open('\(pidFile.path)', 'w') as f:
            f.write(str(p.pid))
            f.flush()
        print('PARENT_STARTED', flush=True)
        while True:
            time.sleep(0.05)
        """

        let handle = ManagedProcessHandle()
        let done = DispatchSemaphore(value: 0)
        var result: ManagedProcessResult?

        DispatchQueue.global(qos: .userInitiated).async {
            result = ShellRunner.runManaged("/usr/bin/python3", arguments: ["-c", pyScript], timeout: 10.0, handle: handle)
            done.signal()
        }

        let readyDeadline = Date().addingTimeInterval(2.0)
        while Date() < readyDeadline {
            if let text = try? String(contentsOf: pidFile, encoding: .utf8),
               let pid = Int32(text.trimmingCharacters(in: .whitespacesAndNewlines)),
               pid > 0 {
                trackedDescendantPid = pid
                break
            }
            Thread.sleep(forTimeInterval: 0.01)
        }
        expect(trackedDescendantPid > 0, "Expected descendant PID to be recorded")

        let cancelStart = Date()
        handle.cancel()
        let waited = done.wait(timeout: .now() + 2.0)
        let cancelElapsed = Date().timeIntervalSince(cancelStart)

        expect(waited == .success, "Expected runManaged to return despite descendant holding pipe open")
        expect(result?.reason == .cancelled, "Expected .cancelled reason")
        expect(cancelElapsed < 1.5, "Expected bounded return despite descendant-held pipe, took \(cancelElapsed)s")
        expect(!handle.isRunning, "Expected handle.isRunning == false")
        print("PASS: test17_ManagedDescendantHeldPipeDoesNotBlockReaders")
    }
}
