import Foundation
import Combine

private final class ActiveProcessRegistry: @unchecked Sendable {
    private let lock = NSLock()
    private var entries: [UUID: ManagedProcessHandle] = [:]

    func register(_ handle: ManagedProcessHandle) -> UUID {
        let token = UUID()
        lock.lock()
        entries[token] = handle
        lock.unlock()
        return token
    }

    func unregister(_ token: UUID) {
        lock.lock()
        entries.removeValue(forKey: token)
        lock.unlock()
    }

    func cancelAll() {
        lock.lock()
        let handles = Array(entries.values)
        entries.removeAll()
        lock.unlock()
        for handle in handles {
            handle.cancel()
        }
    }

    var activeCount: Int {
        lock.lock()
        defer { lock.unlock() }
        return entries.count
    }
}

@MainActor
final class TelemetryManager: ObservableObject {
    static let shared = TelemetryManager()

    @Published var hardware: HardwareProfile
    @Published var capabilities: PowerCapabilities
    @Published var cpuSample: CpuSample
    @Published var memory: MemorySnapshot
    @Published var powerState: LivePowerState
    @Published var powerWatt: PowerWattSample
    @Published var healthReport: HardwareHealthReport
    @Published var cpuHistory: [Double] = Array(repeating: 0, count: 60)
    @Published var tempHistory: [Double] = Array(repeating: 45, count: 60)
    @Published var wattHistory: [Double] = Array(repeating: 10, count: 60)
    @Published var pkgPowerSummary: String = ""
    @Published var isLivePkgActive: Bool = false
    @Published var isStartupInitialized: Bool = false
    @Published var isPowerOperationInProgress: Bool = false
    @Published var statusBanner: String = "Menyiapkan telemetri macOS Sequoia..."
    @Published var availableUpdate: ReleaseInfo?

    var arePowerControlsDisabled: Bool {
        !isStartupInitialized || isPowerOperationInProgress
    }

    private let cpuMonitor: CpuMonitor
    private var timer: Timer?
    private var currentPollInterval: TimeInterval = 1.0
    private var lastAutoCleanDate: Date = .distantPast
    private var lastBatteryAlertState: String = ""

    private let startupQueue = DispatchQueue(label: "com.atunnercode.startup", qos: .userInitiated)
    private let powerPollQueue = DispatchQueue(label: "com.atunnercode.powerpoll", qos: .utility)
    private let powerOperationQueue = DispatchQueue(label: "com.atunnercode.powerop", qos: .userInitiated)
    private let batteryFallbackQueue = DispatchQueue(label: "com.atunnercode.batteryfallback", qos: .utility)
    private let activeProcessRegistry = ActiveProcessRegistry()

    var activeManagedProcessCount: Int {
        activeProcessRegistry.activeCount
    }

    private var isStartupInFlight: Bool = false
    private var isInFlightStartupCancelled: Bool = false
    private var pendingStartupAfterInFlight: Bool = false
    private var startupGeneration: UInt64 = 0
    private var isPowerPollInFlight: Bool = false
    private var isInFlightPollCancelled: Bool = false
    private var pendingPowerPollIsOnAc: Bool? = nil
    private var powerStateGeneration: UInt64 = 0
    private var isBatteryFallbackInFlight: Bool = false
    private var isInFlightFallbackCancelled: Bool = false
    private var pendingBatteryFallbackForce: Bool? = nil
    private var batteryFallbackGeneration: UInt64 = 0
    private var healthAuditGeneration: UInt64 = 0
    private var isMeasuringPkgOnce: Bool = false
    private var lastBatteryFallbackUptime: TimeInterval?
    private let batteryFallbackTTL: TimeInterval
    private let uptimeProvider: @Sendable () -> TimeInterval

    private let hardwareDetector: @Sendable (ManagedProcessHandle) -> HardwareProfile
    private let healthAuditor: @Sendable (ProcessInfo.ThermalState, ManagedProcessHandle) -> HardwareHealthReport
    private let batteryFallbackReader: @Sendable (ManagedProcessHandle) -> PowerSourceState?
    private let liveStateReader: @Sendable (Bool, ManagedProcessHandle) -> LivePowerState
    private let capabilitiesDetector: @Sendable (ManagedProcessHandle) -> PowerCapabilities
    private let presetApplier: @Sendable (PowerPresetConfig, PowerCapabilities) -> (success: Bool, message: String)
    private let ultraApplier: @Sendable (PowerCapabilities) -> (success: Bool, message: String)
    private let powerRestorer: @Sendable (PowerCapabilities) -> (success: Bool, message: String)
    private let pkgOnceMeasurer: @Sendable () -> (success: Bool, summary: String)
    private let activePresetSaver: @MainActor (String) -> Void
    private let notifier: @MainActor (String, String) -> Void

    private convenience init() {
        let os = ProcessInfo.processInfo.operatingSystemVersion
        let model = ShellRunner.sysctlString("hw.model") ?? "Mac"
        let cpuBrand = ShellRunner.sysctlString("machdep.cpu.brand_string") ?? "Intel / Apple CPU"
        let phys = Int(ShellRunner.sysctlInt32("hw.physicalcpu") ?? Int32(ProcessInfo.processInfo.processorCount))
        let logical = Int(ShellRunner.sysctlInt32("hw.logicalcpu") ?? Int32(ProcessInfo.processInfo.processorCount))
        let memBytes = ShellRunner.sysctlInt64("hw.memsize") ?? Int64(ProcessInfo.processInfo.physicalMemory)
        let baseFreqHz = ShellRunner.sysctlInt64("hw.cpufrequency") ?? 0
        let baseGhz = baseFreqHz > 0 ? Double(baseFreqHz) / 1_000_000_000.0 : 1.9

        #if arch(arm64)
        let arch = "arm64 (Apple Silicon)"
        let isAS = true
        #else
        let arch = "x86_64 (Intel)"
        let isAS = false
        #endif

        let placeholderHw = HardwareProfile(
            manufacturer: "Apple Inc.",
            modelIdentifier: model,
            osVersion: "macOS \(os.majorVersion).\(os.minorVersion).\(os.patchVersion)",
            architecture: arch,
            cpuName: cpuBrand,
            physicalCores: phys,
            logicalProcessors: logical,
            totalRamGB: Double(memBytes) / 1_073_741_824.0,
            gpuSummary: "Mendeteksi GPU...",
            baseFreqGhz: baseGhz,
            isAppleSilicon: isAS
        )
        let placeholderCaps = PowerCapabilities(
            supportsLowPowerMode: false,
            supportsPowerNap: false,
            supportsTcpKeepAlive: false,
            supportsProximityWake: false,
            supportsCpuFrequencyCap: false,
            xcpmMode: nil,
            xcpmLpmEnabled: false,
            xcpmLpmMaxGhz: nil,
            xcpmMinGhz: nil,
            xcpmMaxGhz: nil
        )
        let monitor = CpuMonitor(baseGhz: baseGhz)
        let firstCpu = monitor.sample(lowPowerMode: false, allowSynchronousFallback: false)
        let placeholderPowerState = LivePowerState(
            lowPowerMode: false,
            powerNap: false,
            tcpKeepAlive: false,
            proximityWake: false,
            caffeinateActive: false,
            detectedModeLabel: "Memeriksa...",
            summaryDetail: "Memeriksa status daya..."
        )
        let placeholderHealth = HardwareHealthReport(
            healthScore: 0,
            batteryHealthPercent: 100,
            batteryCycleCount: 0,
            batteryCondition: "Memeriksa...",
            thermalDiagnostic: "Nominal",
            thermalAdvice: "",
            diskFreeGB: 0,
            diskTotalGB: 0,
            userCacheSizeMB: 0
        )

        self.init(
            hardware: placeholderHw,
            capabilities: placeholderCaps,
            cpuSample: firstCpu,
            memory: MemoryEngine.getSnapshot(),
            powerState: placeholderPowerState,
            powerWatt: PowerWattMonitor.sample(cpuLoadPercent: firstCpu.loadPercent, isOnAc: firstCpu.isOnAc, isCharging: firstCpu.isCharging),
            healthReport: placeholderHealth,
            cpuMonitor: monitor,
            isStartupInitialized: false
        )
    }

    init(
        hardware: HardwareProfile,
        capabilities: PowerCapabilities,
        cpuSample: CpuSample,
        memory: MemorySnapshot,
        powerState: LivePowerState,
        powerWatt: PowerWattSample,
        healthReport: HardwareHealthReport,
        cpuMonitor: CpuMonitor,
        isStartupInitialized: Bool = true,
        batteryFallbackTTL: TimeInterval = 10.0,
        uptimeProvider: @escaping @Sendable () -> TimeInterval = { ProcessInfo.processInfo.systemUptime },
        hardwareDetector: @escaping @Sendable (ManagedProcessHandle) -> HardwareProfile = { HardwareProfiler.detect(handle: $0) },
        healthAuditor: @escaping @Sendable (ProcessInfo.ThermalState, ManagedProcessHandle) -> HardwareHealthReport = { HardwareHealthEngine.runAudit(thermalState: $0, handle: $1) },
        batteryFallbackReader: @escaping @Sendable (ManagedProcessHandle) -> PowerSourceState? = { CpuMonitor.readPowerSourceViaPmset(handle: $0) },
        liveStateReader: @escaping @Sendable (Bool, ManagedProcessHandle) -> LivePowerState = { isOnAc, handle in PowerTuner.shared.detectLiveState(isOnAc: isOnAc, handle: handle) },
        capabilitiesDetector: @escaping @Sendable (ManagedProcessHandle) -> PowerCapabilities = { handle in PowerCapabilities.detect(handle: handle) },
        presetApplier: @escaping @Sendable (PowerPresetConfig, PowerCapabilities) -> (success: Bool, message: String) = { PowerTuner.shared.applyPreset($0, capabilities: $1) },
        ultraApplier: @escaping @Sendable (PowerCapabilities) -> (success: Bool, message: String) = { PowerTuner.shared.applyUltraEfficient(capabilities: $0) },
        powerRestorer: @escaping @Sendable (PowerCapabilities) -> (success: Bool, message: String) = { PowerTuner.shared.restorePreviousOrDefault(capabilities: $0) },
        pkgOnceMeasurer: @escaping @Sendable () -> (success: Bool, summary: String) = { PowerWattMonitor.measureCpuPackageWattsOnce() },
        activePresetSaver: @escaping @MainActor (String) -> Void = { presetId in
            AppSettingsStore.shared.settings.activePresetId = presetId
            AppSettingsStore.shared.save()
        },
        notifier: @escaping @MainActor (String, String) -> Void = { title, message in
            NotificationHelper.shared.notify(title: title, message: message)
        }
    ) {
        self.hardware = hardware
        self.capabilities = capabilities
        self.cpuSample = cpuSample
        self.memory = memory
        self.powerState = powerState
        self.powerWatt = powerWatt
        self.healthReport = healthReport
        self.cpuMonitor = cpuMonitor
        self.isStartupInitialized = isStartupInitialized
        self.batteryFallbackTTL = batteryFallbackTTL
        self.uptimeProvider = uptimeProvider
        self.hardwareDetector = hardwareDetector
        self.healthAuditor = healthAuditor
        self.batteryFallbackReader = batteryFallbackReader
        self.liveStateReader = liveStateReader
        self.capabilitiesDetector = capabilitiesDetector
        self.presetApplier = presetApplier
        self.ultraApplier = ultraApplier
        self.powerRestorer = powerRestorer
        self.pkgOnceMeasurer = pkgOnceMeasurer
        self.activePresetSaver = activePresetSaver
        self.notifier = notifier
        if isStartupInitialized {
            self.statusBanner = "Siap memantau macOS Sequoia"
        }
    }

    func startMonitoring() {
        performStartupInitialization()
        guard timer == nil else { return }

        ScreenTimeEngine.shared.start { [weak self] in
            self?.cpuSample.isOnAc ?? false
        }

        scheduleTimer(interval: powerState.lowPowerMode ? 2.0 : 1.0)

        UpdateChecker.checkIfNeeded { [weak self] release in
            self?.availableUpdate = release
        }
    }

    func performStartupInitialization() {
        guard !isStartupInitialized else { return }
        if isStartupInFlight {
            if isInFlightStartupCancelled {
                pendingStartupAfterInFlight = true
            }
            return
        }
        isStartupInFlight = true
        isInFlightStartupCancelled = false
        pendingStartupAfterInFlight = false
        startupGeneration &+= 1
        let reqGen = startupGeneration
        let powerGenAtStart = powerStateGeneration
        let isOnAc = cpuSample.isOnAc
        let thermalState = cpuSample.thermalState

        let hwDetector = hardwareDetector
        let capsDetector = capabilitiesDetector
        let stateReader = liveStateReader
        let auditor = healthAuditor
        let registry = activeProcessRegistry
        let handle = ManagedProcessHandle()
        let token = registry.register(handle)

        startupQueue.async { [weak self] in
            defer { registry.unregister(token) }
            let hw = hwDetector(handle)
            if handle.isCancelled {
                Task { @MainActor [weak self] in
                    self?.completeStartupInFlight(reqGen: reqGen, cancelled: true, hw: nil, caps: nil, pwr: nil, health: nil, powerGenAtStart: powerGenAtStart)
                }
                return
            }
            let caps = capsDetector(handle)
            if handle.isCancelled {
                Task { @MainActor [weak self] in
                    self?.completeStartupInFlight(reqGen: reqGen, cancelled: true, hw: nil, caps: nil, pwr: nil, health: nil, powerGenAtStart: powerGenAtStart)
                }
                return
            }
            let pwr = stateReader(isOnAc, handle)
            if handle.isCancelled {
                Task { @MainActor [weak self] in
                    self?.completeStartupInFlight(reqGen: reqGen, cancelled: true, hw: nil, caps: nil, pwr: nil, health: nil, powerGenAtStart: powerGenAtStart)
                }
                return
            }
            let health = auditor(thermalState, handle)

            Task { @MainActor [weak self] in
                self?.completeStartupInFlight(
                    reqGen: reqGen,
                    cancelled: handle.isCancelled,
                    hw: hw,
                    caps: caps,
                    pwr: pwr,
                    health: health,
                    powerGenAtStart: powerGenAtStart
                )
            }
        }
    }

    private func completeStartupInFlight(
        reqGen: UInt64,
        cancelled: Bool,
        hw: HardwareProfile?,
        caps: PowerCapabilities?,
        pwr: LivePowerState?,
        health: HardwareHealthReport?,
        powerGenAtStart: UInt64
    ) {
        if reqGen == startupGeneration {
            isStartupInFlight = false
            isInFlightStartupCancelled = false
        } else {
            // Even when superseded by stopMonitoring(), this worker was the sole active startup worker
            isStartupInFlight = false
            isInFlightStartupCancelled = false
        }

        if reqGen == startupGeneration, !cancelled,
           let hw = hw, let caps = caps, let pwr = pwr, let health = health {
            self.hardware = hw
            self.cpuMonitor.updateBaseGhz(hw.baseFreqGhz)
            self.capabilities = caps
            self.healthReport = health
            if self.powerStateGeneration == powerGenAtStart {
                self.powerState = pwr
            }
            self.isStartupInitialized = true
            if !self.isPowerOperationInProgress {
                self.statusBanner = "Siap memantau macOS Sequoia"
            }
            if self.timer != nil {
                let targetInterval: TimeInterval = self.powerState.lowPowerMode ? 2.0 : 1.0
                if self.currentPollInterval != targetInterval {
                    self.scheduleTimer(interval: targetInterval)
                }
            }
        }

        if pendingStartupAfterInFlight && !isStartupInitialized {
            pendingStartupAfterInFlight = false
            performStartupInitialization()
        }
    }

    private func scheduleTimer(interval: TimeInterval) {
        timer?.invalidate()
        currentPollInterval = interval
        timer = Timer.scheduledTimer(withTimeInterval: interval, repeats: true) { [weak self] _ in
            Task { @MainActor in
                self?.tick()
            }
        }
    }

    func stopMonitoring() {
        timer?.invalidate()
        timer = nil
        pendingStartupAfterInFlight = false
        pendingPowerPollIsOnAc = nil
        pendingBatteryFallbackForce = nil
        if isStartupInFlight { isInFlightStartupCancelled = true }
        if isPowerPollInFlight { isInFlightPollCancelled = true }
        if isBatteryFallbackInFlight { isInFlightFallbackCancelled = true }
        startupGeneration &+= 1
        powerStateGeneration &+= 1
        batteryFallbackGeneration &+= 1
        healthAuditGeneration &+= 1
        activeProcessRegistry.cancelAll()
        ScreenTimeEngine.shared.stop()
    }

    func tick() {
        // Sample CPU counters exactly once per monitoring tick without synchronous subprocess fallback.
        // Use the latest known Low Power Mode state for frequency estimation.
        let cpu = cpuMonitor.sample(lowPowerMode: powerState.lowPowerMode, allowSynchronousFallback: false)
        if cpuMonitor.lastPowerSourceUsedIOKit {
            batteryFallbackGeneration &+= 1
            pendingBatteryFallbackForce = nil
        } else {
            scheduleBatteryFallbackRefresh()
        }
        schedulePowerStateRefresh(isOnAc: cpu.isOnAc)
        let mem = MemoryEngine.getSnapshot()
        var watt = PowerWattMonitor.sample(cpuLoadPercent: cpu.loadPercent, isOnAc: cpu.isOnAc, isCharging: cpu.isCharging)
        if isLivePkgActive, let livePkg = PowerWattMonitor.readLatestLivePkgWatts() {
            watt = PowerWattSample(
                systemWatts: livePkg.watts,
                batteryWatts: watt.batteryWatts,
                adapterInputWatts: watt.adapterInputWatts,
                adapterRatedWatts: watt.adapterRatedWatts,
                voltageVolts: watt.voltageVolts,
                amperageAmps: watt.amperageAmps,
                sourceLabel: "CPU PKG Live (powermetrics)",
                isHardwareSensor: true
            )
            self.pkgPowerSummary = livePkg.rawLine
        }
        self.cpuSample = cpu
        self.memory = mem
        self.powerWatt = watt

        cpuHistory.append(cpu.loadPercent)
        if cpuHistory.count > 60 { cpuHistory.removeFirst() }

        tempHistory.append(cpu.estimatedTempC)
        if tempHistory.count > 60 { tempHistory.removeFirst() }

        wattHistory.append(watt.systemWatts)
        if wattHistory.count > 60 { wattHistory.removeFirst() }

        checkAutoClean(mem: mem)
        checkSmartBatteryAlert(cpu: cpu)
    }

    func refreshHealthAudit() {
        let thermal = cpuSample.thermalState
        healthAuditGeneration &+= 1
        let reqGen = healthAuditGeneration
        let auditor = healthAuditor
        let registry = activeProcessRegistry
        let handle = ManagedProcessHandle()
        let token = registry.register(handle)

        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            defer { registry.unregister(token) }
            let report = auditor(thermal, handle)
            Task { @MainActor [weak self] in
                guard let self = self,
                      reqGen == self.healthAuditGeneration,
                      !handle.isCancelled else { return }
                self.healthReport = report
                self.statusBanner = "Audit kesehatan selesai — Skor \(report.healthScore)/100"
            }
        }
    }

    func measurePkgPowerOnce() {
        guard !isMeasuringPkgOnce else {
            statusBanner = "Pengukuran CPU PKG Power sedang berjalan..."
            return
        }
        isMeasuringPkgOnce = true
        statusBanner = "Mengukur CPU PKG Power via powermetrics..."
        let measurer = pkgOnceMeasurer
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let res = measurer()
            DispatchQueue.main.async {
                guard let self = self else { return }
                self.isMeasuringPkgOnce = false
                self.pkgPowerSummary = res.summary
                self.statusBanner = res.success ? "CPU PKG Power terukur" : res.summary
            }
        }
    }

    func toggleLivePkgPower() {
        let manager = LivePkgStreamManager.shared
        if isLivePkgActive || manager.isBusy {
            manager.stop()
            isLivePkgActive = false
            statusBanner = "Menghentikan Live CPU PKG Power..."
        } else {
            isLivePkgActive = true
            statusBanner = "Menyalakan Live CPU PKG Power (1x izin Admin)..."
            let started = manager.start(
                onStateChange: { [weak self] newState in
                    guard let self = self else { return }
                    switch newState {
                    case .authorizing:
                        self.statusBanner = "Menunggu izin Admin untuk Live CPU PKG Power..."
                    case .launchingPowermetrics:
                        self.statusBanner = "Menyiapkan powermetrics..."
                    case .running:
                        self.isLivePkgActive = true
                        self.statusBanner = "Live CPU PKG Power aktif"
                    case .stopping:
                        self.statusBanner = "Menghentikan Live CPU PKG Power..."
                    case .stopped:
                        self.isLivePkgActive = false
                        self.statusBanner = "Live CPU PKG Power dihentikan"
                    case .failed(let reason):
                        self.isLivePkgActive = false
                        self.statusBanner = "Live CPU PKG Power gagal: \(reason)"
                    }
                },
                onStop: { [weak self] in
                    self?.isLivePkgActive = false
                }
            )
            if !started {
                isLivePkgActive = false
            }
        }
    }

    func cleanMemory(useAdminPurge: Bool) {
        statusBanner = useAdminPurge ? "Membersihkan kernel & disk cache..." : "Membersihkan app cache..."
        DispatchQueue.global(qos: .userInitiated).async {
            let res = MemoryEngine.optimize(useAdminPurge: useAdminPurge)
            let snap = MemoryEngine.getSnapshot()
            DispatchQueue.main.async {
                self.memory = snap
                if res.success {
                    self.statusBanner = String(format: "RAM dibersihkan (%.0f ms) • Bebas %.1f MB", res.durationMs, res.freedMB)
                    NotificationHelper.shared.notify(
                        title: "ATunnerCode RAM Optimizer",
                        message: String(format: "Pembersihan selesai (%.1f MB dibebaskan).", res.freedMB)
                    )
                } else {
                    self.statusBanner = res.details
                }
            }
        }
    }

    func scheduleBatteryFallbackRefresh(force: Bool = false) {
        if isBatteryFallbackInFlight {
            if isInFlightFallbackCancelled {
                // Coalesce: never downgrade an already pending forced request
                pendingBatteryFallbackForce = (pendingBatteryFallbackForce ?? false) || force
            }
            return
        }
        let now = uptimeProvider()
        if !force, let last = lastBatteryFallbackUptime, (now - last) < batteryFallbackTTL {
            return
        }
        isBatteryFallbackInFlight = true
        isInFlightFallbackCancelled = false
        pendingBatteryFallbackForce = nil
        batteryFallbackGeneration &+= 1
        let reqGen = batteryFallbackGeneration
        let reader = batteryFallbackReader
        let registry = activeProcessRegistry
        let handle = ManagedProcessHandle()
        let token = registry.register(handle)

        batteryFallbackQueue.async { [weak self] in
            defer { registry.unregister(token) }
            let fallback = reader(handle)
            Task { @MainActor [weak self] in
                guard let self = self else { return }
                self.isBatteryFallbackInFlight = false
                self.isInFlightFallbackCancelled = false
                if reqGen == self.batteryFallbackGeneration && !handle.isCancelled,
                   let validFallback = fallback, validFallback != .unknown {
                    self.lastBatteryFallbackUptime = self.uptimeProvider()
                    self.cpuMonitor.updateCachedFallbackPower(validFallback)
                    self.cpuSample = CpuSample(
                        loadPercent: self.cpuSample.loadPercent,
                        estimatedGhz: self.cpuSample.estimatedGhz,
                        thermalState: self.cpuSample.thermalState,
                        thermalLabel: self.cpuSample.thermalLabel,
                        estimatedTempC: self.cpuSample.estimatedTempC,
                        powerSource: validFallback
                    )
                }
                if let deferredForce = self.pendingBatteryFallbackForce {
                    self.pendingBatteryFallbackForce = nil
                    self.scheduleBatteryFallbackRefresh(force: deferredForce)
                }
            }
        }
    }

    func schedulePowerStateRefresh(isOnAc: Bool) {
        if isPowerPollInFlight {
            if isInFlightPollCancelled {
                pendingPowerPollIsOnAc = isOnAc
            }
            return
        }
        isPowerPollInFlight = true
        isInFlightPollCancelled = false
        pendingPowerPollIsOnAc = nil
        powerStateGeneration &+= 1
        let requestGen = powerStateGeneration
        let reader = liveStateReader
        let registry = activeProcessRegistry
        let handle = ManagedProcessHandle()
        let token = registry.register(handle)

        powerPollQueue.async { [weak self] in
            defer { registry.unregister(token) }
            let pwr = reader(isOnAc, handle)
            Task { @MainActor [weak self] in
                guard let self = self else { return }
                self.isPowerPollInFlight = false
                self.isInFlightPollCancelled = false
                if requestGen == self.powerStateGeneration && !handle.isCancelled {
                    self.powerState = pwr
                    let targetInterval: TimeInterval = pwr.lowPowerMode ? 2.0 : 1.0
                    if self.timer != nil && self.currentPollInterval != targetInterval {
                        self.scheduleTimer(interval: targetInterval)
                    }
                }
                if let deferredAc = self.pendingPowerPollIsOnAc {
                    self.pendingPowerPollIsOnAc = nil
                    self.schedulePowerStateRefresh(isOnAc: deferredAc)
                }
            }
        }
    }

    func applyPreset(_ preset: PowerPresetConfig) {
        guard isStartupInitialized else {
            statusBanner = "Menunggu inisialisasi perangkat keras selesai..."
            return
        }
        guard !isPowerOperationInProgress else {
            statusBanner = "Operasi pengaturan daya sedang berjalan..."
            return
        }
        activePresetSaver(preset.id)
        let applier = presetApplier
        performPowerOperation(
            inProgressMessage: "Menerapkan profil '\(preset.name)'...",
            notificationTitle: "ATunnerCode Power Tuner"
        ) { caps in
            applier(preset, caps)
        }
    }

    func applyUltraPowerSave() {
        guard isStartupInitialized else {
            statusBanner = "Menunggu inisialisasi perangkat keras selesai..."
            return
        }
        guard !isPowerOperationInProgress else {
            statusBanner = "Operasi pengaturan daya sedang berjalan..."
            return
        }
        activePresetSaver("ultrasave")
        let applier = ultraApplier
        performPowerOperation(
            inProgressMessage: "Menerapkan profil Ultra Efficient...",
            notificationTitle: "ATunnerCode Ultra Efficient"
        ) { caps in
            applier(caps)
        }
    }

    func restorePowerSettings() {
        guard isStartupInitialized else {
            statusBanner = "Menunggu inisialisasi perangkat keras selesai..."
            return
        }
        guard !isPowerOperationInProgress else {
            statusBanner = "Operasi pengaturan daya sedang berjalan..."
            return
        }
        let restorer = powerRestorer
        performPowerOperation(
            inProgressMessage: "Memulihkan pengaturan daya awal...",
            notificationTitle: nil
        ) { caps in
            restorer(caps)
        }
    }

    private func performPowerOperation(
        inProgressMessage: String,
        notificationTitle: String?,
        operation: @escaping @Sendable (PowerCapabilities) -> (success: Bool, message: String)
    ) {
        isPowerOperationInProgress = true
        statusBanner = inProgressMessage
        powerStateGeneration &+= 1

        let currentCaps = capabilities
        let isOnAc = cpuSample.isOnAc
        let capsDetector = capabilitiesDetector
        let reader = liveStateReader

        powerOperationQueue.async { [weak self] in
            let res = operation(currentCaps)
            let updatedCaps = capsDetector(ManagedProcessHandle())
            let updatedState = reader(isOnAc, ManagedProcessHandle())

            Task { @MainActor [weak self] in
                guard let self = self else { return }
                self.powerStateGeneration &+= 1
                self.capabilities = updatedCaps
                self.powerState = updatedState
                self.isPowerOperationInProgress = false
                if self.timer != nil {
                    self.scheduleTimer(interval: updatedState.lowPowerMode ? 2.0 : 1.0)
                }
                self.statusBanner = res.message
                if res.success, let title = notificationTitle {
                    self.notifier(title, res.message)
                }
            }
        }
    }

    private func checkAutoClean(mem: MemorySnapshot) {
        let settings = AppSettingsStore.shared.settings
        guard settings.autoCleanEnabled else { return }
        guard mem.loadPercent >= settings.autoCleanThresholdPercent else { return }
        let elapsed = Date().timeIntervalSince(lastAutoCleanDate)
        guard elapsed >= Double(settings.autoCleanIntervalMinutes * 60) else { return }
        lastAutoCleanDate = Date()
        cleanMemory(useAdminPurge: false)
    }

    private func checkSmartBatteryAlert(cpu: CpuSample) {
        let settings = AppSettingsStore.shared.settings
        guard settings.smartBatteryAlertEnabled else { return }
        switch cpu.powerSource {
        case .ac(let pct, let isCharging):
            if isCharging && pct >= settings.batteryHighAlertPercent {
                if lastBatteryAlertState != "HIGH" {
                    lastBatteryAlertState = "HIGH"
                    NotificationHelper.shared.notify(
                        title: "Smart Battery Care",
                        message: "Baterai mencapai \(pct)%. Cabut charger untuk menjaga umur baterai."
                    )
                }
            } else if pct > settings.batteryLowAlertPercent + 5 && pct < settings.batteryHighAlertPercent - 5 {
                lastBatteryAlertState = ""
            }
        case .battery(let pct):
            if pct <= settings.batteryLowAlertPercent {
                if lastBatteryAlertState != "LOW" {
                    lastBatteryAlertState = "LOW"
                    NotificationHelper.shared.notify(
                        title: "Smart Battery Care",
                        message: "Baterai tersisa \(pct)%. Segera sambungkan charger."
                    )
                }
            } else if pct > settings.batteryLowAlertPercent + 5 && pct < settings.batteryHighAlertPercent - 5 {
                lastBatteryAlertState = ""
            }
        case .unknown:
            break
        }
    }
}
