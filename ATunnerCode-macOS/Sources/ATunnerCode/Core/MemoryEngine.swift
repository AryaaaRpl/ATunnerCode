import Foundation
import Darwin

struct MemorySnapshot: Equatable {
    let totalGB: Double
    let usedGB: Double
    let freeGB: Double
    let activeGB: Double
    let wiredGB: Double
    let compressedGB: Double
    let inactiveGB: Double
    let loadPercent: Int
    let pressureLabel: String
}

struct MemoryOptimizeResult {
    let success: Bool
    let freedMB: Double
    let durationMs: Double
    let details: String
}

enum MemoryEngine {
    static func getSnapshot() -> MemorySnapshot {
        let totalBytes = Double(ProcessInfo.processInfo.physicalMemory)
        let totalGB = totalBytes / (1024.0 * 1024.0 * 1024.0)

        var stats = vm_statistics64()
        var count = mach_msg_type_number_t(MemoryLayout<vm_statistics64>.size / MemoryLayout<integer_t>.size)
        let hostPort = mach_host_self()
        let result = withUnsafeMutablePointer(to: &stats) {
            $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                host_statistics64(hostPort, HOST_VM_INFO64, $0, &count)
            }
        }

        let pageSize = Double(vm_kernel_page_size)
        guard result == KERN_SUCCESS else {
            return MemorySnapshot(
                totalGB: totalGB,
                usedGB: totalGB * 0.5,
                freeGB: totalGB * 0.5,
                activeGB: 0,
                wiredGB: 0,
                compressedGB: 0,
                inactiveGB: 0,
                loadPercent: 50,
                pressureLabel: "Normal"
            )
        }

        let active = Double(stats.active_count) * pageSize
        let wired = Double(stats.wire_count) * pageSize
        let compressed = Double(stats.compressor_page_count) * pageSize
        let inactive = Double(stats.inactive_count) * pageSize
        let free = Double(stats.free_count) * pageSize

        let usedBytes = active + wired + compressed
        let gbDiv = 1024.0 * 1024.0 * 1024.0
        let usedGB = min(totalGB, usedBytes / gbDiv)
        let freeGB = max(0, totalGB - usedGB)
        let loadPct = totalGB > 0 ? min(100, max(0, Int((usedGB / totalGB) * 100.0))) : 0

        let pressure: String
        if loadPct >= 88 {
            pressure = "High Pressure"
        } else if loadPct >= 72 {
            pressure = "Moderate"
        } else {
            pressure = "Nominal"
        }

        return MemorySnapshot(
            totalGB: totalGB,
            usedGB: usedGB,
            freeGB: freeGB,
            activeGB: active / gbDiv,
            wiredGB: wired / gbDiv,
            compressedGB: compressed / gbDiv,
            inactiveGB: inactive / gbDiv,
            loadPercent: loadPct,
            pressureLabel: pressure
        )
    }

    static func optimize(useAdminPurge: Bool) -> MemoryOptimizeResult {
        let start = Date()
        let before = getSnapshot()

        if useAdminPurge {
            let res = ShellRunner.runAdminShell("/usr/sbin/purge")
            let after = getSnapshot()
            let freedMB = max(0, (before.usedGB - after.usedGB) * 1024.0)
            let ms = Date().timeIntervalSince(start) * 1000.0
            if res.success {
                return MemoryOptimizeResult(
                    success: true,
                    freedMB: freedMB,
                    durationMs: ms,
                    details: "Kernel disk & inactive cache purged via /usr/sbin/purge"
                )
            } else {
                return MemoryOptimizeResult(
                    success: false,
                    freedMB: 0,
                    durationMs: ms,
                    details: res.output.isEmpty ? "Admin purge dibatalkan atau gagal" : res.output
                )
            }
        } else {
            // Non-root CLI/user-space fallback: trim process URLCache & autoreleasepools
            URLCache.shared.removeAllCachedResponses()
            let after = getSnapshot()
            let freedMB = max(0, (before.usedGB - after.usedGB) * 1024.0)
            let ms = Date().timeIntervalSince(start) * 1000.0
            return MemoryOptimizeResult(
                success: true,
                freedMB: freedMB,
                durationMs: ms,
                details: "App cache dibersihkan (jalankan Purge Disk Cache dengan izin Admin untuk bersih kernel macOS)"
            )
        }
    }
}
