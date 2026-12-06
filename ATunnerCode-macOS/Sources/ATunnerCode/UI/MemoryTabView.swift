import SwiftUI

struct MemoryTabView: View {
    @ObservedObject var telemetry: TelemetryManager
    @ObservedObject var settingsStore = AppSettingsStore.shared

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                PitwallCard {
                    VStack(alignment: .leading, spacing: 12) {
                        HStack {
                            VStack(alignment: .leading, spacing: 4) {
                                Text("macOS Mach VM Memory Breakdown")
                                    .font(.headline)
                                    .foregroundColor(ModernTheme.textPrimary)
                                Text("Dipakai \(String(format: "%.2f", telemetry.memory.usedGB)) GB dari \(String(format: "%.2f", telemetry.memory.totalGB)) GB (\(telemetry.memory.loadPercent)%)")
                                    .font(.caption)
                                    .foregroundColor(ModernTheme.textSecondary)
                            }
                            Spacer()
                            Text(telemetry.memory.pressureLabel.uppercased())
                                .font(.caption.weight(.bold))
                                .padding(.horizontal, 10)
                                .padding(.vertical, 4)
                                .background(ModernTheme.accentVolt.opacity(0.18))
                                .foregroundColor(ModernTheme.accentBlue)
                                .cornerRadius(6)
                        }

                        ProgressView(value: Double(telemetry.memory.loadPercent), total: 100.0)
                            .tint(telemetry.memory.loadPercent >= 85 ? ModernTheme.accentRed : ModernTheme.accentVolt)

                        LazyVGrid(columns: [
                            GridItem(.flexible()),
                            GridItem(.flexible()),
                            GridItem(.flexible()),
                            GridItem(.flexible())
                        ], spacing: 10) {
                            memStat("Active", telemetry.memory.activeGB, ModernTheme.accentVolt)
                            memStat("Wired", telemetry.memory.wiredGB, ModernTheme.accentAmber)
                            memStat("Compressed", telemetry.memory.compressedGB, ModernTheme.accentRed)
                            memStat("Free + Inactive", telemetry.memory.freeGB, ModernTheme.accentGreen)
                        }

                        HStack(spacing: 12) {
                            Button {
                                telemetry.cleanMemory(useAdminPurge: true)
                            } label: {
                                Label("Purge Disk & Inactive Cache (Admin)", systemImage: "sparkles")
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(ModernTheme.accentVolt)

                            Button {
                                telemetry.cleanMemory(useAdminPurge: false)
                            } label: {
                                Label("Bersihkan App Cache (Tanpa Root)", systemImage: "trash")
                            }
                            .buttonStyle(.bordered)
                        }
                    }
                }

                PitwallCard {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Auto-Clean Background")
                            .font(.headline)
                            .foregroundColor(ModernTheme.textPrimary)
                        Toggle("Aktifkan Auto-Clean otomatis saat penggunaan RAM tinggi", isOn: $settingsStore.settings.autoCleanEnabled)
                            .onChange(of: settingsStore.settings.autoCleanEnabled) { _ in settingsStore.save() }

                        HStack(spacing: 24) {
                            Stepper("Ambang RAM: \(settingsStore.settings.autoCleanThresholdPercent)%", value: $settingsStore.settings.autoCleanThresholdPercent, in: 65...95, step: 1)
                                .onChange(of: settingsStore.settings.autoCleanThresholdPercent) { _ in settingsStore.save() }
                            Stepper("Interval: \(settingsStore.settings.autoCleanIntervalMinutes) menit", value: $settingsStore.settings.autoCleanIntervalMinutes, in: 5...60, step: 5)
                                .onChange(of: settingsStore.settings.autoCleanIntervalMinutes) { _ in settingsStore.save() }
                        }
                        .font(.caption)
                        .foregroundColor(ModernTheme.textSecondary)

                        Toggle("Putar suara notifikasi (notify.mp3)", isOn: $settingsStore.settings.soundEnabled)
                            .onChange(of: settingsStore.settings.soundEnabled) { _ in settingsStore.save() }
                    }
                }
            }
            .padding(20)
        }
    }

    private func memStat(_ title: String, _ gb: Double, _ color: Color) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(title)
                .font(.caption)
                .foregroundColor(ModernTheme.textMuted)
            Text(String(format: "%.2f GB", gb))
                .font(.system(.title3, design: .monospaced).weight(.bold))
                .foregroundColor(color)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(10)
        .background(ModernTheme.bgInput)
        .cornerRadius(8)
    }
}
