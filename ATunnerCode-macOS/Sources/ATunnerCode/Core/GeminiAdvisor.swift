import Foundation
import Security

struct AdvisorRecommendation: Codable {
    let recommendedPresetId: String
    let reasoning: String
    let ramThresholdPercent: Int
    let tips: [String]
}

enum GeminiAdvisor {
    private static let keychainService = "com.aryaaarpl.atunnercode.gemini"
    private static let keychainAccount = "gemini_api_key"

    static func saveApiKey(_ key: String) -> Bool {
        let trimmed = key.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let data = trimmed.data(using: .utf8) else { return false }

        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: keychainService,
            kSecAttrAccount as String: keychainAccount
        ]
        SecItemDelete(query as CFDictionary)

        if trimmed.isEmpty { return true }

        var addQuery = query
        addQuery[kSecValueData as String] = data
        let status = SecItemAdd(addQuery as CFDictionary, nil)
        return status == errSecSuccess
    }

    static func loadApiKey() -> String {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: keychainService,
            kSecAttrAccount as String: keychainAccount,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne
        ]
        var item: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &item)
        guard status == errSecSuccess, let data = item as? Data,
              let key = String(data: data, encoding: .utf8) else {
            return ""
        }
        return key
    }

    static func analyze(hardware: HardwareProfile, today: DailyScreenTime, completion: @escaping (Result<AdvisorRecommendation, Error>) -> Void) {
        let apiKey = loadApiKey()
        guard !apiKey.isEmpty else {
            completion(.failure(NSError(domain: "GeminiAdvisor", code: 401, userInfo: [NSLocalizedDescriptionKey: "API Key Gemini belum diisi."])))
            return
        }

        let prompt = """
        Kamu adalah ATunnerCode AI Advisor untuk macOS. Analisis profil hardware & pola penggunaan berikut, lalu berikan rekomendasi JSON valid dengan field:
        - recommendedPresetId: salah satu dari ["quiet", "sweet", "gaming", "max"]
        - reasoning: penjelasan singkat 2-3 kalimat dalam bahasa Indonesia
        - ramThresholdPercent: integer antara 70 sampai 90
        - tips: array berisi 3 tips singkat optimasi macOS

        Hardware: \(hardware.modelIdentifier), CPU: \(hardware.cpuName) (\(hardware.physicalCores)C/\(hardware.logicalProcessors)T), RAM: \(String(format: "%.1f", hardware.totalRamGB)) GB, OS: \(hardware.osVersion).
        Screen Time Hari Ini: Total aktif \(today.totalActiveSeconds / 60) menit (AC: \(today.acSeconds / 60)m, Baterai: \(today.batterySeconds / 60)m).
        Kategori: \(today.categorySeconds).
        Balas HANYA JSON murni tanpa markdown code fence.
        """

        guard let url = URL(string: "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash:generateContent?key=\(apiKey)") else {
            return
        }

        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.timeoutInterval = 25

        let body: [String: Any] = [
            "contents": [["parts": [["text": prompt]]]],
            "generationConfig": ["responseMimeType": "application/json"]
        ]
        request.httpBody = try? JSONSerialization.data(withJSONObject: body)

        URLSession.shared.dataTask(with: request) { data, response, error in
            if let error = error {
                DispatchQueue.main.async { completion(.failure(error)) }
                return
            }
            guard let data = data else {
                DispatchQueue.main.async {
                    completion(.failure(NSError(domain: "GeminiAdvisor", code: -1, userInfo: [NSLocalizedDescriptionKey: "Respons kosong dari Gemini."])))
                }
                return
            }

            do {
                if let json = try JSONSerialization.jsonObject(with: data) as? [String: Any],
                   let candidates = json["candidates"] as? [[String: Any]],
                   let first = candidates.first,
                   let content = first["content"] as? [String: Any],
                   let parts = content["parts"] as? [[String: Any]],
                   let text = parts.first?["text"] as? String,
                   let textData = text.data(using: .utf8) {
                    let rec = try JSONDecoder().decode(AdvisorRecommendation.self, from: textData)
                    let clamped = AdvisorRecommendation(
                        recommendedPresetId: ["quiet", "sweet", "gaming", "max"].contains(rec.recommendedPresetId) ? rec.recommendedPresetId : "sweet",
                        reasoning: rec.reasoning,
                        ramThresholdPercent: min(90, max(70, rec.ramThresholdPercent)),
                        tips: Array(rec.tips.prefix(4))
                    )
                    DispatchQueue.main.async { completion(.success(clamped)) }
                } else {
                    let raw = String(data: data, encoding: .utf8) ?? "Unknown error"
                    DispatchQueue.main.async {
                        completion(.failure(NSError(domain: "GeminiAdvisor", code: 500, userInfo: [NSLocalizedDescriptionKey: "Format respons tidak sesuai: \(raw.prefix(180))"])))
                    }
                }
            } catch {
                DispatchQueue.main.async { completion(.failure(error)) }
            }
        }.resume()
    }
}
