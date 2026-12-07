import Foundation
import Darwin
import IOKit.ps

enum PowerSourceState: Equatable {
    case ac(batteryPercent: Int, isCharging: Bool)
    case battery(batteryPercent: Int)
    case unknown
}

struct CpuSample: Equatable {
    let loadPercent: Double
    let estimatedGhz: Double
    let thermalState: ProcessInfo.ThermalState
    let thermalLabel: String
    let estimatedTempC: Double
    let powerSource: PowerSourceState

    var isPowerSourceKnown: Bool {
        if case .unknown = powerSource { return false }
        return true
    }

    var isOnAc: Bool {
        if case .ac = powerSource { return true }
        return false
    }

    var batteryPercent: Int? {
        switch powerSource {
        case .ac(let pct, _), .battery(let pct):
            return pct
        case .unknown:
            return nil
        }
    }

    var isCharging: Bool {
        if case .ac(_, let charging) = powerSource { return charging }
        return false
    }
}

final class CpuMonitor {
    private var prevUser: UInt64 = 0
    private var prevSystem: UInt64 = 0
    private var prevIdle: UInt64 = 0
    private var prevNice: UInt64 = 0
    private var hasPrev = false
    private var baseGhz: Double
    private var cachedFallbackPower: PowerSourceState?
    private(set) var lastPowerSourceUsedIOKit: Bool = true
    private let iokitPowerReader: () -> PowerSourceState?

    init(
        baseGhz: Double = 2.0,
        iokitPowerReader: @escaping () -> PowerSourceState? = { CpuMonitor.readPowerSourceFromIOKit() }
    ) {
        self.baseGhz = baseGhz
        self.iokitPowerReader = iokitPowerReader
    }

    func updateBaseGhz(_ newBaseGhz: Double) {
        if newBaseGhz > 0 {
            self.baseGhz = newBaseGhz
        }
    }

    func updateCachedFallbackPower(_ value: PowerSourceState) {
        guard value != .unknown else { return }
        self.cachedFallbackPower = value
    }

    func sample(lowPowerMode: Bool = false, allowSynchronousFallback: Bool = true) -> CpuSample {
        let loadPct = readCpuLoadPercent()
        let thermal = ProcessInfo.processInfo.thermalState
        let (thermalLabel, estTemp) = mapThermal(thermal, load: loadPct)
        let power = readPowerSource(allowSynchronousFallback: allowSynchronousFallback)

        // Estimate dynamic frequency scaling from baseGhz and load (macOS hides MSR clock without Ring-0 kext)
        let minGhz = lowPowerMode ? 0.80 : max(0.8, baseGhz * 0.45)
        let maxCap = lowPowerMode ? min(baseGhz, 1.40) : (baseGhz * 1.65)
        let estGhz: Double
        if thermal == .critical || thermal == .serious {
            estGhz = min(baseGhz * 1.05, minGhz + (baseGhz - minGhz) * (loadPct / 100.0))
        } else {
            estGhz = minGhz + (maxCap - minGhz) * pow(loadPct / 100.0, 0.75)
        }

        return CpuSample(
            loadPercent: loadPct,
            estimatedGhz: estGhz,
            thermalState: thermal,
            thermalLabel: thermalLabel,
            estimatedTempC: estTemp,
            powerSource: power
        )
    }

    private func readCpuLoadPercent() -> Double {
        var numCPUs: natural_t = 0
        var cpuInfo: processor_info_array_t?
        var numCpuInfo: mach_msg_type_number_t = 0

        let result = host_processor_info(
            mach_host_self(),
            PROCESSOR_CPU_LOAD_INFO,
            &numCPUs,
            &cpuInfo,
            &numCpuInfo
        )

        guard result == KERN_SUCCESS, let info = cpuInfo else {
            return 0
        }

        defer {
            let size = vm_size_t(MemoryLayout<integer_t>.stride * Int(numCpuInfo))
            vm_deallocate(mach_task_self_, vm_address_t(bitPattern: info), size)
        }

        var totalUser: UInt64 = 0
        var totalSystem: UInt64 = 0
        var totalIdle: UInt64 = 0
        var totalNice: UInt64 = 0

        for i in 0..<Int(numCPUs) {
            let base = i * Int(CPU_STATE_MAX)
            totalUser += UInt64(UInt32(bitPattern: info[base + Int(CPU_STATE_USER)]))
            totalSystem += UInt64(UInt32(bitPattern: info[base + Int(CPU_STATE_SYSTEM)]))
            totalIdle += UInt64(UInt32(bitPattern: info[base + Int(CPU_STATE_IDLE)]))
            totalNice += UInt64(UInt32(bitPattern: info[base + Int(CPU_STATE_NICE)]))
        }

        defer {
            prevUser = totalUser
            prevSystem = totalSystem
            prevIdle = totalIdle
            prevNice = totalNice
            hasPrev = true
        }

        guard hasPrev else { return 0 }

        let dUser = totalUser &- prevUser
        let dSys = totalSystem &- prevSystem
        let dIdle = totalIdle &- prevIdle
        let dNice = totalNice &- prevNice
        let total = dUser + dSys + dIdle + dNice
        guard total > 0 else { return 0 }

        let busy = Double(dUser + dSys + dNice)
        return min(100.0, max(0.0, (busy / Double(total)) * 100.0))
    }

    private func mapThermal(_ state: ProcessInfo.ThermalState, load: Double) -> (String, Double) {
        switch state {
        case .nominal:
            return ("Nominal", 44.0 + (load * 0.25))
        case .fair:
            return ("Warm (Fair)", 64.0 + (load * 0.16))
        case .serious:
            return ("Hot (Serious)", 82.0 + (load * 0.10))
        case .critical:
            return ("Throttling (Critical)", 94.0 + (load * 0.05))
        @unknown default:
            return ("Nominal", 48.0)
        }
    }

    private func readPowerSource(allowSynchronousFallback: Bool) -> PowerSourceState {
        if let iokit = iokitPowerReader(), iokit != .unknown {
            lastPowerSourceUsedIOKit = true
            cachedFallbackPower = iokit
            return iokit
        }

        lastPowerSourceUsedIOKit = false
        if let cached = cachedFallbackPower {
            return cached
        }
        if allowSynchronousFallback, let fallback = Self.readPowerSourceViaPmset() {
            cachedFallbackPower = fallback
            return fallback
        }
        return .unknown
    }

    static func readPowerSourceFromIOKit() -> PowerSourceState? {
        if let snapshot = IOPSCopyPowerSourcesInfo()?.takeRetainedValue(),
           let list = IOPSCopyPowerSourcesList(snapshot)?.takeRetainedValue() as? [CFTypeRef] {
            for ps in list {
                if let desc = IOPSGetPowerSourceDescription(snapshot, ps)?.takeUnretainedValue() as? [String: Any] {
                    let state = desc[kIOPSPowerSourceStateKey] as? String ?? ""
                    let isOnAc = (state == kIOPSACPowerValue)
                    let cur = desc[kIOPSCurrentCapacityKey] as? Int ?? 100
                    let maxCap = desc[kIOPSMaxCapacityKey] as? Int ?? 100
                    let pct = maxCap > 0 ? min(100, max(0, (cur * 100) / maxCap)) : 100
                    let charging = (desc[kIOPSIsChargingKey] as? Bool) ?? false
                    return isOnAc ? .ac(batteryPercent: pct, isCharging: charging) : .battery(batteryPercent: pct)
                }
            }
        }
        return nil
    }

    static func readPowerSourceViaPmset(handle: ManagedProcessHandle? = nil) -> PowerSourceState? {
        let res = ShellRunner.runManaged("/usr/bin/pmset", arguments: ["-g", "batt"], timeout: 5.0, handle: handle)
        return parsePmsetBatt(res)
    }

    static func parsePmsetBatt(_ result: ManagedProcessResult) -> PowerSourceState? {
        guard result.succeeded else { return nil }
        let out = result.stdout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !out.isEmpty else { return nil }

        let hasAc = out.contains("AC Power")
        let hasBatt = out.contains("Battery Power")
        guard hasAc != hasBatt else { return nil }

        guard let range = out.range(of: #"-?\d+%"#, options: .regularExpression),
              let pct = Int(out[range].dropLast()),
              (0...100).contains(pct) else {
            return nil
        }

        if hasAc {
            let isCharging = out.contains("charging;") && !out.contains("discharging;") && !out.contains("not charging;")
            return .ac(batteryPercent: pct, isCharging: isCharging)
        }
        return .battery(batteryPercent: pct)
    }
}
