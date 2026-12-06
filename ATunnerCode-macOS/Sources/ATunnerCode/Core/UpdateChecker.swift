import Foundation

struct ReleaseInfo {
    let tagName: String
    let htmlUrl: String
}

enum UpdateChecker {
    private static let lastCheckKey = "ATunnerCode_LastUpdateCheck"

    static func checkIfNeeded(currentVersion: String = "2.0.0", completion: @escaping (ReleaseInfo?) -> Void) {
        let now = Date().timeIntervalSince1970
        let last = UserDefaults.standard.double(forKey: lastCheckKey)
        if now - last < 86400 {
            completion(nil)
            return
        }
        UserDefaults.standard.set(now, forKey: lastCheckKey)

        guard let url = URL(string: "https://api.github.com/repos/AryaaaRpl/ATunnerCode/releases/latest") else {
            completion(nil)
            return
        }
        var req = URLRequest(url: url)
        req.setValue("ATunnerCode-macOS/\(currentVersion)", forHTTPHeaderField: "User-Agent")
        req.timeoutInterval = 10

        URLSession.shared.dataTask(with: req) { data, _, _ in
            guard let data = data,
                  let json = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let tag = json["tag_name"] as? String,
                  let html = json["html_url"] as? String else {
                DispatchQueue.main.async { completion(nil) }
                return
            }
            let cleanTag = tag.trimmingCharacters(in: CharacterSet(charactersIn: "vV"))
            if cleanTag != currentVersion {
                DispatchQueue.main.async { completion(ReleaseInfo(tagName: tag, htmlUrl: html)) }
            } else {
                DispatchQueue.main.async { completion(nil) }
            }
        }.resume()
    }
}
