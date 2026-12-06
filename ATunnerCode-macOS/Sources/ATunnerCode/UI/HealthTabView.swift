import SwiftUI

struct HealthTabView: View {
    @ObservedObject var telemetry: TelemetryManager
    @State private var tempCleanNote: String = ""

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                PitwallCard {
                    HStack {
                        VStack(alignment: .leading, spacing: 4) {
                            Text("Hardware Health Score")
                                .font(.headline)
                                .foregroundColor(ModernTheme.textPrimary)
                            Text("Diagnostik Termal: \(telemetry.healthReport.thermalDiagnostic)")
                                .font(.subheadline.weight(.semibold))
                                .foregroundColor(telemetry.healthReport.thermalDiagnostic == "OPTIMAL" ? ModernTheme.accentGreen : ModernTheme.accentAmber)
                            Text(telemetry.healthReport.thermalAdvice)
                                .font(.caption)
                                .foregroundColor(ModernTheme.textSecondary)
                        }
                        Spacer()
                        Text("\(telemetry.healthReport.healthScore)/100")
                            .font(.system(size: 32, weight: .bold, design: .rounded))
                            .foregroundColor(telemetry.healthReport.healthScore >= 80 ? ModernTheme.accentGreen : ModernTheme.accentAmber)
                    }
                }

                HStack(spacing: 12) {
                    PitwallCard {
                        VStack(alignment: .leading, spacing: 6) {
                            Text("Kesehatan Baterai")
                                .font(.headline)
                                .foregroundColor(ModernTheme.textPrimary)
                            Text("Maximum Capacity: \(telemetry.healthReport.batteryHealthPercent)%")
                                .font(.subheadline)
                                .foregroundColor(ModernTheme.accentBlue)
                            Text("Cycle Count: \(telemetry.healthReport.batteryCycleCount) • Kondisi: \(telemetry.healthReport.batteryCondition)")
                                .font(.caption)
                                .foregroundColor(ModernTheme.textSecondary)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }

                    PitwallCard {
                        VStack(alignment: .leading, spacing: 6) {
                            Text("Penyimpanan SSD & Cache")
                                .font(.headline)
                                .foregroundColor(ModernTheme.textPrimary)
                            Text(String(format: "Tersedia: %.1f GB / %.1f GB", telemetry.healthReport.diskFreeGB, telemetry.healthReport.diskTotalGB))
                                .font(.subheadline)
                                .foregroundColor(ModernTheme.accentGreen)
                            Text(String(format: "User Caches sample: %.1f MB", telemetry.healthReport.userCacheSizeMB))
                                .font(.caption)
                                .foregroundColor(ModernTheme.textSecondary)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }

                PitwallCard {
                    HStack {
                        Button("Refresh Audit Hardware") {
                            telemetry.refreshHealthAudit()
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(ModernTheme.accentVolt)

                        Button("Bersihkan Folder Temp") {
                            let res = HardwareHealthEngine.cleanSafeTempCaches()
                            tempCleanNote = String(format: "Dihapus %d item temp (%.1f MB)", res.removedFiles, res.freedMB)
                            telemetry.statusBanner = tempCleanNote
                        }
                        .buttonStyle(.bordered)

                        if !tempCleanNote.isEmpty {
                            Text(tempCleanNote)
                                .font(.caption)
                                .foregroundColor(ModernTheme.accentGreen)
                        }
                        Spacer()
                    }
                }
            }
            .padding(20)
        }
    }
}
