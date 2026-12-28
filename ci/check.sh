#!/bin/bash
# TEMPORARY: the same pages in three finishes over the same wallpaper.
python3 ci/fixture.py "$HOME"; mkdir -p ~/Library/Application\ Support/DevTally; swiftc -o /tmp/drive ci/drive.swift
mkdir -p ~/Projects/raster-engine/target/x; head -c 90000000 /dev/zero > ~/Projects/raster-engine/target/x/a
ls "/System/Library/Desktop Pictures" | head -40; defaults read com.apple.universalaccess reduceTransparency 2>&1 | tail -1
W=$(ls -S /System/Library/Desktop\ Pictures/*.heic | head -1); echo "wallpaper $W"
osascript -e "tell application \"System Events\" to tell every desktop to set picture to POSIX file \"$W\"" 2>&1; sleep 5
send(){ sips -s format jpeg -s formatOptions 70 --resampleWidth 1200 /tmp/$1.png --out /tmp/$1.jpg >/dev/null && echo "SHOT $1 $(base64 -i /tmp/$1.jpg | tr -d '\n')"; }
area(){ B=$(/tmp/drive | awk '/layer 0/{gsub(/[(),]/," "); print int($5-24)","int($6-24)","int($7+48)","int($8+48); exit}'); [ "${B:0:1}" = - ] && B=0,24,1024,744; screencapture -x -R$B /tmp/$1.png && send $1; }
sw_vers -productVersion
cat > /tmp/rt.swift <<'S'
import AppKit
print(NSWorkspace.shared.accessibilityDisplayShouldReduceTransparency)
S
swiftc -o /tmp/rt /tmp/rt.swift; echo "reduce transparency before: $(/tmp/rt)"
defaults write com.apple.universalaccess reduceTransparency -bool false; sudo defaults write com.apple.universalaccess reduceTransparency -bool false
killall universalaccessd cfprefsd Dock SystemUIServer 2>/dev/null; sleep 5; echo "after defaults: $(/tmp/rt)"
if [ "$(/tmp/rt)" = true ]; then
  open "x-apple.systempreferences:com.apple.Accessibility-Settings.extension?Seeing_Display"; sleep 25; screencapture -x /tmp/pane.png; send pane
  osascript <<'S'
tell application "System Events" to tell process "System Settings"
  repeat with e in (entire contents of window 1)
    try
      if (role of e is "AXCheckBox") and (value of attribute "AXIdentifier" of e contains "Transparency" or description of e contains "transparency" or name of e contains "transparency") then
        click e
        return "clicked"
      end if
    end try
  end repeat
  return "not found"
end tell
S
  sleep 3; echo "after clicking: $(/tmp/rt)"; osascript -e 'tell application "System Settings" to quit'
fi
for look in system clear solid; do for mode in dark light; do
osascript -e 'tell application "DevTally" to quit' 2>/dev/null; sleep 2
echo "{\"roots\":[\"$HOME/Projects\"],\"appearance\":\"$mode\",\"finish\":\"$look\"}" > ~/Library/Application\ Support/DevTally/config.json
open dist/DevTally.app; sleep 9; /tmp/drive 90 122 >/dev/null; sleep 6; area $look-$mode-status
/tmp/drive 90 66 >/dev/null; sleep 2; /tmp/drive 250 100 >/dev/null; sleep 5; area $look-$mode-detail
[ $look$mode != solidlight ] && { /tmp/drive 90 94 >/dev/null; sleep 11; area $look-$mode-cleaning; }
done; echo "cost $look:"; /tmp/drive 90 122 >/dev/null; sleep 3; top -l 3 -s 4 -stats command,cpu,mem | grep DevTally | tail -2; done
osascript -e 'tell application "DevTally" to quit'; defaults read -g | grep -i glass
open "x-apple.systempreferences:com.apple.Appearance-Settings.extension"; sleep 25; screencapture -x /tmp/system.png; send system
