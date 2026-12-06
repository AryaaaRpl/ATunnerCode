import SwiftUI

struct SettingsTabView: View {
    @ObservedObject var telemetry: TelemetryManager
    @ObservedObject var settingsStore = AppSettingsStore.shared
    @State private var launchAtLogin: Bool = StartupManager.isEnabled

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                PitwallCard {
                    VStack(alignment: .leading, spacing: 10) {
                        HStack {
                            VStack(alignment: .leading, spacing: 4) {
                                Text("Auto-Run on Startup (Launch at Login)")
                                    .font(.headline)
                                    .foregroundColor(ModernTheme.textPrimary)
                                Text("Jalankan ATunnerCode secara otomatis setiap kali Mac dinyalakan atau login.")
                                    .font(.caption)
                                    .foregroundColor(ModernTheme.textSecondary)
                            }
                            Spacer()
                            Toggle("", isOn: $launchAtLogin)
                                .labelsHidden()
                                .toggleStyle(.switch)
                                .onChange(of: launchAtLogin) { newValue in
                                    let res = StartupManager.setEnabled(newValue)
                                    telemetry.statusBanner = res.message
                                    if !res.success {
                                        launchAtLogin = StartupManager.isEnabled
                                    }
                                }
                        }

                        Divider().overlay(ModernTheme.borderSubtle)

                        Text("Status: \(launchAtLogin ? "Aktif (LaunchAgent)" : "Nonaktif")")
                            .font(.caption.weight(.semibold))
                            .foregroundColor(launchAtLogin ? ModernTheme.accentGreen : ModernTheme.textMuted)
                        Text("Lokasi Plist: \(StartupManager.plistURL.path)")
                            .font(.system(.caption2, design: .monospaced))
                            .foregroundColor(ModernTheme.textMuted)
                            .lineLimit(1)
                            .truncationMode(.middle)
                    }
                }

                PitwallCard {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Notifikasi & Audio")
                            .font(.headline)
                            .foregroundColor(ModernTheme.textPrimary)

                        Toggle("Putar suara notifikasi custom (notify.mp3)", isOn: $settingsStore.settings.soundEnabled)
                            .font(.subheadline)
                            .foregroundColor(ModernTheme.textPrimary)
                            .onChange(of: settingsStore.settings.soundEnabled) { _ in settingsStore.save() }

                        Toggle("Aktifkan Smart Battery Care Alert", isOn: $settingsStore.settings.smartBatteryAlertEnabled)
                            .font(.subheadline)
                            .foregroundColor(ModernTheme.textPrimary)
                            .onChange(of: settingsStore.settings.smartBatteryAlertEnabled) { _ in settingsStore.save() }

                        HStack(spacing: 24) {
                            Stepper("Batas Cas Atas: \(settingsStore.settings.batteryHighAlertPercent)%",
                                    value: $settingsStore.settings.batteryHighAlertPercent, in: 70...100, step: 5)
                                .onChange(of: settingsStore.settings.batteryHighAlertPercent) { _ in settingsStore.save() }
                            Stepper("Batas Baterai Bawah: \(settingsStore.settings.batteryLowAlertPercent)%",
                                    value: $settingsStore.settings.batteryLowAlertPercent, in: 10...50, step: 5)
                                .onChange(of: settingsStore.settings.batteryLowAlertPercent) { _ in settingsStore.save() }
                        }
                        .font(.caption)
                        .foregroundColor(ModernTheme.textSecondary)
                    }
                }

                PitwallCard {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Auto-Clean RAM Background")
                            .font(.headline)
                            .foregroundColor(ModernTheme.textPrimary)

                        Toggle("Aktifkan pembersihan cache RAM otomatis saat ambang tercapai", isOn: $settingsStore.settings.autoCleanEnabled)
                            .font(.subheadline)
                            .foregroundColor(ModernTheme.textPrimary)
                            .onChange(of: settingsStore.settings.autoCleanEnabled) { _ in settingsStore.save() }

                        HStack(spacing: 24) {
                            Stepper("Ambang RAM: \(settingsStore.settings.autoCleanThresholdPercent)%",
                                    value: $settingsStore.settings.autoCleanThresholdPercent, in: 65...95, step: 1)
                                .onChange(of: settingsStore.settings.autoCleanThresholdPercent) { _ in settingsStore.save() }
                            Stepper("Interval: \(settingsStore.settings.autoCleanIntervalMinutes) menit",
                                    value: $settingsStore.settings.autoCleanIntervalMinutes, in: 5...60, step: 5)
                                .onChange(of: settingsStore.settings.autoCleanIntervalMinutes) { _ in settingsStore.save() }
                        }
                        .font(.caption)
                        .foregroundColor(ModernTheme.textSecondary)
                    }
                }
            }
            .padding(20)
        }
        .onAppear {
            launchAtLogin = StartupManager.isEnabled
        }
    }
}
