// The menu bar icon: a voice wave inside brackets.

import AppKit
import SwiftUI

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
}

@MainActor
final class StatusBar: NSObject {
    static let shared = StatusBar()
    private var item: NSStatusItem?
    private let popover = NSPopover()
    private var shown: (Bool, Bool, String)?

    func setup() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        item.button?.target = self
        item.button?.action = #selector(toggle)
        self.item = item
        let host = NSHostingController(rootView: PopoverView().environmentObject(Core.shared).modifier(Themed()))
        host.sizingOptions = .preferredContentSize
        popover.contentViewController = host
        popover.behavior = .transient
        update()
    }

    func update() {
        guard let button = item?.button, let s = Core.shared.state else { return }
        // And the language of what the icon is called.
        let look = (s.ready, s.paused, s.ui)
        if shown.map({ $0 != look }) ?? true {
            shown = look
            button.image = Icon.make(crossed: !s.ready)
            button.appearsDisabled = s.paused
        }
    }

    @objc func toggle() {
        guard let button = item?.button else { return }
        if popover.isShown {
            popover.performClose(nil)
        } else {
            Core.shared.refresh()
            Core.shared.tip = Core.shared.state?.tip?.id
            NSApp.activate(ignoringOtherApps: true)
            popover.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
            popover.contentViewController?.view.window?.makeKey()
        }
    }

    func close() {
        popover.performClose(nil)
    }
}
