// Draws assets/Genie.icns: `swift scripts/icon.swift`, from the repository's root.
import AppKit

func color(_ hex: Int) -> NSColor {
    NSColor(srgbRed: CGFloat(hex >> 16 & 255) / 255, green: CGFloat(hex >> 8 & 255) / 255,
            blue: CGFloat(hex & 255) / 255, alpha: 1)
}

/// The four-pointed star that stands for AI in the app.
func star(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat) -> NSBezierPath {
    let path = NSBezierPath(), c = NSPoint(x: x, y: y), pull = r * 0.14
    let tips = [(0, 1), (1, 0), (0, -1), (-1, 0)].map { NSPoint(x: x + r * CGFloat($0.0), y: y + r * CGFloat($0.1)) }
    let waists = [(1, 1), (1, -1), (-1, -1), (-1, 1)].map { NSPoint(x: c.x + pull * CGFloat($0.0), y: c.y + pull * CGFloat($0.1)) }
    path.move(to: tips[0])
    for i in 0..<4 { path.curve(to: tips[(i + 1) % 4], controlPoint1: waists[i], controlPoint2: waists[i]) }
    path.close()
    return path
}

func png(_ pixels: Int) -> Data {
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: pixels, pixelsHigh: pixels, bitsPerSample: 8,
                               samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
                               colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let scale = NSAffineTransform()
    scale.scale(by: CGFloat(pixels) / 1024)
    scale.concat()
    // Apple's icon grid: an 824 point tile in 1024.
    let tile = NSBezierPath(roundedRect: NSRect(x: 100, y: 100, width: 824, height: 824), xRadius: 185, yRadius: 185)
    NSGradient(starting: color(0x16161D), ending: color(0x363646))!.draw(in: tile, angle: 90)
    NSGradient(starting: color(0x7E9CD8), ending: color(0xB9A3E3))!.draw(in: star(468, 545, 290), angle: 60)
    color(0xE6C384).setFill()
    star(716, 312, 115).fill()
    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])!
}

let set = FileManager.default.temporaryDirectory.appendingPathComponent("Genie-\(getpid()).iconset")
try FileManager.default.createDirectory(at: set, withIntermediateDirectories: true)
for size in [16, 32, 128, 256, 512] {
    try png(size).write(to: set.appendingPathComponent("icon_\(size)x\(size).png"))
    try png(size * 2).write(to: set.appendingPathComponent("icon_\(size)x\(size)@2x.png"))
}
let tool = Process()
tool.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
tool.arguments = ["-c", "icns", set.path, "-o", "assets/Genie.icns"]
try tool.run()
tool.waitUntilExit()
if let preview = CommandLine.arguments.dropFirst().first { try png(512).write(to: URL(fileURLWithPath: preview)) }
try FileManager.default.removeItem(at: set)
exit(tool.terminationStatus)
