import SwiftUI

struct TuningTabView: View {
    @ObservedObject var telemetry: TelemetryManager
    @ObservedObject var settingsStore = AppSettingsStore.shared

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                PitwallCard {
                    HStack {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("Status Daya macOS Saat Ini")
                                .font(.headline)
                                .foregroundColor(ModernTheme.textPrimary)
                            Text(telemetry.powerState.summaryDetail)
                                .font(.caption)
                                .foregroundColor(ModernTheme.textSecondary)
                        }
                        Spacer()
                        Button("Pulihkan Sebelumnya / Default") {
                            telemetry.restorePowerSettings()
                        }
                        .buttonStyle(.bordered)
                        .disabled(telemetry.arePowerControlsDisabled)
                    }
                }

                PitwallCard {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("Deteksi Kemampuan Hardware (macOS Sequoia)")
                            .font(.headline)
                            .foregroundColor(ModernTheme.textPrimary)
                        HStack(spacing: 16) {
                            capBadge("Low Power Mode", telemetry.capabilities.supportsLowPowerMode)
                            capBadge("Power Nap", telemetry.capabilities.supportsPowerNap)
                            capBadge("TCP/Prox Wake", telemetry.capabilities.supportsTcpKeepAlive)
                            capBadge("Hard MHz Cap", telemetry.capabilities.supportsCpuFrequencyCap)
                        }
                        if let lpmMax = telemetry.capabilities.xcpmLpmMaxGhz, let minGhz = telemetry.capabilities.xcpmMinGhz {
                            Text(String(format: "XCPM Kernel Ceiling: LPM Max %.1f GHz • Min Floor %.1f GHz • Hard 1.90 GHz cap tidak diekspos oleh XNU/XCPM.", lpmMax, minGhz))
                                .font(.caption)
                                .foregroundColor(ModernTheme.textSecondary)
                        }
                    }
                }

                LazyVGrid(columns: [GridItem(.flexible(), spacing: 12), GridItem(.flexible(), spacing: 12)], spacing: 12) {
                    ForEach($settingsStore.settings.presets) { $preset in
                        let isActive = settingsStore.settings.activePresetId == preset.id
                        PitwallCard {
                            VStack(alignment: .leading, spacing: 10) {
                                HStack {
                                    Text(preset.name)
                                        .font(.headline)
                                        .foregroundColor(ModernTheme.textPrimary)
                                    Spacer()
                                    if isActive {
                                        Text("AKTIF")
                                            .font(.caption2.weight(.bold))
                                            .padding(.horizontal, 8)
                                            .padding(.vertical, 3)
                                            .background(ModernTheme.accentVolt.opacity(0.2))
                                            .foregroundColor(ModernTheme.accentVolt)
                                            .cornerRadius(6)
                                    }
                                }

                                Text(preset.subtitle)
                                    .font(.caption)
                                    .foregroundColor(ModernTheme.textSecondary)

                                Divider().overlay(ModernTheme.borderSubtle)

                                Toggle("Low Power Mode (pmset)", isOn: $preset.lowPowerMode)
                                    .font(.caption)
                                    .foregroundColor(ModernTheme.textPrimary)
                                Toggle("Power Nap", isOn: $preset.powerNap)
                                    .font(.caption)
                                    .foregroundColor(ModernTheme.textPrimary)
                                Toggle("Caffeinate (Cegah Sleep)", isOn: $preset.preventSleepOnAC)
                                    .font(.caption)
                                    .foregroundColor(ModernTheme.textPrimary)

                                HStack {
                                    Button("Simpan") {
                                        settingsStore.updatePreset(preset)
                                        telemetry.statusBanner = "Preset '\(preset.name)' disimpan."
                                    }
                                    .buttonStyle(.bordered)

                                    Spacer()

                                    Button("Terapkan Preset") {
                                        settingsStore.updatePreset(preset)
                                        telemetry.applyPreset(preset)
                                    }
                                    .buttonStyle(.borderedProminent)
                                    .tint(ModernTheme.accentVolt)
                                    .disabled(telemetry.arePowerControlsDisabled)
                                }
                            }
                        }
                    }
                }

                PitwallCard {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Smart Battery Care Alert")
                            .font(.headline)
                            .foregroundColor(ModernTheme.textPrimary)
                        Toggle("Aktifkan notifikasi batas cas baterai", isOn: $settingsStore.settings.smartBatteryAlertEnabled)
                            .onChange(of: settingsStore.settings.smartBatteryAlertEnabled) { _ in settingsStore.save() }

                        HStack(spacing: 24) {
                            Stepper("Batas Atas: \(settingsStore.settings.batteryHighAlertPercent)%", value: $settingsStore.settings.batteryHighAlertPercent, in: 70...100, step: 5)
                                .onChange(of: settingsStore.settings.batteryHighAlertPercent) { _ in settingsStore.save() }
                            Stepper("Batas Bawah: \(settingsStore.settings.batteryLowAlertPercent)%", value: $settingsStore.settings.batteryLowAlertPercent, in: 10...50, step: 5)
                                .onChange(of: settingsStore.settings.batteryLowAlertPercent) { _ in settingsStore.save() }
                        }
                        .font(.caption)
                        .foregroundColor(ModernTheme.textSecondary)
                    }
                }
            }
            .padding(20)
        }
    }

    private func capBadge(_ title: String, _ supported: Bool) -> some View {
        HStack(spacing: 4) {
            Image(systemName: supported ? "checkmark.circle.fill" : "xmark.circle.fill")
                .foregroundColor(supported ? ModernTheme.accentGreen : ModernTheme.accentAmber)
            Text(title)
                .font(.caption2.weight(.semibold))
                .foregroundColor(ModernTheme.textPrimary)
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 4)
        .background(ModernTheme.bgInput)
        .cornerRadius(6)
    }
}
