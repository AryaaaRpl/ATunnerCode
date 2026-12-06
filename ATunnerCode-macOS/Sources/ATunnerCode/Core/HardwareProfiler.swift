import Foundation

struct HardwareProfile {
    let manufacturer: String
    let modelIdentifier: String
    let osVersion: String
    let architecture: String
    let cpuName: String
    let physicalCores: Int
    let logicalProcessors: Int
    let totalRamGB: Double
    let gpuSummary: String
    let baseFreqGhz: Double
    let isAppleSilicon: Bool
}

enum HardwareProfiler {
    static func detect(handle: ManagedProcessHandle? = nil) -> HardwareProfile {
        let model = ShellRunner.sysctlString("hw.model") ?? "Mac"
        let cpuBrand = ShellRunner.sysctlString("machdep.cpu.brand_string")
            ?? ShellRunner.sysctlString("hw.chip")
            ?? "Apple / Intel CPU"

        let phys = Int(ShellRunner.sysctlInt32("hw.physicalcpu") ?? Int32(ProcessInfo.processInfo.processorCount))
        let logical = Int(ShellRunner.sysctlInt32("hw.logicalcpu") ?? Int32(ProcessInfo.processInfo.processorCount))
        let memBytes = ShellRunner.sysctlInt64("hw.memsize") ?? Int64(ProcessInfo.processInfo.physicalMemory)
        let totalRamGB = Double(memBytes) / (1024.0 * 1024.0 * 1024.0)

        #if arch(arm64)
        let arch = "arm64 (Apple Silicon)"
        let isAS = true
        #else
        let arch = "x86_64 (Intel)"
        let isAS = false
        #endif

        let os = ProcessInfo.processInfo.operatingSystemVersion
        let osStr = "macOS \(os.majorVersion).\(os.minorVersion).\(os.patchVersion)"

        var gpu = "Integrated GPU"
        let spDisp = ShellRunner.runManaged("/usr/sbin/system_profiler", arguments: ["SPDisplaysDataType"], timeout: 15.0, handle: handle)
        if spDisp.exitCode == 0 && !spDisp.stdout.isEmpty {
            let lines = spDisp.stdout.components(separatedBy: .newlines)
            let models = lines.compactMap { line -> String? in
                let trimmed = line.trimmingCharacters(in: .whitespaces)
                if trimmed.hasPrefix("Chipset Model:") {
                    return trimmed.replacingOccurrences(of: "Chipset Model:", with: "").trimmingCharacters(in: .whitespaces)
                }
                return nil
            }
            if !models.isEmpty {
                gpu = models.joined(separator: " + ")
            }
        }

        var baseGhz = 2.0
        if let freqHz = ShellRunner.sysctlInt64("hw.cpufrequency"), freqHz > 0 {
            baseGhz = Double(freqHz) / 1_000_000_000.0
        } else if let atRange = cpuBrand.range(of: "@") {
            let after = cpuBrand[atRange.upperBound...].trimmingCharacters(in: .whitespaces)
            let numStr = after.replacingOccurrences(of: "GHz", with: "").trimmingCharacters(in: .whitespaces)
            if let parsed = Double(numStr) {
                baseGhz = parsed
            }
        }

        return HardwareProfile(
            manufacturer: "Apple",
            modelIdentifier: model,
            osVersion: osStr,
            architecture: arch,
            cpuName: cpuBrand,
            physicalCores: max(1, phys),
            logicalProcessors: max(1, logical),
            totalRamGB: totalRamGB,
            gpuSummary: gpu,
            baseFreqGhz: baseGhz,
            isAppleSilicon: isAS
        )
    }
}
