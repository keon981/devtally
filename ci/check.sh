#!/bin/bash
# TEMPORARY: screenshots of the contribution calendar.
python3 ci/fixture.py "$HOME"; mkdir -p ~/Library/Application\ Support/DevTally; swiftc -o /tmp/drive ci/drive.swift
send(){ sips -s format jpeg -s formatOptions 80 /tmp/$1.png --out /tmp/$1.jpg >/dev/null && echo "SHOT $1 $(base64 -i /tmp/$1.jpg | tr -d '\n')"; }
win(){ screencapture -x -o -l$(/tmp/drive | awk '/layer 0/{print $2; exit}') /tmp/$1.png && send $1; }
for look in light dark; do
osascript -e 'tell application "DevTally" to quit' 2>/dev/null; sleep 2
echo "{\"roots\":[\"$HOME/Projects\"],\"appearance\":\"$look\"}" > ~/Library/Application\ Support/DevTally/config.json
open dist/DevTally.app; sleep 10; /tmp/drive; win $look-list; /tmp/drive 250 100; sleep 6; win $look-detail
done
date; swift - <<'S'
import CoreGraphics
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
let w = list.first { ($0[kCGWindowOwnerName as String] as? String) == "DevTally" && ($0[kCGWindowLayer as String] as? Int) == 0 }!
let b = CGRect(dictionaryRepresentation: w[kCGWindowBounds as String] as! CFDictionary)!
CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: CGPoint(x: b.minX + 700, y: b.minY + 270), mouseButton: .left)!.post(tap: .cghidEventTap)
S
sleep 2; win hover; pgrep -lx DevTally
