import SwiftUI

struct AdvisorTabView: View {
    @ObservedObject var telemetry: TelemetryManager
    @State private var apiKeyInput: String = GeminiAdvisor.loadApiKey()
    @State private var isLoading = false
    @State private var errorMsg: String = ""
    @State private var recommendation: AdvisorRecommendation?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                PitwallCard {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Gemini AI Smart Preset Advisor (BYOK • macOS Keychain)")
                            .font(.headline)
                            .foregroundColor(ModernTheme.textPrimary)
                        Text("API Key Anda disimpan terenkripsi di macOS Keychain lokal dan hanya dikirim ke Google Gemini API saat Anda menekan tombol Analisis.")
                            .font(.caption)
                            .foregroundColor(ModernTheme.textSecondary)

                        HStack {
                            SecureField("Masukkan Gemini API Key...", text: $apiKeyInput)
                                .textFieldStyle(.roundedBorder)
                            Button("Simpan ke Keychain") {
                                if GeminiAdvisor.saveApiKey(apiKeyInput) {
                                    telemetry.statusBanner = "Gemini API Key tersimpan aman di macOS Keychain."
                                    errorMsg = ""
                                } else {
                                    errorMsg = "Gagal menyimpan API Key ke Keychain."
                                }
                            }
                            .buttonStyle(.bordered)
                        }

                        Button {
                            runAnalysis()
                        } label: {
                            if isLoading {
                                ProgressView().controlSize(.small)
                            } else {
                                Label("Analisis Hardware & Screen Time", systemImage: "sparkles")
                            }
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(ModernTheme.accentVolt)
                        .disabled(isLoading)

                        if !errorMsg.isEmpty {
                            Text(errorMsg)
                                .font(.caption)
                                .foregroundColor(ModernTheme.accentRed)
                        }
                    }
                }

                if let rec = recommendation {
                    PitwallCard {
                        VStack(alignment: .leading, spacing: 10) {
                            HStack {
                                Text("Rekomendasi AI: \(rec.recommendedPresetId.uppercased())")
                                    .font(.headline)
                                    .foregroundColor(ModernTheme.accentVolt)
                                Spacer()
                                Button("Terapkan 1-Klik") {
                                    guard !telemetry.arePowerControlsDisabled else { return }
                                    if let preset = AppSettingsStore.shared.settings.presets.first(where: { $0.id == rec.recommendedPresetId }) {
                                        AppSettingsStore.shared.settings.autoCleanThresholdPercent = rec.ramThresholdPercent
                                        AppSettingsStore.shared.save()
                                        telemetry.applyPreset(preset)
                                    }
                                }
                                .buttonStyle(.borderedProminent)
                                .tint(ModernTheme.accentGreen)
                                .disabled(telemetry.arePowerControlsDisabled)
                            }

                            Text(rec.reasoning)
                                .font(.subheadline)
                                .foregroundColor(ModernTheme.textPrimary)

                            Text("Rekomendasi Ambang Auto-Clean RAM: \(rec.ramThresholdPercent)%")
                                .font(.caption.weight(.semibold))
                                .foregroundColor(ModernTheme.accentBlue)

                            ForEach(rec.tips, id: \.self) { tip in
                                HStack(alignment: .top, spacing: 6) {
                                    Text("•")
                                        .foregroundColor(ModernTheme.accentVolt)
                                    Text(tip)
                                        .font(.caption)
                                        .foregroundColor(ModernTheme.textSecondary)
                                }
                            }
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                }
            }
            .padding(20)
        }
    }

    private func runAnalysis() {
        _ = GeminiAdvisor.saveApiKey(apiKeyInput)
        isLoading = true
        errorMsg = ""
        GeminiAdvisor.analyze(hardware: telemetry.hardware, today: ScreenTimeEngine.shared.today) { result in
            isLoading = false
            switch result {
            case .success(let rec):
                self.recommendation = rec
            case .failure(let err):
                self.errorMsg = err.localizedDescription
            }
        }
    }
}
