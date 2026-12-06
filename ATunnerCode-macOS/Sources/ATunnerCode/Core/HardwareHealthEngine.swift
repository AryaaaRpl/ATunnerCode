import Foundation

struct HardwareHealthReport {
    let healthScore: Int
    let batteryHealthPercent: Int
    let batteryCycleCount: Int
    let batteryCondition: String
    let thermalDiagnostic: String
    let thermalAdvice: String
    let diskFreeGB: Double
    let diskTotalGB: Double
    let userCacheSizeMB: Double
}

enum HardwareHealthEngine {
    static func runAudit(thermalState: ProcessInfo.ThermalState, handle: ManagedProcessHandle? = nil) -> HardwareHealthReport {
        let batt = readBatteryHealth(handle: handle)
        let disk = readDiskSpace()
        let cacheMB = calculateUserCacheSizeMB()

        var score = 100
        if batt.healthPercent < 80 { score -= 15 }
        else if batt.healthPercent < 90 { score -= 5 }

        if batt.cycleCount > 800 { score -= 10 }
        else if batt.cycleCount > 500 { score -= 5 }

        let thermalDiag: String
        let thermalAdvice: String
        switch thermalState {
        case .nominal:
            thermalDiag = "OPTIMAL"
            thermalAdvice = "Pendinginan bekerja baik. Tidak ada indikasi thermal throttling."
        case .fair:
            score -= 8
            thermalDiag = "HANGAT"
            thermalAdvice = "Suhu mulai hangat. Pastikan ventilasi udara MacBook tidak tertutup."
        case .serious, .critical:
            score -= 22
            thermalDiag = "DISARANKAN BERSIH DEBU / SERVIS"
            thermalAdvice = "Thermal state \(thermalState == .critical ? "Critical" : "Serious"). Bersihkan debu kipas atau periksa aplikasi berat."
        @unknown default:
            thermalDiag = "OPTIMAL"
            thermalAdvice = "Kondisi termal normal."
        }

        if disk.freeGB < 15 {
            score -= 12
        } else if disk.freeGB < 30 {
            score -= 5
        }

        return HardwareHealthReport(
            healthScore: max(0, min(100, score)),
            batteryHealthPercent: batt.healthPercent,
            batteryCycleCount: batt.cycleCount,
            batteryCondition: batt.condition,
            thermalDiagnostic: thermalDiag,
            thermalAdvice: thermalAdvice,
            diskFreeGB: disk.freeGB,
            diskTotalGB: disk.totalGB,
            userCacheSizeMB: cacheMB
        )
    }

    private static func readBatteryHealth(handle: ManagedProcessHandle? = nil) -> (healthPercent: Int, cycleCount: Int, condition: String) {
        let res = ShellRunner.runManaged("/usr/sbin/system_profiler", arguments: ["SPPowerDataType"], timeout: 15.0, handle: handle)
        var cycle = 0
        var maxCapPct = 100
        var condition = "Normal"

        for rawLine in res.stdout.components(separatedBy: .newlines) {
            let line = rawLine.trimmingCharacters(in: .whitespaces)
            if line.hasPrefix("Cycle Count:") {
                let val = line.replacingOccurrences(of: "Cycle Count:", with: "").trimmingCharacters(in: .whitespaces)
                cycle = Int(val) ?? 0
            } else if line.hasPrefix("Maximum Capacity:") {
                let val = line.replacingOccurrences(of: "Maximum Capacity:", with: "")
                    .replacingOccurrences(of: "%", with: "")
                    .trimmingCharacters(in: .whitespaces)
                maxCapPct = Int(val) ?? 100
            } else if line.hasPrefix("Condition:") {
                condition = line.replacingOccurrences(of: "Condition:", with: "").trimmingCharacters(in: .whitespaces)
            }
        }
        return (maxCapPct, cycle, condition)
    }

    private static func readDiskSpace() -> (freeGB: Double, totalGB: Double) {
        let url = URL(fileURLWithPath: "/")
        if let values = try? url.resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey, .volumeTotalCapacityKey]),
           let free = values.volumeAvailableCapacityForImportantUsage,
           let total = values.volumeTotalCapacity {
            let gb = 1024.0 * 1024.0 * 1024.0
            return (Double(free) / gb, Double(total) / gb)
        }
        return (0, 0)
    }

    static func calculateUserCacheSizeMB() -> Double {
        let cacheURL = FileManager.default.homeDirectoryForCurrentUser.appendingPathComponent("Library/Caches")
        guard let enumerator = FileManager.default.enumerator(
            at: cacheURL,
            includingPropertiesForKeys: [.fileSizeKey, .isRegularFileKey],
            options: [.skipsHiddenFiles]
        ) else { return 0 }

        var totalBytes: Int64 = 0
        var count = 0
        for case let fileURL as URL in enumerator {
            count += 1
            if count > 4000 { break } // Keep audit fast & lightweight
            if let vals = try? fileURL.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey]),
               vals.isRegularFile == true,
               let size = vals.fileSize {
                totalBytes += Int64(size)
            }
        }
        return Double(totalBytes) / (1024.0 * 1024.0)
    }

    static func cleanSafeTempCaches() -> (removedFiles: Int, freedMB: Double) {
        let tmpDir = FileManager.default.temporaryDirectory
        var removed = 0
        var freedBytes: Int64 = 0

        if let items = try? FileManager.default.contentsOfDirectory(at: tmpDir, includingPropertiesForKeys: [.fileSizeKey]) {
            for item in items {
                if let size = (try? item.resourceValues(forKeys: [.fileSizeKey]))?.fileSize {
                    freedBytes += Int64(size)
                }
                if (try? FileManager.default.removeItem(at: item)) != nil {
                    removed += 1
                }
            }
        }
        return (removed, Double(freedBytes) / (1024.0 * 1024.0))
    }
}
