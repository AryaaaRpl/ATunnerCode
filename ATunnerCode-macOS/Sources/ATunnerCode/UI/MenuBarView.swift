import SwiftUI

struct MenuBarView: View {
    @ObservedObject var telemetry: TelemetryManager
    @Environment(\.openWindow) private var openWindow
    @State private var launchAtLogin: Bool = StartupManager.isEnabled

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                AppLogoView(size: 20)
                Text("ATunnerCode")
                    .font(.headline)
                Spacer()
                Text(telemetry.powerState.lowPowerMode ? "Low Power" : "Balanced")
                    .font(.caption2.weight(.bold))
                    .foregroundColor(.blue)
            }

            Divider()

            HStack {
                Text("CPU Load:")
                Spacer()
                Text(String(format: "%.0f%% (~%.2f GHz)", telemetry.cpuSample.loadPercent, telemetry.cpuSample.estimatedGhz))
                    .monospacedDigit()
            }
            .font(.caption)

            HStack {
                Text("RAM Used:")
                Spacer()
                Text(String(format: "%.1f / %.0f GB (%d%%)", telemetry.memory.usedGB, telemetry.memory.totalGB, telemetry.memory.loadPercent))
                    .monospacedDigit()
            }
            .font(.caption)

            HStack {
                Text("Thermal:")
                Spacer()
                Text(String(format: "%.0f°C (%@)", telemetry.cpuSample.estimatedTempC, telemetry.cpuSample.thermalLabel))
            }
            .font(.caption)

            HStack {
                Text("Power Draw:")
                Spacer()
                Text(String(format: "%.1f W (%@)", telemetry.powerWatt.systemWatts, {
                    switch telemetry.cpuSample.powerSource {
                    case .ac: return "AC"
                    case .battery: return "Batt"
                    case .unknown: return "Unknown"
                    }
                }()))
                    .monospacedDigit()
            }
            .font(.caption)

            HStack {
                Text("Battery:")
                Spacer()
                Text({
                    switch telemetry.cpuSample.powerSource {
                    case .ac(let pct, _): return "\(pct)% • AC"
                    case .battery(let pct): return "\(pct)% • Battery"
                    case .unknown: return "Unavailable"
                    }
                }())
            }
            .font(.caption)

            Divider()

            Button("Ultra Efficient — Sequoia (AC & Baterai)") {
                telemetry.applyUltraPowerSave()
            }
            .disabled(telemetry.arePowerControlsDisabled)

            Button("Purge RAM & Cache (Admin)") {
                telemetry.cleanMemory(useAdminPurge: true)
            }

            Toggle("Auto-Run on Startup", isOn: $launchAtLogin)
                .font(.caption)
                .onChange(of: launchAtLogin) { newValue in
                    let res = StartupManager.setEnabled(newValue)
                    telemetry.statusBanner = res.message
                    if !res.success {
                        launchAtLogin = StartupManager.isEnabled
                    }
                }

            Button("Buka Dashboard Utama") {
                NSApp.activate(ignoringOtherApps: true)
                openWindow(id: "main")
            }

            Button("Keluar") {
                PowerTuner.shared.stopCaffeinate()
                NSApplication.shared.terminate(nil)
            }
        }
        .padding(12)
        .frame(width: 260)
    }
}
