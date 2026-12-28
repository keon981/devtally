#!/bin/bash
# TEMPORARY: the same pages in three finishes over the same wallpaper.
python3 ci/fixture.py "$HOME"; mkdir -p ~/Library/Application\ Support/DevTally; swiftc -o /tmp/drive ci/drive.swift
mkdir -p ~/Projects/raster-engine/target/x; head -c 90000000 /dev/zero > ~/Projects/raster-engine/target/x/a
ls "/System/Library/Desktop Pictures" | head -40; defaults read com.apple.universalaccess reduceTransparency 2>&1 | tail -1
W=$(ls -S /System/Library/Desktop\ Pictures/*.heic | head -1); echo "wallpaper $W"
osascript -e "tell application \"System Events\" to tell every desktop to set picture to POSIX file \"$W\"" 2>&1; sleep 5
send(){ sips -s format jpeg -s formatOptions 70 --resampleWidth 1200 /tmp/$1.png --out /tmp/$1.jpg >/dev/null && echo "SHOT $1 $(base64 -i /tmp/$1.jpg | tr -d '\n')"; }
area(){ B=$(/tmp/drive | awk '/layer 0/{gsub(/[(),]/," "); print int($5-24)","int($6-24)","int($7+48)","int($8+48); exit}'); [ "${B:0:1}" = - ] && B=0,24,1024,744; screencapture -x -R$B /tmp/$1.png && send $1; }
for look in flat frost glass; do for mode in light dark; do
osascript -e 'tell application "DevTally" to quit' 2>/dev/null; sleep 2
echo "{\"roots\":[\"$HOME/Projects\"],\"appearance\":\"$mode\"}" > ~/Library/Application\ Support/DevTally/config.json
open dist/DevTally.app --args -look $look; sleep 9; /tmp/drive 90 122 >/dev/null; sleep 7; area $look-$mode-status
/tmp/drive 90 66 >/dev/null; sleep 2; /tmp/drive 250 100 >/dev/null; sleep 6; area $look-$mode-detail
/tmp/drive 90 94 >/dev/null; sleep 11; area $look-$mode-cleaning
done; done; echo "cost:"; top -l 3 -s 4 -stats command,cpu,mem | grep DevTally
