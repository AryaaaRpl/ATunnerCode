import SwiftUI
import AppKit

@main
struct ATunnerCodeEntry {
    static func main() {
        let args = CommandLine.arguments
        if args.contains("--self-test") {
            let hw = HardwareProfiler.detect()
            let mem = MemoryEngine.getSnapshot()
            let cpuMon = CpuMonitor(baseGhz: hw.baseFreqGhz)
            _ = cpuMon.sample()
            Thread.sleep(forTimeInterval: 0.2)
            let cpu = cpuMon.sample()
            let caps = PowerCapabilities.detect()
            let live = PowerTuner.shared.detectLiveState(isOnAc: cpu.isOnAc)
            let watt = PowerWattMonitor.sample(cpuLoadPercent: cpu.loadPercent, isOnAc: cpu.isOnAc, isCharging: cpu.isCharging)

            print("App: ATunnerCode (macOS Native)")
            print("Device: \(hw.manufacturer) \(hw.modelIdentifier) (\(hw.osVersion))")
            print("CPU: \(hw.cpuName) (\(hw.physicalCores)C/\(hw.logicalProcessors)T) | Est: \(String(format: "%.2f", cpu.estimatedGhz)) GHz (\(String(format: "%.0f", cpu.loadPercent))% load)")
            print("GPU: \(hw.gpuSummary)")
            print("Capabilities: LowPowerMode=\(caps.supportsLowPowerMode) | PowerNap=\(caps.supportsPowerNap) | HardFreqCap=\(caps.supportsCpuFrequencyCap) | XCPM_LPM_Max=\(caps.xcpmLpmMaxGhz.map { String(format: "%.1fGHz", $0) } ?? "n/a")")
            let battText = cpu.batteryPercent.map { "\($0)% (\(cpu.isOnAc ? "AC" : "Battery"))" } ?? "Unknown"
            print("PowerDraw: \(String(format: "%.1f", watt.systemWatts)) W (\(watt.sourceLabel)) | Batt: \(battText)")
            print("Thermal: \(cpu.thermalLabel) (~\(String(format: "%.0f", cpu.estimatedTempC))°C)")
            print("DetectedPowerMode: \(live.detectedModeLabel) (\(live.summaryDetail))")
            print("RAM: \(String(format: "%.2f/%.2f", mem.usedGB, mem.totalGB)) GB (\(mem.loadPercent)%, \(mem.pressureLabel))")
            return
        }

        if args.contains("--clean") {
            let res = MemoryEngine.optimize(useAdminPurge: false)
            print(String(format: "Cleaned in %.0fms, Freed: %.1f MB (%@)", res.durationMs, res.freedMB, res.details))
            return
        }

        ATunnerCodeSwiftUIApp.main()
    }
}

@MainActor
final class ATunnerCodeAppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        if let icon = ModernTheme.loadAppLogoNSImage() {
            NSApp.applicationIconImage = icon
        }

        TelemetryManager.shared.startMonitoring()
    }

    func applicationWillTerminate(_ notification: Notification) {
        TelemetryManager.shared.stopMonitoring()
        PowerWattMonitor.stopLivePkgStream()
        PowerTuner.shared.stopCaffeinate()
    }
}

struct ATunnerCodeSwiftUIApp: App {
    @NSApplicationDelegateAdaptor(ATunnerCodeAppDelegate.self)
    private var appDelegate: ATunnerCodeAppDelegate

    @ObservedObject var telemetry = TelemetryManager.shared

    var body: some Scene {
        WindowGroup("ATunnerCode", id: "main") {
            MainWindowView(telemetry: telemetry)
        }
        .windowStyle(.hiddenTitleBar)

        MenuBarExtra("ATunnerCode", systemImage: "cpu.fill") {
            MenuBarView(telemetry: telemetry)
        }
    }
}