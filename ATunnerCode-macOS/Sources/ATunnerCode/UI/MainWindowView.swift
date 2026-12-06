import SwiftUI

enum SidebarTab: String, CaseIterable, Identifiable {
    case dashboard = "Dashboard"
    case tuning = "Power & Presets"
    case memory = "RAM Optimizer"
    case health = "Health & SSD"
    case activity = "Activity & Insights"
    case advisor = "AI Advisor"
    case settings = "Pengaturan"

    var id: String { rawValue }

    var icon: String {
        switch self {
        case .dashboard: return "gauge.with.dots.needle.67percent"
        case .tuning: return "bolt.fill"
        case .memory: return "memorychip"
        case .health: return "heart.text.square"
        case .activity: return "clock.arrow.circlepath"
        case .advisor: return "sparkles"
        case .settings: return "gearshape.fill"
        }
    }
}

struct MainWindowView: View {
    @ObservedObject var telemetry = TelemetryManager.shared
    @State private var selectedTab: SidebarTab = .dashboard

    var body: some View {
        HStack(spacing: 0) {
            // 68px Icon Rail (Pitwall Telemetry UI)
            VStack(spacing: 10) {
                VStack(spacing: 4) {
                    AppLogoView(size: 36)
                    Text("ATC")
                        .font(.system(size: 10, weight: .heavy, design: .monospaced))
                        .foregroundColor(ModernTheme.textMuted)
                }
                .padding(.top, 14)
                .padding(.bottom, 10)

                ForEach(SidebarTab.allCases) { tab in
                    Button {
                        selectedTab = tab
                    } label: {
                        VStack(spacing: 4) {
                            Image(systemName: tab.icon)
                                .font(.system(size: 18))
                            Text(tab.rawValue.components(separatedBy: " ").first ?? tab.rawValue)
                                .font(.system(size: 9, weight: .medium))
                                .lineLimit(1)
                        }
                        .frame(width: 54, height: 50)
                        .foregroundColor(selectedTab == tab ? ModernTheme.textPrimary : ModernTheme.textMuted)
                        .background(selectedTab == tab ? ModernTheme.accentVolt.opacity(0.22) : Color.clear)
                        .overlay(
                            RoundedRectangle(cornerRadius: 10)
                                .stroke(selectedTab == tab ? ModernTheme.accentVolt.opacity(0.6) : Color.clear, lineWidth: 1)
                        )
                        .cornerRadius(10)
                    }
                    .buttonStyle(.plain)
                    .help(tab.rawValue)
                }

                Spacer()
            }
            .frame(width: 72)
            .background(ModernTheme.bgSidebar)
            .overlay(Rectangle().frame(width: 1).foregroundColor(ModernTheme.borderSubtle), alignment: .trailing)

            // Main Content Area
            VStack(spacing: 0) {
                // Header
                HStack {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(selectedTab.rawValue)
                            .font(.title3.weight(.bold))
                            .foregroundColor(ModernTheme.textPrimary)
                        Text("\(telemetry.hardware.modelIdentifier) • \(telemetry.hardware.osVersion)")
                            .font(.caption)
                            .foregroundColor(ModernTheme.textSecondary)
                    }
                    Spacer()
                    Text(telemetry.statusBanner)
                        .font(.caption)
                        .foregroundColor(ModernTheme.accentBlue)
                        .lineLimit(1)
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 12)
                .background(ModernTheme.bgSidebar.opacity(0.7))
                .overlay(Rectangle().frame(height: 1).foregroundColor(ModernTheme.borderSubtle), alignment: .bottom)

                Group {
                    switch selectedTab {
                    case .dashboard:
                        DashboardTabView(telemetry: telemetry)
                    case .tuning:
                        TuningTabView(telemetry: telemetry)
                    case .memory:
                        MemoryTabView(telemetry: telemetry)
                    case .health:
                        HealthTabView(telemetry: telemetry)
                    case .activity:
                        ActivityTabView()
                    case .advisor:
                        AdvisorTabView(telemetry: telemetry)
                    case .settings:
                        SettingsTabView(telemetry: telemetry)
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
            .background(ModernTheme.bgCanvas)
        }
        .frame(minWidth: 940, minHeight: 620)
        .preferredColorScheme(.dark)
    }
}
