import Foundation
import Darwin
import IOKit

struct PowerWattSample: Equatable {
    let systemWatts: Double
    let batteryWatts: Double
    let adapterInputWatts: Double
    let adapterRatedWatts: Int
    let voltageVolts: Double
    let amperageAmps: Double
    let sourceLabel: String
    let isHardwareSensor: Bool
}

enum LivePkgStreamState: Equatable {
    case stopped
    case authorizing
    case launchingPowermetrics
    case running
    case stopping
    case failed(String)

    var isBusy: Bool {
        switch self {
        case .authorizing, .launchingPowermetrics, .running, .stopping:
            return true
        case .stopped, .failed:
            return false
        }
    }
}

final class LivePkgStreamManager {
    static let shared = LivePkgStreamManager()

    // Soft operational bound (~512 KB + up to 1 sample interval) via O_APPEND + periodic truncation.
    static let softLogLimitBytes: Int = 524_288
    static let tailReadWindowBytes: UInt64 = 16_384

    private let stateLock = NSLock()
    private let handshakeQueue = DispatchQueue(label: "com.atunnercode.livepkg.handshake", qos: .utility)
    private let stopQueue = DispatchQueue(label: "com.atunnercode.livepkg.stop", qos: .utility)
    private let liveLogQueue = DispatchQueue(label: "com.atunnercode.livepkg.log", qos: .utility)

    private var state: LivePkgStreamState = .stopped
    private var pendingFailureReason: String?
    private var token: UInt64 = 0
    private var liveProcess: Process?
    private var exitSemaphore: DispatchSemaphore?
    private var fifoAckSemaphore: DispatchSemaphore?
    private var fifoFd: Int32 = -1
    private var fifoOpenedAcked: Bool = false
    private var pendingFifoCloseAfterAck: Bool = false
    private var currentRunDir: String?
    private var stopWaiters: [() -> Void] = []
    private var onStopCallback: (() -> Void)?
    private var onStateChangeCallback: ((LivePkgStreamState) -> Void)?
    private var logTimer: DispatchSourceTimer?
    private var cachedSample: (watts: Double, rawLine: String)?

    private let runBaseDir: String
    private let startupTimeout: TimeInterval
    private let stopGraceTimeout: TimeInterval
    private let logPollInterval: TimeInterval
    private let processFactory: ((_ script: String, _ runDir: String) -> Process)?
    private let lstartProvider: (pid_t) -> String?

    init(
        runBaseDir: String = "/var/run",
        startupTimeout: TimeInterval = 5.0,
        stopGraceTimeout: TimeInterval = 1.5,
        logPollInterval: TimeInterval = 1.0,
        processFactory: ((_ script: String, _ runDir: String) -> Process)? = nil,
        lstartProvider: ((pid_t) -> String?)? = nil
    ) {
        self.runBaseDir = runBaseDir
        self.startupTimeout = max(0.05, startupTimeout)
        self.stopGraceTimeout = max(0.05, stopGraceTimeout)
        self.logPollInterval = max(0.05, logPollInterval)
        self.processFactory = processFactory
        self.lstartProvider = lstartProvider ?? Self.queryProcessLstart
    }

    var currentState: LivePkgStreamState {
        stateLock.lock()
        defer { stateLock.unlock() }
        return state
    }

    var isRunning: Bool {
        stateLock.lock()
        defer { stateLock.unlock() }
        return state == .running
    }

    var isBusy: Bool {
        stateLock.lock()
        defer { stateLock.unlock() }
        return state.isBusy
    }

    var currentPid: pid_t? {
        stateLock.lock()
        defer { stateLock.unlock() }
        guard let proc = liveProcess, proc.isRunning else { return nil }
        return proc.processIdentifier
    }

    var hasOpenFifoDescriptor: Bool {
        stateLock.lock()
        defer { stateLock.unlock() }
        return fifoFd >= 0
    }

    var hasPendingFifoCloseAfterAck: Bool {
        stateLock.lock()
        defer { stateLock.unlock() }
        return pendingFifoCloseAfterAck
    }

    // MainActor-safe: reads only cached in-memory telemetry (zero file I/O).
    var cachedLivePkgWatts: (watts: Double, rawLine: String)? {
        stateLock.lock()
        defer { stateLock.unlock() }
        guard state == .running else { return nil }
        return cachedSample
    }

    // Exposed for controlled testing of FIFO crash simulation (closing app descriptor).
    func closeFifoDescriptorForTesting() {
        stateLock.lock()
        let fd = fifoFd
        fifoFd = -1
        stateLock.unlock()
        if fd >= 0 {
            _ = Darwin.close(fd)
        }
    }

    @discardableResult
    func start(
        onStateChange: ((LivePkgStreamState) -> Void)? = nil,
        onStop: @escaping () -> Void
    ) -> Bool {
        stateLock.lock()
        if state.isBusy {
            stateLock.unlock()
            return false
        }

        let appPid = ProcessInfo.processInfo.processIdentifier
        let appUid = Darwin.getuid()
        guard let appLstart = lstartProvider(appPid), !appLstart.isEmpty else {
            state = .failed("Gagal membaca lstart proses aplikasi.")
            let failedState = state
            stateLock.unlock()
            DispatchQueue.main.async {
                onStateChange?(failedState)
                onStop()
            }
            return false
        }

        token &+= 1
        let activeToken = token
        let sessionId = UUID().uuidString
        let runDir = (runBaseDir as NSString).appendingPathComponent("atunnercode_\(sessionId)")
        let shellScript = Self.buildElevatedShellScript(
            runDir: runDir,
            appPid: appPid,
            appUid: appUid,
            appLstart: appLstart,
            softLogLimitBytes: Self.softLogLimitBytes
        )
        let appleScript = Self.wrapAppleScript(shellScript)

        let proc: Process
        if let factory = processFactory {
            proc = factory(shellScript, runDir)
        } else {
            proc = Process()
            proc.executableURL = URL(fileURLWithPath: "/usr/bin/osascript")
            proc.arguments = ["-e", appleScript]
        }

        let exitSem = DispatchSemaphore(value: 0)
        let ackSem = DispatchSemaphore(value: 0)
        proc.terminationHandler = { [weak self] terminated in
            exitSem.signal()
            ackSem.signal()
            self?.handleProcessTerminated(token: activeToken, status: terminated.terminationStatus)
        }

        state = .authorizing
        pendingFailureReason = nil
        liveProcess = proc
        exitSemaphore = exitSem
        fifoAckSemaphore = ackSem
        fifoFd = -1
        fifoOpenedAcked = false
        pendingFifoCloseAfterAck = false
        currentRunDir = runDir
        cachedSample = nil
        onStopCallback = onStop
        onStateChangeCallback = onStateChange

        do {
            try proc.run()
        } catch {
            state = .failed(error.localizedDescription)
            liveProcess = nil
            exitSemaphore = nil
            fifoAckSemaphore = nil
            fifoOpenedAcked = false
            pendingFifoCloseAfterAck = false
            currentRunDir = nil
            onStopCallback = nil
            onStateChangeCallback = nil
            let failedState = state
            stateLock.unlock()
            DispatchQueue.main.async {
                onStateChange?(failedState)
                onStop()
            }
            return false
        }

        stateLock.unlock()
        DispatchQueue.main.async {
            onStateChange?(.authorizing)
        }

        beginStartupHandshake(token: activeToken, sessionId: sessionId, runDir: runDir)
        return true
    }

    func stop(completion: (() -> Void)? = nil) {
        stateLock.lock()
        switch state {
        case .stopped, .failed:
            stateLock.unlock()
            completion?()
            return
        case .stopping:
            if let completion = completion {
                stopWaiters.append(completion)
            }
            stateLock.unlock()
            return
        case .authorizing, .launchingPowermetrics, .running:
            break
        }

        let prevState = state
        state = .stopping
        let proc = liveProcess
        let exitSem = exitSemaphore
        let ackSem = fifoAckSemaphore
        let activeToken = token
        let grace = stopGraceTimeout
        let ackTimeout = startupTimeout
        let timerToCancel = logTimer
        logTimer = nil
        var fdToClose: Int32 = -1
        var waitForFifoAck = false
        if fifoFd >= 0 {
            if fifoOpenedAcked {
                fdToClose = fifoFd
                fifoFd = -1
            } else {
                // Defer closing O_RDWR FIFO until shell acknowledges exec 3< "$FIFO_PATH" (or exits/times out).
                pendingFifoCloseAfterAck = true
                waitForFifoAck = true
            }
        }
        if let completion = completion {
            stopWaiters.append(completion)
        }
        let stateCb = onStateChangeCallback
        stateLock.unlock()

        timerToCancel?.cancel()

        DispatchQueue.main.async {
            stateCb?(.stopping)
        }

        if fdToClose >= 0 {
            _ = Darwin.close(fdToClose)
        }

        // If still awaiting authorization, terminate osascript immediately to dismiss prompt.
        if prevState == .authorizing, let proc = proc, proc.isRunning {
            proc.terminate()
        }

        stopQueue.async { [weak self] in
            guard let self = self else { return }
            self.stateLock.lock()
            guard self.token == activeToken else {
                self.stateLock.unlock()
                return
            }
            self.stateLock.unlock()

            if waitForFifoAck, let ackSem = ackSem {
                _ = ackSem.wait(timeout: .now() + ackTimeout)
                self.stateLock.lock()
                guard self.token == activeToken else {
                    self.stateLock.unlock()
                    return
                }
                let ackConfirmed = self.fifoOpenedAcked
                let procRunning = (proc?.isRunning ?? false)
                if !ackConfirmed && procRunning {
                    // Timeout waiting for fifo_opened does NOT prove the shell opened or exited:
                    // keep fifoFd open, preserve .stopping + ownership, and do not report stopped.
                    self.stateLock.unlock()
                    return
                }
                self.pendingFifoCloseAfterAck = false
                self.stateLock.unlock()
            }

            var exitConfirmed = false
            if let proc = proc, let exitSem = exitSem {
                if !proc.isRunning {
                    exitConfirmed = true
                } else if exitSem.wait(timeout: .now() + grace) == .success {
                    exitConfirmed = true
                } else if !proc.isRunning {
                    exitConfirmed = true
                } else {
                    // Fallback: terminate osascript if watchdog did not exit within grace.
                    proc.terminate()
                    if exitSem.wait(timeout: .now() + grace) == .success || !proc.isRunning {
                        exitConfirmed = true
                    }
                }
            } else {
                exitConfirmed = true
            }

            guard exitConfirmed else { return }
            let finalTarget: LivePkgStreamState? = {
                self.stateLock.lock()
                defer { self.stateLock.unlock() }
                guard self.token == activeToken else { return nil }
                return self.pendingFailureReason.map { .failed($0) } ?? .stopped
            }()
            guard let finalTarget = finalTarget else { return }
            self.finalizeLifecycle(token: activeToken, targetState: finalTarget)
        }
    }

    @discardableResult
    func stopAndWait(timeout: TimeInterval = 2.0) -> Bool {
        if Thread.isMainThread {
            stop()
            return false
        }
        let done = DispatchSemaphore(value: 0)
        stop {
            done.signal()
        }
        return done.wait(timeout: .now() + max(0.05, timeout)) == .success
    }

    private func beginStartupHandshake(token activeToken: UInt64, sessionId: String, runDir: String) {
        handshakeQueue.async { [weak self] in
            guard let self = self else { return }
            let shellStartedPath = (runDir as NSString).appendingPathComponent("shell_started")
            let fifoPath = (runDir as NSString).appendingPathComponent("control.fifo")
            let fifoOpenedPath = (runDir as NSString).appendingPathComponent("fifo_opened")
            let readyPath = (runDir as NSString).appendingPathComponent("ready")
            let logPath = (runDir as NSString).appendingPathComponent("power.log")

            var sawShellStarted = false
            var sawFifoOpened = false
            var launchDeadline: Date?

            while true {
                self.stateLock.lock()
                let currentToken = self.token
                let currentState = self.state
                let waitingAckForStop = self.pendingFifoCloseAfterAck
                let stateCb = self.onStateChangeCallback
                let ackSem = self.fifoAckSemaphore
                self.stateLock.unlock()

                guard currentToken == activeToken else { return }
                switch currentState {
                case .authorizing, .launchingPowermetrics:
                    break
                case .stopping:
                    guard waitingAckForStop else { return }
                default:
                    return
                }

                if !sawShellStarted && FileManager.default.fileExists(atPath: shellStartedPath) {
                    guard Self.isRegularFifoWithoutSymlink(atPath: fifoPath) else {
                        self.failStartup(token: activeToken, reason: "FIFO sesi tidak valid atau berupa symlink.")
                        return
                    }

                    let openedFd = Darwin.open(fifoPath, O_RDWR | O_CLOEXEC)
                    guard openedFd >= 0 else {
                        self.failStartup(token: activeToken, reason: "Gagal membuka FIFO kontrol sesi.")
                        return
                    }

                    self.stateLock.lock()
                    if self.token != activeToken || self.state != .authorizing {
                        self.stateLock.unlock()
                        _ = Darwin.close(openedFd)
                        return
                    }
                    self.fifoFd = openedFd
                    self.fifoOpenedAcked = false
                    self.state = .launchingPowermetrics
                    self.stateLock.unlock()

                    sawShellStarted = true
                    launchDeadline = Date().addingTimeInterval(self.startupTimeout)
                    DispatchQueue.main.async {
                        stateCb?(.launchingPowermetrics)
                    }
                }

                if sawShellStarted && !sawFifoOpened {
                    if let ackData = try? String(contentsOfFile: fifoOpenedPath, encoding: .utf8),
                       ackData.trimmingCharacters(in: .whitespacesAndNewlines) == sessionId {
                        sawFifoOpened = true
                        self.stateLock.lock()
                        var deferredFd: Int32 = -1
                        var shouldReturnForStop = false
                        if self.token == activeToken {
                            self.fifoOpenedAcked = true
                            if self.pendingFifoCloseAfterAck || self.state == .stopping {
                                self.pendingFifoCloseAfterAck = false
                                deferredFd = self.fifoFd
                                self.fifoFd = -1
                                shouldReturnForStop = true
                            }
                        } else {
                            shouldReturnForStop = true
                        }
                        self.stateLock.unlock()

                        if deferredFd >= 0 {
                            _ = Darwin.close(deferredFd)
                        }
                        if shouldReturnForStop {
                            ackSem?.signal()
                            return
                        }
                    } else if let deadline = launchDeadline, Date() >= deadline {
                        if currentState == .stopping {
                            ackSem?.signal()
                            return
                        }
                        self.failStartup(token: activeToken, reason: "Timeout menunggu konfirmasi FIFO shell.")
                        return
                    }
                }

                if sawFifoOpened {
                    if FileManager.default.fileExists(atPath: readyPath) {
                        self.stateLock.lock()
                        guard self.token == activeToken, self.state == .launchingPowermetrics else {
                            self.stateLock.unlock()
                            return
                        }
                        self.state = .running
                        self.startLogReaderLocked(token: activeToken, logPath: logPath)
                        self.stateLock.unlock()

                        DispatchQueue.main.async {
                            stateCb?(.running)
                        }
                        return
                    }

                    if let deadline = launchDeadline, Date() >= deadline {
                        self.failStartup(token: activeToken, reason: "Timeout menunggu powermetrics siap.")
                        return
                    }
                }

                Thread.sleep(forTimeInterval: 0.02)
            }
        }
    }

    private func failStartup(token activeToken: UInt64, reason: String) {
        stateLock.lock()
        guard token == activeToken else {
            stateLock.unlock()
            return
        }
        guard state == .authorizing || state == .launchingPowermetrics else {
            stateLock.unlock()
            return
        }
        let fd = fifoFd
        fifoFd = -1
        let proc = liveProcess
        let exitSem = exitSemaphore
        let stateCb = onStateChangeCallback
        pendingFailureReason = reason
        state = .stopping
        stateLock.unlock()

        if fd >= 0 {
            _ = Darwin.close(fd)
        }
        if let proc = proc, proc.isRunning {
            proc.terminate()
        }

        let targetState = LivePkgStreamState.failed(reason)
        DispatchQueue.main.async {
            stateCb?(targetState)
        }

        stopQueue.async { [weak self] in
            guard let self = self else { return }
            self.stateLock.lock()
            guard self.token == activeToken else {
                self.stateLock.unlock()
                return
            }
            self.stateLock.unlock()

            if let proc = proc, let exitSem = exitSem {
                if proc.isRunning {
                    _ = exitSem.wait(timeout: .now() + self.stopGraceTimeout)
                }
                if proc.isRunning {
                    return
                }
            }
            self.finalizeLifecycle(token: activeToken, targetState: targetState)
        }
    }

    private func startLogReaderLocked(token activeToken: UInt64, logPath: String) {
        logTimer?.cancel()
        let timer = DispatchSource.makeTimerSource(queue: liveLogQueue)
        timer.schedule(deadline: .now(), repeating: logPollInterval)
        timer.setEventHandler { [weak self] in
            guard let self = self else { return }
            guard let parsed = Self.readTailSample(from: logPath, maxTailBytes: Self.tailReadWindowBytes) else {
                return
            }
            self.stateLock.lock()
            if self.token == activeToken && self.state == .running {
                self.cachedSample = parsed
            }
            self.stateLock.unlock()
        }
        logTimer = timer
        timer.resume()
    }

    private func handleProcessTerminated(token activeToken: UInt64, status: Int32) {
        stateLock.lock()
        guard self.token == activeToken else {
            stateLock.unlock()
            return
        }
        let target: LivePkgStreamState
        switch state {
        case .authorizing, .launchingPowermetrics:
            target = status == 0 ? .stopped : .failed("Proses powermetrics berhenti sebelum siap (status \(status)).")
        case .running, .stopping:
            target = pendingFailureReason.map { .failed($0) } ?? .stopped
        case .stopped, .failed:
            stateLock.unlock()
            return
        }
        stateLock.unlock()
        finalizeLifecycle(token: activeToken, targetState: target)
    }

    private func finalizeLifecycle(token activeToken: UInt64, targetState: LivePkgStreamState) {
        stateLock.lock()
        guard self.token == activeToken else {
            stateLock.unlock()
            return
        }
        switch state {
        case .stopped, .failed:
            stateLock.unlock()
            return
        case .authorizing, .launchingPowermetrics, .running, .stopping:
            break
        }

        let fd = fifoFd
        fifoFd = -1
        let waiters = stopWaiters
        stopWaiters.removeAll()
        let stopCb = onStopCallback
        let stateCb = onStateChangeCallback
        onStopCallback = nil
        onStateChangeCallback = nil
        let timerToCancel = logTimer
        logTimer = nil
        liveProcess = nil
        exitSemaphore = nil
        fifoAckSemaphore = nil
        fifoOpenedAcked = false
        pendingFifoCloseAfterAck = false
        currentRunDir = nil
        cachedSample = nil
        pendingFailureReason = nil
        state = targetState
        stateLock.unlock()

        timerToCancel?.cancel()
        if fd >= 0 {
            _ = Darwin.close(fd)
        }

        for waiter in waiters {
            waiter()
        }

        DispatchQueue.main.async {
            stateCb?(targetState)
            stopCb?()
        }
    }

    static func queryProcessLstart(pid: pid_t) -> String? {
        let proc = Process()
        proc.executableURL = URL(fileURLWithPath: "/bin/ps")
        proc.arguments = ["-p", "\(pid)", "-o", "lstart="]
        let pipe = Pipe()
        proc.standardOutput = pipe
        proc.standardError = FileHandle.nullDevice
        do {
            try proc.run()
            let data = pipe.fileHandleForReading.readDataToEndOfFile()
            proc.waitUntilExit()
            guard proc.terminationStatus == 0 else { return nil }
            let raw = String(data: data, encoding: .utf8) ?? ""
            let normalized = raw
                .split(whereSeparator: { $0.isWhitespace })
                .joined(separator: " ")
            return normalized.isEmpty ? nil : normalized
        } catch {
            return nil
        }
    }

    static func isRegularFifoWithoutSymlink(atPath path: String) -> Bool {
        var st = stat()
        guard Darwin.lstat(path, &st) == 0 else { return false }
        let fileType = st.st_mode & S_IFMT
        return fileType == S_IFIFO
    }

    static func readTailSample(from path: String, maxTailBytes: UInt64 = tailReadWindowBytes) -> (watts: Double, rawLine: String)? {
        guard let handle = FileHandle(forReadingAtPath: path) else { return nil }
        defer { try? handle.close() }

        let fileSize = handle.seekToEndOfFile()
        guard fileSize > 0 else { return nil }

        let offset = fileSize > maxTailBytes ? fileSize - maxTailBytes : 0
        handle.seek(toFileOffset: offset)
        let data = handle.readDataToEndOfFile()
        guard !data.isEmpty, let content = String(data: data, encoding: .utf8) else { return nil }

        var lines = content.components(separatedBy: .newlines)
        if offset > 0 && !lines.isEmpty {
            // Drop potentially partial first line when seeking mid-file.
            lines.removeFirst()
        }

        for raw in lines.reversed() {
            let trimmed = raw.trimmingCharacters(in: .whitespaces)
            guard !trimmed.isEmpty else { continue }
            if let parsed = parsePowermetricsLine(trimmed) {
                return parsed
            }
        }
        return nil
    }

    static func parsePowermetricsLine(_ line: String) -> (watts: Double, rawLine: String)? {
        let lower = line.lowercased()
        guard lower.contains("package power")
                || lower.contains("cpu power")
                || lower.contains("gpu power")
                || lower.contains("combined power") else {
            return nil
        }

        if let mwRange = line.range(of: #"(\d+(?:\.\d+)?)\s*mW"#, options: [.regularExpression, .caseInsensitive]) {
            let numStr = line[mwRange]
                .replacingOccurrences(of: "mW", with: "", options: .caseInsensitive)
                .trimmingCharacters(in: .whitespaces)
            if let mw = Double(numStr) {
                return (mw / 1000.0, line)
            }
        }
        if let wRange = line.range(of: #"(\d+(?:\.\d+)?)\s*W"#, options: [.regularExpression, .caseInsensitive]) {
            let numStr = line[wRange]
                .replacingOccurrences(of: "W", with: "", options: .caseInsensitive)
                .trimmingCharacters(in: .whitespaces)
            if let w = Double(numStr) {
                return (w, line)
            }
        }
        return nil
    }

    static func buildElevatedShellScript(
        runDir: String,
        appPid: pid_t,
        appUid: uid_t,
        appLstart: String,
        softLogLimitBytes: Int
    ) -> String {
        let sessionId = (runDir as NSString).lastPathComponent.replacingOccurrences(of: "atunnercode_", with: "")
        return """
        umask 022
        RUN_DIR='\(runDir)'
        SESSION_ID='\(sessionId)'
        FIFO_PATH="$RUN_DIR/control.fifo"
        LOG_PATH="$RUN_DIR/power.log"
        APP_PID='\(appPid)'
        APP_UID='\(appUid)'
        APP_LSTART='\(appLstart)'
        PM_PID=""
        GUARD_PID=""
        EOF_PID=""
        cleanup() {
          if [ -n "$GUARD_PID" ]; then
            /bin/kill -TERM "$GUARD_PID" 2>/dev/null || true
          fi
          if [ -n "$EOF_PID" ]; then
            /bin/kill -TERM "$EOF_PID" 2>/dev/null || true
          fi
          if [ -n "$PM_PID" ]; then
            /bin/kill -TERM "$PM_PID" 2>/dev/null || true
            /bin/sleep 0.25
            if /bin/kill -0 "$PM_PID" 2>/dev/null; then
              /bin/kill -KILL "$PM_PID" 2>/dev/null || true
            fi
            wait "$PM_PID" 2>/dev/null || true
          fi
          /bin/rm -rf "$RUN_DIR" 2>/dev/null || true
        }
        trap cleanup EXIT INT TERM HUP
        /bin/mkdir -m 0755 "$RUN_DIR" || exit 1
        /usr/bin/mkfifo -m 0600 "$FIFO_PATH" || exit 1
        /usr/sbin/chown "$APP_UID" "$FIFO_PATH" || exit 1
        /usr/bin/touch "$LOG_PATH" && /bin/chmod 0644 "$LOG_PATH" || exit 1
        /usr/bin/touch "$RUN_DIR/shell_started" || exit 1
        CUR_ID=$(/bin/ps -p "$APP_PID" -o uid=,lstart= 2>/dev/null | /usr/bin/awk '{$1=$1;print}')
        [ "$CUR_ID" = "$APP_UID $APP_LSTART" ] || exit 1
        [ -p "$FIFO_PATH" ] && [ ! -L "$FIFO_PATH" ] || exit 1
        SH_PID=$$
        ( /bin/sleep 1; C2=$(/bin/ps -p "$APP_PID" -o uid=,lstart= 2>/dev/null | /usr/bin/awk '{$1=$1;print}'); [ "$C2" = "$APP_UID $APP_LSTART" ] || /bin/kill -TERM "$SH_PID" 2>/dev/null ) &
        GUARD_PID=$!
        exec 3< "$FIFO_PATH"
        /bin/kill -TERM "$GUARD_PID" 2>/dev/null || true
        wait "$GUARD_PID" 2>/dev/null || true
        GUARD_PID=""
        printf '%s' "$SESSION_ID" > "$RUN_DIR/fifo_opened" || exit 1
        /usr/bin/powermetrics --samplers cpu_power -i 1500 >> "$LOG_PATH" 2>/dev/null &
        PM_PID=$!
        /bin/sleep 0.05
        /bin/kill -0 "$PM_PID" 2>/dev/null || exit 1
        /usr/bin/touch "$RUN_DIR/pm_launched" || exit 1
        /usr/bin/touch "$RUN_DIR/ready" || exit 1
        ( /bin/cat <&3 >/dev/null 2>&1 ) &
        EOF_PID=$!
        while /bin/kill -0 "$EOF_PID" 2>/dev/null && /bin/kill -0 "$PM_PID" 2>/dev/null; do
          LOG_BYTES=$(/usr/bin/wc -c < "$LOG_PATH" 2>/dev/null | /usr/bin/tr -d ' ')
          if [ -n "$LOG_BYTES" ] && [ "$LOG_BYTES" -gt \(softLogLimitBytes) ]; then
            : > "$LOG_PATH"
          fi
          /bin/sleep 1
        done
        """
    }

    private static func wrapAppleScript(_ shellCmd: String) -> String {
        let escaped = shellCmd
            .replacingOccurrences(of: "\\", with: "\\\\")
            .replacingOccurrences(of: "\"", with: "\\\"")
        return "do shell script \"\(escaped)\" with administrator privileges"
    }
}

enum PowerWattMonitor {
    static func sample(cpuLoadPercent: Double, isOnAc: Bool, isCharging: Bool) -> PowerWattSample {
        let service = IOServiceGetMatchingService(kIOMainPortDefault, IOServiceMatching("AppleSmartBattery"))
        if service != 0 {
            defer { IOObjectRelease(service) }
            var propsRef: Unmanaged<CFMutableDictionary>?
            if IORegistryEntryCreateCFProperties(service, &propsRef, kCFAllocatorDefault, 0) == kIOReturnSuccess,
               let dict = propsRef?.takeRetainedValue() as? [String: Any] {

                let voltageMv = (dict["Voltage"] as? NSNumber)?.doubleValue ?? 0
                let rawAmp = (dict["InstantAmperage"] as? NSNumber)?.int64Value
                    ?? (dict["Amperage"] as? NSNumber)?.int64Value
                    ?? 0
                let signedAmpMa = Double(rawAmp)
                let volts = voltageMv / 1000.0
                let amps = signedAmpMa / 1000.0
                let battWatts = abs(volts * amps)

                var ratedWatts = 0
                if let adapter = dict["AdapterDetails"] as? [String: Any],
                   let w = (adapter["Watts"] as? NSNumber)?.intValue {
                    ratedWatts = w
                }

                var sysLoadWatts: Double = 0
                var sysPowerInWatts: Double = 0
                if let telemetry = dict["PowerTelemetryData"] as? [String: Any] {
                    if let sysLoadMw = (telemetry["SystemLoad"] as? NSNumber)?.doubleValue, sysLoadMw > 0 {
                        sysLoadWatts = sysLoadMw / 1000.0
                    }
                    if let sysInMw = (telemetry["SystemPowerIn"] as? NSNumber)?.doubleValue, sysInMw > 0 {
                        sysPowerInWatts = sysInMw / 1000.0
                    }
                }

                if sysLoadWatts > 0 {
                    return PowerWattSample(
                        systemWatts: sysLoadWatts,
                        batteryWatts: battWatts,
                        adapterInputWatts: sysPowerInWatts,
                        adapterRatedWatts: ratedWatts,
                        voltageVolts: volts,
                        amperageAmps: amps,
                        sourceLabel: "SMC Telemetry (Live)",
                        isHardwareSensor: true
                    )
                }

                if !isOnAc && battWatts > 0.5 {
                    return PowerWattSample(
                        systemWatts: battWatts,
                        batteryWatts: battWatts,
                        adapterInputWatts: 0,
                        adapterRatedWatts: ratedWatts,
                        voltageVolts: volts,
                        amperageAmps: amps,
                        sourceLabel: "Battery V×A (Live)",
                        isHardwareSensor: true
                    )
                }

                if sysPowerInWatts > 0 {
                    let netSystem = max(1.0, sysPowerInWatts - (isCharging ? battWatts : 0))
                    return PowerWattSample(
                        systemWatts: netSystem,
                        batteryWatts: battWatts,
                        adapterInputWatts: sysPowerInWatts,
                        adapterRatedWatts: ratedWatts,
                        voltageVolts: volts,
                        amperageAmps: amps,
                        sourceLabel: "SMC PowerIn (Live)",
                        isHardwareSensor: true
                    )
                }

                if volts > 0 {
                    let est = estimateWatts(cpuLoad: cpuLoadPercent, isOnAc: isOnAc)
                    return PowerWattSample(
                        systemWatts: est,
                        batteryWatts: battWatts,
                        adapterInputWatts: ratedWatts > 0 ? Double(ratedWatts) : 0,
                        adapterRatedWatts: ratedWatts,
                        voltageVolts: volts,
                        amperageAmps: amps,
                        sourceLabel: "Estimasi AC + Sensor V×A",
                        isHardwareSensor: false
                    )
                }
            }
        }

        let est = estimateWatts(cpuLoad: cpuLoadPercent, isOnAc: isOnAc)
        return PowerWattSample(
            systemWatts: est,
            batteryWatts: 0,
            adapterInputWatts: 0,
            adapterRatedWatts: 0,
            voltageVolts: 0,
            amperageAmps: 0,
            sourceLabel: "Estimasi Load CPU",
            isHardwareSensor: false
        )
    }

    static func measureCpuPackageWattsOnce() -> (success: Bool, summary: String) {
        let res = ShellRunner.runAdminShell("/usr/bin/powermetrics --samplers cpu_power -n 1 -i 400 | grep -iE 'Package Power|CPU Power|GPU Power|Combined Power' | head -n 4")
        if res.success && !res.output.isEmpty {
            let compact = res.output
                .components(separatedBy: .newlines)
                .map { $0.trimmingCharacters(in: .whitespaces) }
                .joined(separator: " • ")
            return (true, compact)
        }
        return (false, res.output.isEmpty ? "Dibatalkan atau data powermetrics tidak tersedia." : res.output)
    }

    static var isLivePkgRunning: Bool {
        LivePkgStreamManager.shared.isRunning
    }

    static func startLivePkgStream(onStop: @escaping () -> Void) {
        LivePkgStreamManager.shared.start(onStop: onStop)
    }

    static func stopLivePkgStream() {
        LivePkgStreamManager.shared.stop()
    }

    static func readLatestLivePkgWatts() -> (watts: Double, rawLine: String)? {
        LivePkgStreamManager.shared.cachedLivePkgWatts
    }

    private static func estimateWatts(cpuLoad: Double, isOnAc: Bool) -> Double {
        let baseIdle = isOnAc ? 8.5 : 6.5
        let dynamicSpan = isOnAc ? 26.0 : 18.0
        return baseIdle + (dynamicSpan * pow(max(0, min(100, cpuLoad)) / 100.0, 0.85))
    }
}
