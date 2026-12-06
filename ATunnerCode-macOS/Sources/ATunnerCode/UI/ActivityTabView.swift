import SwiftUI

struct ActivityTabView: View {
    @ObservedObject var screenTime = ScreenTimeEngine.shared

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                PitwallCard {
                    VStack(alignment: .leading, spacing: 6) {
                        Text("Privacy-First Screen Time Engine")
                            .font(.headline)
                            .foregroundColor(ModernTheme.textPrimary)
                        Text("Dipantau lokal setiap 5 detik via NSWorkspace & HIDIdleTime — tanpa keylogger, tanpa screenshot, dan tanpa membaca URL.")
                            .font(.caption)
                            .foregroundColor(ModernTheme.textSecondary)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }

                HStack(spacing: 12) {
                    statBox("Total Aktif Hari Ini", formatDuration(screenTime.today.totalActiveSeconds), ModernTheme.accentVolt)
                    statBox("Waktu di AC Power", formatDuration(screenTime.today.acSeconds), ModernTheme.accentGreen)
                    statBox("Waktu di Baterai", formatDuration(screenTime.today.batterySeconds), ModernTheme.accentAmber)
                }

                PitwallCard {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Aplikasi Teratas Hari Ini")
                            .font(.headline)
                            .foregroundColor(ModernTheme.textPrimary)

                        let sortedApps = screenTime.today.apps.values
                            .sorted { $0.seconds > $1.seconds }
                            .prefix(8)

                        if sortedApps.isEmpty {
                            Text("Belum ada data aktivitas tercatat. Biarkan aplikasi berjalan beberapa detik.")
                                .font(.caption)
                                .foregroundColor(ModernTheme.textMuted)
                        } else {
                            ForEach(Array(sortedApps)) { app in
                                HStack {
                                    Text(app.appName)
                                        .font(.subheadline.weight(.medium))
                                        .foregroundColor(ModernTheme.textPrimary)
                                    Text(app.category.rawValue)
                                        .font(.caption2)
                                        .padding(.horizontal, 6)
                                        .padding(.vertical, 2)
                                        .background(ModernTheme.bgInput)
                                        .foregroundColor(ModernTheme.textSecondary)
                                        .cornerRadius(4)
                                    Spacer()
                                    Text(formatDuration(app.seconds))
                                        .font(.system(.caption, design: .monospaced).weight(.semibold))
                                        .foregroundColor(ModernTheme.accentBlue)
                                }
                                Divider().overlay(ModernTheme.borderSubtle.opacity(0.5))
                            }
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            }
            .padding(20)
        }
    }

    private func statBox(_ title: String, _ value: String, _ color: Color) -> some View {
        PitwallCard {
            VStack(alignment: .leading, spacing: 4) {
                Text(title)
                    .font(.caption)
                    .foregroundColor(ModernTheme.textMuted)
                Text(value)
                    .font(.system(size: 20, weight: .bold, design: .monospaced))
                    .foregroundColor(color)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func formatDuration(_ sec: Int) -> String {
        let h = sec / 3600
        let m = (sec % 3600) / 60
        let s = sec % 60
        if h > 0 { return "\(h)j \(m)m" }
        if m > 0 { return "\(m)m \(s)d" }
        return "\(s)d"
    }
}
