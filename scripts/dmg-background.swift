import AppKit

let size = NSSize(width: 640, height: 400)
let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(size.width), pixelsHigh: Int(size.height),
    bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
    bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)!
NSColor(srgbRed: 0.96, green: 0.98, blue: 1, alpha: 1).setFill()
NSRect(origin: .zero, size: size).fill()
let blue = NSColor(srgbRed: 0.12, green: 0.37, blue: 0.76, alpha: 1)
blue.withAlphaComponent(0.13).setFill()
let grid = NSBezierPath()
for column in stride(from: 8, to: 640, by: 16) {
    for row in stride(from: 8, to: 400, by: 16) {
        grid.appendOval(in: NSRect(x: column, y: row, width: 2, height: 2))
    }
}
grid.fill()
let title = NSAttributedString(string: "RustyDraw", attributes: [
    .font: NSFont.systemFont(ofSize: 30, weight: .bold), .foregroundColor: blue
])
let instruction = NSAttributedString(string: "Drag RustyDraw to Applications", attributes: [
    .font: NSFont.systemFont(ofSize: 18, weight: .medium),
    .foregroundColor: NSColor(srgbRed: 0.11, green: 0.18, blue: 0.29, alpha: 1)
])
title.draw(at: NSPoint(x: (size.width - title.size().width) / 2, y: 320))
instruction.draw(at: NSPoint(x: (size.width - instruction.size().width) / 2, y: 54))
let arrow = NSBezierPath()
arrow.move(to: NSPoint(x: 265, y: 210))
arrow.line(to: NSPoint(x: 375, y: 210))
arrow.move(to: NSPoint(x: 358, y: 227))
arrow.line(to: NSPoint(x: 375, y: 210))
arrow.line(to: NSPoint(x: 358, y: 193))
arrow.lineWidth = 5
arrow.lineCapStyle = .round
arrow.lineJoinStyle = .round
blue.setStroke()
arrow.stroke()
NSGraphicsContext.restoreGraphicsState()
try bitmap.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: "target/dmg-background.png"))