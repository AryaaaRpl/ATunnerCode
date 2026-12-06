import Foundation

enum StartupManager {
    private static let label = "com.aryaaarpl.atunnercode"

    private static var launchAgentsDir: URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/LaunchAgents", isDirectory: true)
    }

    static var plistURL: URL {
        launchAgentsDir.appendingPathComponent("\(label).plist")
    }

    static var isEnabled: Bool {
        FileManager.default.fileExists(atPath: plistURL.path)
    }

    static func setEnabled(_ enabled: Bool) -> (success: Bool, message: String) {
        if enabled {
            return enable()
        } else {
            return disable()
        }
    }

    private static func enable() -> (success: Bool, message: String) {
        do {
            try FileManager.default.createDirectory(at: launchAgentsDir, withIntermediateDirectories: true)
        } catch {
            return (false, "Gagal membuat folder LaunchAgents: \(error.localizedDescription)")
        }

        let bundlePath = Bundle.main.bundlePath
        let programArgs: [String]
        if bundlePath.hasSuffix(".app") {
            programArgs = ["/usr/bin/open", "-a", bundlePath]
        } else if let execPath = Bundle.main.executablePath {
            programArgs = [execPath]
        } else {
            return (false, "Path aplikasi tidak ditemukan.")
        }

        let plistDict: [String: Any] = [
            "Label": label,
            "ProgramArguments": programArgs,
            "RunAtLoad": true,
            "KeepAlive": false
        ]

        do {
            let data = try PropertyListSerialization.data(fromPropertyList: plistDict, format: .xml, options: 0)
            try data.write(to: plistURL, options: .atomic)
            return (true, "Auto-Run on Startup diaktifkan (LaunchAgent).")
        } catch {
            return (false, "Gagal menulis LaunchAgent: \(error.localizedDescription)")
        }
    }

    private static func disable() -> (success: Bool, message: String) {
        guard FileManager.default.fileExists(atPath: plistURL.path) else {
            return (true, "Auto-Run on Startup sudah nonaktif.")
        }
        do {
            try FileManager.default.removeItem(at: plistURL)
            return (true, "Auto-Run on Startup dinonaktifkan.")
        } catch {
            return (false, "Gagal menghapus LaunchAgent: \(error.localizedDescription)")
        }
    }
}
