import Foundation
import Darwin

enum ProcessTerminationReason: Equatable {
    case exited(Int32)
    case timedOut
    case cancelled
    case launchFailed(String)
}

struct ManagedProcessResult {
    let exitCode: Int32
    let stdout: String
    let stderr: String
    let reason: ProcessTerminationReason

    var succeeded: Bool {
        if case .exited(0) = reason { return true }
        return false
    }

    var timedOut: Bool {
        reason == .timedOut
    }

    var cancelled: Bool {
        reason == .cancelled
    }
}

final class ManagedProcessHandle: @unchecked Sendable {
    private let lock = NSLock()
    private var process: Process?
    private var isCancelledFlag = false
    private var isFinishedFlag = false
    private var cancelSignal: (() -> Void)?

    var isCancelled: Bool {
        lock.lock()
        defer { lock.unlock() }
        return isCancelledFlag
    }

    var isRunning: Bool {
        lock.lock()
        defer { lock.unlock() }
        return !isFinishedFlag && (process?.isRunning == true)
    }

    fileprivate func attach(process: Process, cancelSignal: @escaping () -> Void) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        if isCancelledFlag {
            return false
        }
        self.process = process
        self.cancelSignal = cancelSignal
        return true
    }

    fileprivate func markFinished() {
        lock.lock()
        isFinishedFlag = true
        process = nil
        cancelSignal = nil
        lock.unlock()
    }

    func cancel() {
        lock.lock()
        if isCancelledFlag {
            lock.unlock()
            return
        }
        isCancelledFlag = true
        let finished = isFinishedFlag
        let proc = process
        let signal = cancelSignal
        lock.unlock()

        guard !finished else { return }
        if let proc = proc, proc.isRunning {
            proc.terminate()
        }
        signal?()
    }
}

enum ShellRunner {
    @discardableResult
    static func run(_ executable: String, arguments: [String] = []) -> (exitCode: Int32, stdout: String, stderr: String) {
        runUnbounded(executable, arguments: arguments)
    }

    @discardableResult
    static func runManaged(
        _ executable: String,
        arguments: [String] = [],
        timeout: TimeInterval,
        handle: ManagedProcessHandle? = nil
    ) -> ManagedProcessResult {
        if handle?.isCancelled == true {
            return ManagedProcessResult(exitCode: -1, stdout: "", stderr: "Cancelled before launch", reason: .cancelled)
        }

        let process = Process()
        process.executableURL = URL(fileURLWithPath: executable)
        process.arguments = arguments

        let outPipe = Pipe()
        let errPipe = Pipe()
        process.standardOutput = outPipe
        process.standardError = errPipe

        let exitSemaphore = DispatchSemaphore(value: 0)
        let wakeSemaphore = DispatchSemaphore(value: 0)
        let stateLock = NSLock()
        var processExited = false

        process.terminationHandler = { _ in
            stateLock.lock()
            processExited = true
            stateLock.unlock()
            exitSemaphore.signal()
            wakeSemaphore.signal()
        }

        do {
            try process.run()
        } catch {
            try? outPipe.fileHandleForReading.close()
            try? errPipe.fileHandleForReading.close()
            try? outPipe.fileHandleForWriting.close()
            try? errPipe.fileHandleForWriting.close()
            handle?.markFinished()
            return ManagedProcessResult(exitCode: -1, stdout: "", stderr: error.localizedDescription, reason: .launchFailed(error.localizedDescription))
        }

        try? outPipe.fileHandleForWriting.close()
        try? errPipe.fileHandleForWriting.close()

        let dataLock = NSLock()
        var outData = Data()
        var errData = Data()
        let ioGroup = DispatchGroup()
        let outQueue = DispatchQueue(label: "com.aryaaarpl.atunnercode.shellrunner.managed.stdout")
        let errQueue = DispatchQueue(label: "com.aryaaarpl.atunnercode.shellrunner.managed.stderr")

        let outSource = makePipeReadSource(
            fileHandle: outPipe.fileHandleForReading,
            queue: outQueue,
            group: ioGroup,
            onData: { chunk in
                dataLock.lock()
                outData.append(chunk)
                dataLock.unlock()
            }
        )
        let errSource = makePipeReadSource(
            fileHandle: errPipe.fileHandleForReading,
            queue: errQueue,
            group: ioGroup,
            onData: { chunk in
                dataLock.lock()
                errData.append(chunk)
                dataLock.unlock()
            }
        )

        if let handle = handle {
            let attached = handle.attach(process: process) {
                wakeSemaphore.signal()
            }
            if !attached {
                if process.isRunning {
                    process.terminate()
                }
                wakeSemaphore.signal()
            }
        }

        let effectiveTimeout = max(0.01, timeout)
        let waitResult = wakeSemaphore.wait(timeout: .now() + effectiveTimeout)

        stateLock.lock()
        let exitedNormally = processExited
        stateLock.unlock()
        let cancelled = handle?.isCancelled == true

        let reason: ProcessTerminationReason
        if cancelled {
            reason = .cancelled
            terminateWithGrace(process: process, exitSemaphore: exitSemaphore)
            if ioGroup.wait(timeout: .now() + 0.25) == .timedOut {
                outSource.cancel()
                errSource.cancel()
                _ = ioGroup.wait(timeout: .now() + 0.5)
            }
        } else if waitResult == .timedOut && !exitedNormally {
            reason = .timedOut
            terminateWithGrace(process: process, exitSemaphore: exitSemaphore)
            if ioGroup.wait(timeout: .now() + 0.25) == .timedOut {
                outSource.cancel()
                errSource.cancel()
                _ = ioGroup.wait(timeout: .now() + 0.5)
            }
        } else {
            _ = exitSemaphore.wait(timeout: .now() + 0.5)
            if ioGroup.wait(timeout: .now() + 2.0) == .timedOut {
                outSource.cancel()
                errSource.cancel()
                _ = ioGroup.wait(timeout: .now() + 0.5)
            }
            reason = .exited(process.terminationStatus)
        }

        handle?.markFinished()

        dataLock.lock()
        let finalOut = outData
        let finalErr = errData
        dataLock.unlock()

        let stdout = (String(data: finalOut, encoding: .utf8) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        let stderr = (String(data: finalErr, encoding: .utf8) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        let exitCode: Int32 = {
            if case .exited(let code) = reason { return code }
            return -1
        }()

        return ManagedProcessResult(exitCode: exitCode, stdout: stdout, stderr: stderr, reason: reason)
    }

    private static func terminateWithGrace(process: Process, exitSemaphore: DispatchSemaphore) {
        if process.isRunning {
            process.terminate()
            if exitSemaphore.wait(timeout: .now() + 0.25) == .timedOut, process.isRunning {
                let pid = process.processIdentifier
                if pid > 0 {
                    _ = Darwin.kill(pid, SIGKILL)
                }
                _ = exitSemaphore.wait(timeout: .now() + 0.25)
            }
        }
    }

    private static func makePipeReadSource(
        fileHandle: FileHandle,
        queue: DispatchQueue,
        group: DispatchGroup,
        onData: @escaping (Data) -> Void
    ) -> DispatchSourceRead {
        let fd = fileHandle.fileDescriptor
        let currentFlags = Darwin.fcntl(fd, F_GETFL)
        if currentFlags >= 0 {
            _ = Darwin.fcntl(fd, F_SETFL, currentFlags | O_NONBLOCK)
        }

        group.enter()
        let source = DispatchSource.makeReadSource(fileDescriptor: fd, queue: queue)
        source.setEventHandler {
            var buffer = [UInt8](repeating: 0, count: 16384)
            while true {
                let bytesRead = Darwin.read(fd, &buffer, buffer.count)
                if bytesRead > 0 {
                    onData(Data(bytes: buffer, count: bytesRead))
                } else if bytesRead == 0 {
                    source.cancel()
                    break
                } else {
                    if errno == EAGAIN || errno == EWOULDBLOCK {
                        break
                    }
                    source.cancel()
                    break
                }
            }
        }
        source.setCancelHandler {
            try? fileHandle.close()
            group.leave()
        }
        source.resume()
        return source
    }

    private static func runUnbounded(_ executable: String, arguments: [String] = []) -> (exitCode: Int32, stdout: String, stderr: String) {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: executable)
        process.arguments = arguments

        let outPipe = Pipe()
        let errPipe = Pipe()
        process.standardOutput = outPipe
        process.standardError = errPipe

        let group = DispatchGroup()
        let outQueue = DispatchQueue(label: "com.aryaaarpl.atunnercode.shellrunner.stdout")
        let errQueue = DispatchQueue(label: "com.aryaaarpl.atunnercode.shellrunner.stderr")
        var outData = Data()
        var errData = Data()

        do {
            try process.run()
            try? outPipe.fileHandleForWriting.close()
            try? errPipe.fileHandleForWriting.close()

            group.enter()
            outQueue.async {
                outData = outPipe.fileHandleForReading.readDataToEndOfFile()
                try? outPipe.fileHandleForReading.close()
                group.leave()
            }

            group.enter()
            errQueue.async {
                errData = errPipe.fileHandleForReading.readDataToEndOfFile()
                try? errPipe.fileHandleForReading.close()
                group.leave()
            }

            group.wait()
            process.waitUntilExit()

            let stdout = String(data: outData, encoding: .utf8) ?? ""
            let stderr = String(data: errData, encoding: .utf8) ?? ""
            return (
                process.terminationStatus,
                stdout.trimmingCharacters(in: .whitespacesAndNewlines),
                stderr.trimmingCharacters(in: .whitespacesAndNewlines)
            )
        } catch {
            try? outPipe.fileHandleForReading.close()
            try? errPipe.fileHandleForReading.close()
            try? outPipe.fileHandleForWriting.close()
            try? errPipe.fileHandleForWriting.close()
            return (-1, "", error.localizedDescription)
        }
    }

    static func runAdminShell(_ shellCommand: String) -> (success: Bool, output: String) {
        let escaped = shellCommand
            .replacingOccurrences(of: "\\", with: "\\\\")
            .replacingOccurrences(of: "\"", with: "\\\"")
        let script = "do shell script \"\(escaped)\" with administrator privileges"
        let res = runUnbounded("/usr/bin/osascript", arguments: ["-e", script])
        return (res.exitCode == 0, res.exitCode == 0 ? res.stdout : res.stderr)
    }

    static func sysctlString(_ name: String) -> String? {
        var size: Int = 0
        guard sysctlbyname(name, nil, &size, nil, 0) == 0, size > 0 else { return nil }
        var buffer = [CChar](repeating: 0, count: size)
        guard sysctlbyname(name, &buffer, &size, nil, 0) == 0 else { return nil }
        return String(cString: buffer)
    }

    static func sysctlInt64(_ name: String) -> Int64? {
        var value: Int64 = 0
        var size = MemoryLayout<Int64>.size
        guard sysctlbyname(name, &value, &size, nil, 0) == 0 else { return nil }
        return value
    }

    static func sysctlInt32(_ name: String) -> Int32? {
        var value: Int32 = 0
        var size = MemoryLayout<Int32>.size
        guard sysctlbyname(name, &value, &size, nil, 0) == 0 else { return nil }
        return value
    }
}
