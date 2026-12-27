import CoreGraphics; import Foundation
// drive.swift x y  -> clicks inside DevTally's window; always prints its window id and bounds
func click(_ p: CGPoint) {
  for t in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)!.post(tap: .cghidEventTap); usleep(80000) }
}
if CommandLine.arguments.count == 4 { click(CGPoint(x: Double(CommandLine.arguments[2])!, y: Double(CommandLine.arguments[3])!)); exit(0) }
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
for w in list where (w[kCGWindowOwnerName as String] as? String) == "DevTally" {
  let b = CGRect(dictionaryRepresentation: w[kCGWindowBounds as String] as! CFDictionary)!
  print("window", w[kCGWindowNumber as String]!, "layer", w[kCGWindowLayer as String]!, b)
  if b.height > 300 {
    if CommandLine.arguments.count == 3 {
      let p = CGPoint(x: b.minX + Double(CommandLine.arguments[1])!, y: b.minY + Double(CommandLine.arguments[2])!)
      for t in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)!.post(tap: .cghidEventTap); usleep(80000) }
    }
    break
  }
}
