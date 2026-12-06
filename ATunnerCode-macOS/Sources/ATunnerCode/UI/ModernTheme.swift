import SwiftUI

enum ModernTheme {
    static let bgCanvas = Color(hex: "#11151C")
    static let bgSidebar = Color(hex: "#151B24")
    static let bgCard = Color(hex: "#19202B")
    static let bgCardElevated = Color(hex: "#222B3A")
    static let bgInput = Color(hex: "#10141B")
    static let borderSubtle = Color(hex: "#273142")
    static let borderHover = Color(hex: "#3B4961")

    static let textPrimary = Color(hex: "#F8FAFC")
    static let textSecondary = Color(hex: "#94A3B8")
    static let textMuted = Color(hex: "#64748B")

    static let accentVolt = Color(hex: "#3B82F6")
    static let accentRed = Color(hex: "#F43F5E")
    static let accentBlue = Color(hex: "#38BDF8")
    static let accentGreen = Color(hex: "#10B981")
    static let accentAmber = Color(hex: "#F59E0B")

    static func loadAppLogoNSImage() -> NSImage? {
        let candidates: [URL?] = [
            Bundle.main.url(forResource: "atunnercode-icon", withExtension: "png"),
            Bundle.module.url(forResource: "atunnercode-icon", withExtension: "png")
        ]
        for case let url? in candidates {
            if let img = NSImage(contentsOf: url) {
                return img
            }
        }
        return nil
    }
}

struct AppLogoView: View {
    var size: CGFloat = 34
    var body: some View {
        if let nsImg = ModernTheme.loadAppLogoNSImage() {
            Image(nsImage: nsImg)
                .resizable()
                .interpolation(.high)
                .aspectRatio(contentMode: .fit)
                .frame(width: size, height: size)
                .cornerRadius(size * 0.22)
        } else {
            Image(systemName: "cpu.fill")
                .font(.system(size: size * 0.65, weight: .bold))
                .foregroundColor(ModernTheme.accentVolt)
                .frame(width: size, height: size)
        }
    }
}

extension Color {
    init(hex: String) {
        let clean = hex.trimmingCharacters(in: CharacterSet.alphanumerics.inverted)
        var int: UInt64 = 0
        Scanner(string: clean).scanHexInt64(&int)
        let r = Double((int >> 16) & 0xFF) / 255.0
        let g = Double((int >> 8) & 0xFF) / 255.0
        let b = Double(int & 0xFF) / 255.0
        self.init(.sRGB, red: r, green: g, blue: b, opacity: 1.0)
    }
}

struct PitwallCard<Content: View>: View {
    let content: Content
    init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }
    var body: some View {
        content
            .padding(16)
            .background(ModernTheme.bgCard)
            .overlay(
                RoundedRectangle(cornerRadius: 12)
                    .stroke(ModernTheme.borderSubtle, lineWidth: 1)
            )
            .cornerRadius(12)
    }
}

struct OscilloscopeChart: View {
    let values: [Double]
    let maxValue: Double
    let lineColor: Color
    let unit: String

    var body: some View {
        GeometryReader { geo in
            let w = geo.size.width
            let h = geo.size.height
            ZStack {
                // 2D Grid
                Path { path in
                    for i in 1..<4 {
                        let y = h * CGFloat(i) / 4.0
                        path.move(to: CGPoint(x: 0, y: y))
                        path.addLine(to: CGPoint(x: w, y: y))
                    }
                    for j in 1..<6 {
                        let x = w * CGFloat(j) / 6.0
                        path.move(to: CGPoint(x: x, y: 0))
                        path.addLine(to: CGPoint(x: x, y: h))
                    }
                }
                .stroke(ModernTheme.borderSubtle.opacity(0.6), lineWidth: 0.75)

                // Area fill
                if values.count > 1 {
                    Path { path in
                        for (idx, val) in values.enumerated() {
                            let x = w * CGFloat(idx) / CGFloat(max(1, values.count - 1))
                            let norm = min(1.0, max(0.0, val / maxValue))
                            let y = h * (1.0 - CGFloat(norm))
                            if idx == 0 {
                                path.move(to: CGPoint(x: x, y: h))
                                path.addLine(to: CGPoint(x: x, y: y))
                            } else {
                                path.addLine(to: CGPoint(x: x, y: y))
                            }
                        }
                        path.addLine(to: CGPoint(x: w, y: h))
                        path.closeSubpath()
                    }
                    .fill(
                        LinearGradient(
                            colors: [lineColor.opacity(0.28), lineColor.opacity(0.02)],
                            startPoint: .top,
                            endPoint: .bottom
                        )
                    )

                    // Line stroke
                    Path { path in
                        for (idx, val) in values.enumerated() {
                            let x = w * CGFloat(idx) / CGFloat(max(1, values.count - 1))
                            let norm = min(1.0, max(0.0, val / maxValue))
                            let y = h * (1.0 - CGFloat(norm))
                            if idx == 0 {
                                path.move(to: CGPoint(x: x, y: y))
                            } else {
                                path.addLine(to: CGPoint(x: x, y: y))
                            }
                        }
                    }
                    .stroke(lineColor, style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round))
                }
            }
            .background(ModernTheme.bgInput)
            .cornerRadius(8)
            .overlay(
                RoundedRectangle(cornerRadius: 8)
                    .stroke(ModernTheme.borderSubtle, lineWidth: 1)
            )
        }
    }
}
