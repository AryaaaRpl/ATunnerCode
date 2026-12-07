import SwiftUI
import AppKit

struct DashboardTabView: View {
    @ObservedObject var telemetry: TelemetryManager

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                if let update = telemetry.availableUpdate {
                    HStack {
                        Image(systemName: "arrow.down.circle.fill")
                            .foregroundColor(ModernTheme.accentBlue)
                        Text("Rilis baru tersedia: \(update.tagName)")
                            .font(.subheadline.weight(.semibold))
                            .foregroundColor(ModernTheme.textPrimary)
                        Spacer()
                        if let url = URL(string: update.htmlUrl) {
                            Link("Download", destination: url)
                                .font(.caption.weight(.bold))
                                .foregroundColor(ModernTheme.accentVolt)
                        }
                    }
                    .padding(12)
                    .background(ModernTheme.bgCardElevated)
                    .cornerRadius(10)
                    .overlay(RoundedRectangle(cornerRadius: 10).stroke(ModernTheme.accentVolt.opacity(0.5), lineWidth: 1))
                }

                // Top KPI Strip
                LazyVGrid(columns: [
                    GridItem(.flexible(), spacing: 12),
                    GridItem(.flexible(), spacing: 12),
                    GridItem(.flexible(), spacing: 12),
                    GridItem(.flexible(), spacing: 12),
                    GridItem(.flexible(), spacing: 12)
                ], spacing: 12) {
                    kpiCard(
                        title: "CPU LOAD",
                        value: String(format: "%.0f%%", telemetry.cpuSample.loadPercent),
                        sub: String(format: "~%.2f GHz • %dC/%dT", telemetry.cpuSample.estimatedGhz, telemetry.hardware.physicalCores, telemetry.hardware.logicalProcessors),
                        color: ModernTheme.accentVolt
                    )
                    kpiCard(
                        title: "POWER DRAW",
                        value: String(format: "%.1f W", telemetry.powerWatt.systemWatts),
                        sub: telemetry.powerWatt.sourceLabel,
                        color: ModernTheme.accentAmber
                    )
                    kpiCard(
                        title: "MEMORY",
                        value: String(format: "%.1f / %.0f GB", telemetry.memory.usedGB, telemetry.memory.totalGB),
                        sub: "\(telemetry.memory.loadPercent)% • \(telemetry.memory.pressureLabel)",
                        color: telemetry.memory.loadPercent >= 85 ? ModernTheme.accentRed : ModernTheme.accentGreen
                    )
                    kpiCard(
                        title: "THERMAL",
                        value: String(format: "%.0f°C", telemetry.cpuSample.estimatedTempC),
                        sub: telemetry.cpuSample.thermalLabel,
                        color: telemetry.cpuSample.thermalState == .nominal ? ModernTheme.accentGreen : ModernTheme.accentAmber
                    )
                    kpiCard(
                        title: "BATTERY",
                        value: telemetry.cpuSample.batteryPercent.map { "\($0)%" } ?? "N/A",
                        sub: {
                            switch telemetry.cpuSample.powerSource {
                            case .ac(_, let charging): return charging ? "AC Power (Charging)" : "AC Power"
                            case .battery: return "Battery"
                            case .unknown: return "Power Source Unknown"
                            }
                        }(),
                        color: ModernTheme.accentBlue
                    )
                }

                // Oscilloscopes
                DashboardOscilloscopesSection(
                    history: telemetry.historyStore,
                    cpuLoadPercent: telemetry.cpuSample.loadPercent,
                    systemWatts: telemetry.powerWatt.systemWatts,
                    estimatedTempC: telemetry.cpuSample.estimatedTempC,
                    thermalLabel: telemetry.cpuSample.thermalLabel
                )

                // Hardware Summary & Quick Actions
                HStack(alignment: .top, spacing: 14) {
                    PitwallCard {
                        VStack(alignment: .leading, spacing: 8) {
                            Text("Profil Perangkat")
                                .font(.headline)
                                .foregroundColor(ModernTheme.textPrimary)
                            infoRow("Model", telemetry.hardware.modelIdentifier)
                            infoRow("OS", telemetry.hardware.osVersion)
                            infoRow("CPU", telemetry.hardware.cpuName)
                            infoRow("Arsitektur", telemetry.hardware.architecture)
                            infoRow("GPU", telemetry.hardware.gpuSummary)
                            infoRow("Mode Aktif", telemetry.powerState.detectedModeLabel)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }

                    PitwallCard {
                        VStack(alignment: .leading, spacing: 12) {
                            Text("Aksi Cepat (1-Klik)")
                                .font(.headline)
                                .foregroundColor(ModernTheme.textPrimary)

                            Button {
                                telemetry.cleanMemory(useAdminPurge: true)
                            } label: {
                                Label("Bersihkan RAM & Disk Cache (Purge)", systemImage: "memorychip")
                                    .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(ModernTheme.accentVolt)

                            Button {
                                telemetry.applyUltraPowerSave()
                            } label: {
                                Label("Ultra Efficient — Sequoia (AC & Baterai)", systemImage: "leaf.fill")
                                    .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(ModernTheme.accentGreen)
                            .disabled(telemetry.arePowerControlsDisabled)

                            Button {
                                if let sweet = AppSettingsStore.shared.settings.presets.first(where: { $0.id == "sweet" }) {
                                    telemetry.applyPreset(sweet)
                                }
                            } label: {
                                Label("Balanced (Harian Seimbang)", systemImage: "bolt.shield")
                                    .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.bordered)
                            .disabled(telemetry.arePowerControlsDisabled)

                            Button {
                                telemetry.refreshHealthAudit()
                            } label: {
                                Label("Jalankan Audit Kesehatan", systemImage: "stethoscope")
                                    .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.bordered)

                            Button {
                                telemetry.toggleLivePkgPower()
                            } label: {
                                Label(
                                    telemetry.isLivePkgActive ? "Stop Live PKG Power (ThrottleStop Mode)" : "Start Live PKG Power (powermetrics)",
                                    systemImage: telemetry.isLivePkgActive ? "stop.circle.fill" : "bolt.circle.fill"
                                )
                                .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(telemetry.isLivePkgActive ? ModernTheme.accentRed : ModernTheme.accentAmber)

                            Button {
                                telemetry.measurePkgPowerOnce()
                            } label: {
                                Label("Ukur CPU PKG Sekali (1-Snap)", systemImage: "bolt.circle")
                                    .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.bordered)

                            if !telemetry.pkgPowerSummary.isEmpty {
                                Text(telemetry.pkgPowerSummary)
                                    .font(.system(.caption2, design: .monospaced))
                                    .foregroundColor(ModernTheme.accentAmber)
                            }

                            if telemetry.powerWatt.voltageVolts > 0 {
                                Text(String(format: "Bus: %.2fV • Arus: %.2fA • Charger: %dW",
                                            telemetry.powerWatt.voltageVolts,
                                            telemetry.powerWatt.amperageAmps,
                                            telemetry.powerWatt.adapterRatedWatts))
                                    .font(.system(.caption2, design: .monospaced))
                                    .foregroundColor(ModernTheme.textSecondary)
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            .padding(20)
        }
    }

    private func kpiCard(title: String, value: String, sub: String, color: Color) -> some View {
        PitwallCard {
            VStack(alignment: .leading, spacing: 6) {
                Text(title)
                    .font(.caption.weight(.bold))
                    .foregroundColor(ModernTheme.textMuted)
                Text(value)
                    .font(.system(size: 22, weight: .bold, design: .rounded))
                    .monospacedDigit()
                    .foregroundColor(color)
                Text(sub)
                    .font(.caption)
                    .foregroundColor(ModernTheme.textSecondary)
                    .lineLimit(1)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func infoRow(_ label: String, _ value: String) -> some View {
        HStack {
            Text(label)
                .font(.caption)
                .foregroundColor(ModernTheme.textMuted)
                .frame(width: 82, alignment: .leading)
            Text(value)
                .font(.caption.weight(.medium))
                .foregroundColor(ModernTheme.textPrimary)
                .lineLimit(1)
        }
    }
}

private struct DashboardOscilloscopesSection: View {
    @ObservedObject var history: TelemetryHistoryStore
    let cpuLoadPercent: Double
    let systemWatts: Double
    let estimatedTempC: Double
    let thermalLabel: String
    @State private var consumerToken: UUID?

    var body: some View {
        HStack(spacing: 14) {
            PitwallCard {
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Text("CPU Load Oscilloscope")
                            .font(.headline)
                            .foregroundColor(ModernTheme.textPrimary)
                        Spacer()
                        Text(String(format: "%.1f%%", cpuLoadPercent))
                            .font(.system(.subheadline, design: .monospaced).weight(.bold))
                            .foregroundColor(ModernTheme.accentVolt)
                    }
                    OscilloscopeChart(values: history.cpuHistory, maxValue: 100, lineColor: ModernTheme.accentVolt, unit: "%")
                        .frame(height: 140)
                }
            }

            PitwallCard {
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Text("Power Draw (Watts)")
                            .font(.headline)
                            .foregroundColor(ModernTheme.textPrimary)
                        Spacer()
                        Text(String(format: "%.1f W", systemWatts))
                            .font(.system(.subheadline, design: .monospaced).weight(.bold))
                            .foregroundColor(ModernTheme.accentAmber)
                    }
                    OscilloscopeChart(values: history.wattHistory, maxValue: 65, lineColor: ModernTheme.accentAmber, unit: "W")
                        .frame(height: 140)
                }
            }

            PitwallCard {
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Text("Thermal Trend")
                            .font(.headline)
                            .foregroundColor(ModernTheme.textPrimary)
                        Spacer()
                        Text(String(format: "%.0f°C (%@)", estimatedTempC, thermalLabel))
                            .font(.system(.subheadline, design: .monospaced).weight(.bold))
                            .foregroundColor(ModernTheme.accentGreen)
                    }
                    OscilloscopeChart(values: history.tempHistory, maxValue: 105, lineColor: ModernTheme.accentGreen, unit: "°C")
                        .frame(height: 140)
                }
            }
        }
        .background(
            WindowVisibilityObserver { visible in
                if let token = consumerToken {
                    history.setConsumer(token, visible: visible)
                }
            }
            .frame(width: 0, height: 0)
        )
        .onAppear {
            if consumerToken == nil {
                consumerToken = history.acquireConsumer(initiallyVisible: true)
            }
        }
        .onDisappear {
            if let token = consumerToken {
                consumerToken = nil
                history.releaseConsumer(token)
            }
        }
    }
}

private struct WindowVisibilityObserver: NSViewRepresentable {
    let onVisibilityChange: (Bool) -> Void

    final class Coordinator {
        var tokens: [NSObjectProtocol] = []
        weak var observedWindow: NSWindow?
        var onVisibilityChange: (Bool) -> Void

        init(onVisibilityChange: @escaping (Bool) -> Void) {
            self.onVisibilityChange = onVisibilityChange
        }

        func attach(to window: NSWindow?) {
            guard observedWindow !== window else {
                evaluate()
                return
            }
            detach()
            guard let window = window else {
                onVisibilityChange(false)
                return
            }
            observedWindow = window
            let names: [Notification.Name] = [
                NSWindow.didChangeOcclusionStateNotification,
                NSWindow.didMiniaturizeNotification,
                NSWindow.didDeminiaturizeNotification,
                NSWindow.willCloseNotification
            ]
            for name in names {
                let token = NotificationCenter.default.addObserver(
                    forName: name,
                    object: window,
                    queue: .main
                ) { [weak self] notif in
                    guard let self = self else { return }
                    if notif.name == NSWindow.willCloseNotification {
                        self.onVisibilityChange(false)
                    } else {
                        self.evaluate()
                    }
                }
                tokens.append(token)
            }
            evaluate()
        }

        func evaluate() {
            guard let w = observedWindow else {
                onVisibilityChange(false)
                return
            }
            let visible = w.isVisible && w.occlusionState.contains(.visible) && !w.isMiniaturized
            onVisibilityChange(visible)
        }

        func detach() {
            for t in tokens {
                NotificationCenter.default.removeObserver(t)
            }
            tokens.removeAll()
            observedWindow = nil
        }

        deinit {
            detach()
        }
    }

    func makeCoordinator() -> Coordinator {
        Coordinator(onVisibilityChange: onVisibilityChange)
    }

    func makeNSView(context: Context) -> NSView {
        let view = NSView(frame: .zero)
        DispatchQueue.main.async {
            context.coordinator.attach(to: view.window)
        }
        return view
    }

    func updateNSView(_ nsView: NSView, context: Context) {
        context.coordinator.onVisibilityChange = onVisibilityChange
        DispatchQueue.main.async {
            context.coordinator.attach(to: nsView.window)
        }
    }

    static func dismantleNSView(_ nsView: NSView, coordinator: Coordinator) {
        coordinator.detach()
    }
}
