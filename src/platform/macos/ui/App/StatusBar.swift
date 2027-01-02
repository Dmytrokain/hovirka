// The menu bar icon: a voice wave inside brackets, which moves while there is something going on.

import AppKit
import SwiftUI
import TADCore

enum Icon {
    static func make(crossed: Bool) -> NSImage {
        let image = NSImage(size: NSSize(width: 18, height: 18), flipped: true) { _ in
            let s: CGFloat = 18 / 24
            let p = NSBezierPath()
            p.move(to: NSPoint(x: 7, y: 5)); p.line(to: NSPoint(x: 5, y: 5)); p.line(to: NSPoint(x: 5, y: 19)); p.line(to: NSPoint(x: 7, y: 19))
            p.move(to: NSPoint(x: 17, y: 5)); p.line(to: NSPoint(x: 19, y: 5)); p.line(to: NSPoint(x: 19, y: 19)); p.line(to: NSPoint(x: 17, y: 19))
            // Four half waves, each a quadratic curve written as a cubic one.
            p.move(to: NSPoint(x: 8, y: 12))
            for i in 0..<4 {
                let x = 8 + CGFloat(i) * 2
                let c = NSPoint(x: x + 1, y: i % 2 == 0 ? 9.2 : 14.8)
                let (a, b) = (NSPoint(x: x, y: 12), NSPoint(x: x + 2, y: 12))
                p.curve(to: b,
                        controlPoint1: NSPoint(x: a.x + (c.x - a.x) * 2 / 3, y: a.y + (c.y - a.y) * 2 / 3),
                        controlPoint2: NSPoint(x: b.x + (c.x - b.x) * 2 / 3, y: b.y + (c.y - b.y) * 2 / 3))
            }
            p.transform(using: AffineTransform(scaleByX: s, byY: s))
            p.lineWidth = 1.5
            p.lineCapStyle = .round
            p.lineJoinStyle = .round
            NSColor.black.setStroke()
            p.stroke()
            if crossed {
                let slash = NSBezierPath()
                slash.move(to: NSPoint(x: 2.5, y: 2.5)); slash.line(to: NSPoint(x: 15.5, y: 15.5))
                slash.lineCapStyle = .round
                NSGraphicsContext.current?.compositingOperation = .clear
                slash.lineWidth = 3.2
                slash.stroke()
                NSGraphicsContext.current?.compositingOperation = .sourceOver
                slash.lineWidth = 1.5
                slash.stroke()
            }
            return true
        }
        image.isTemplate = true
        let app = "Hovirka" // not translated
        image.accessibilityDescription = crossed ? tr("Hovirka: needs your attention") : app
        return image
    }

    /// The side of a moving picture in points: its brackets come out as large as those at rest.
    static let side: CGFloat = 14

    /// A picture that the app has drawn: `pixels` by `pixels` of RGBA, the colors not multiplied by alpha.
    static func drawn(_ rgba: [UInt8], pixels: Int) -> NSImage? {
        guard let data = CGDataProvider(data: Data(rgba) as CFData),
              let image = CGImage(
                  width: pixels, height: pixels, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: pixels * 4,
                  space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
                  provider: data, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        else { return nil }
        let out = NSImage(cgImage: image, size: NSSize(width: side, height: side))
        let app = "Hovirka" // not translated
        out.accessibilityDescription = app
        return out
    }
}

@MainActor
final class StatusBar: NSObject {
    static let shared = StatusBar()
    private var item: NSStatusItem?
    private let popover = NSPopover()
    private var shown: (Bool, Bool, String)?
    // Runs only while the picture moves.
    private var timer: Timer?
    private var appearance: NSKeyValueObservation?
    private var wasDark = false
    var panelShown: Bool { popover.isShown }

    func setup() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        item.button?.target = self
        item.button?.action = #selector(toggle)
        self.item = item
        let host = NSHostingController(rootView: PopoverView().environmentObject(Core.shared).modifier(Themed()))
        host.sizingOptions = .preferredContentSize
        popover.contentViewController = host
        popover.behavior = .transient
        // With the red dot the picture isn't a template, so it's drawn again as the menu bar turns light or dark.
        appearance = item.button?.observe(\.effectiveAppearance) { _, _ in
            DispatchQueue.main.async {
                MainActor.assumeIsolated { StatusBar.shared.turned() }
            }
        }
        update()
    }

    /// A new picture may be told as a new appearance too, so only a real change draws again.
    private func turned() {
        if let button = item?.button, darkBar(button) != wasDark { update() }
    }

    /// The menu bar is light or dark by the desktop picture, whatever the windows are.
    private func darkBar(_ button: NSView) -> Bool {
        button.effectiveAppearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
    }

    /// Called on every change, and by the timer while the picture moves.
    func update() {
        guard let button = item?.button, let s = Core.shared.state else { return }
        let pixels = Int(Icon.side * (button.window?.backingScaleFactor ?? 2).rounded(.up))
        let dark = darkBar(button)
        wasDark = dark
        var rgba = [UInt8](repeating: 0, count: pixels * pixels * 4)
        let kind = rgba.withUnsafeMutableBufferPointer { tad_icon($0.baseAddress, Int32(pixels), dark) }
        if kind >= 2 {
            let image = Icon.drawn(rgba, pixels: pixels)
            if tad_talk_dot() {
                let app = "Hovirka" // not translated
                let what = tr("Recording a conversation")
                image?.accessibilityDescription = "\(app): \(what)"
            }
            button.image = image
            button.appearsDisabled = false
            shown = nil
        } else {
            // And the language of what the icon is called.
            let paused = kind == 1
            let look = (paused, s.ready, s.ui)
            if shown.map({ $0 != look }) ?? true {
                shown = look
                let image = Icon.make(crossed: paused || !s.ready)
                if paused {
                    let app = "Hovirka" // not translated
                    image.accessibilityDescription = "\(app): \(tr("Paused"))"
                }
                button.image = image
                button.appearsDisabled = paused
            }
        }
        if kind == 3 {
            if timer == nil {
                let t = Timer(timeInterval: 0.1, repeats: true) { _ in
                    MainActor.assumeIsolated { StatusBar.shared.update() }
                }
                RunLoop.main.add(t, forMode: .common)
                timer = t
            }
        } else {
            timer?.invalidate()
            timer = nil
        }
    }

    @objc func toggle() {
        guard let button = item?.button else { return }
        if popover.isShown {
            popover.performClose(nil)
        } else {
            Core.shared.refresh()
            Core.shared.loadMicrophones()
            Core.shared.opening += 1
            Core.shared.tip = Core.shared.state?.tip?.id
            // Read first, so that the panel opens as it is now.
            Talks.shared.watch()
            NSApp.activate(ignoringOtherApps: true)
            popover.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
            popover.contentViewController?.view.window?.makeKey()
        }
    }

    func close() {
        popover.performClose(nil)
    }
}
