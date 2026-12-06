// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "ATunnerCode",
    platforms: [
        .macOS(.v13)
    ],
    products: [
        .executable(name: "ATunnerCode", targets: ["ATunnerCode"])
    ],
    targets: [
        .executableTarget(
            name: "ATunnerCode",
            path: "Sources/ATunnerCode",
            resources: [
                .copy("Resources/notify.mp3"),
                .copy("Resources/atunnercode-icon.png")
            ],
            linkerSettings: [
                .linkedFramework("AppKit"),
                .linkedFramework("IOKit"),
                .linkedFramework("Security"),
                .linkedFramework("AVFoundation"),
                .linkedFramework("UserNotifications")
            ]
        )
    ]
)
