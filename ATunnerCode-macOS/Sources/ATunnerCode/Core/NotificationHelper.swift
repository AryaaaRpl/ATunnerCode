import Foundation
import AppKit
import AVFoundation

final class NotificationHelper {
    static let shared = NotificationHelper()
    private var audioPlayer: AVAudioPlayer?

    private init() {}

    func notify(title: String, message: String, playSound: Bool = true) {
        if playSound && AppSettingsStore.shared.settings.soundEnabled {
            playNotifySound()
        }
        let escTitle = title.replacingOccurrences(of: "\"", with: "\\\"")
        let escMsg = message.replacingOccurrences(of: "\"", with: "\\\"")
        DispatchQueue.global(qos: .utility).async {
            ShellRunner.runManaged("/usr/bin/osascript", arguments: [
                "-e", "display notification \"\(escMsg)\" with title \"\(escTitle)\""
            ], timeout: 5.0)
        }
    }

    func playNotifySound() {
        let candidates: [URL?] = [
            Bundle.main.url(forResource: "notify", withExtension: "mp3"),
            Bundle.module.url(forResource: "notify", withExtension: "mp3")
        ]
        for case let url? in candidates {
            if FileManager.default.fileExists(atPath: url.path) {
                if let player = try? AVAudioPlayer(contentsOf: url) {
                    self.audioPlayer = player
                    player.play()
                    return
                }
            }
        }
        NSSound.beep()
    }
}
