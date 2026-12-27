#!/bin/bash
# TEMPORARY: opens the app on the runner, walks through it and prints screenshots as base64.
mkdir -p ~/Projects && git clone -q "https://github.com/$GITHUB_REPOSITORY" ~/Projects/devtally
mkdir -p ~/Projects/web/node_modules/x ~/Library/Application\ Support/DevTally
echo '{}' > ~/Projects/web/package.json; head -c 30000000 /dev/urandom > ~/Projects/web/node_modules/x/a
git config --global user.email noreply@anthropic.com
echo "{\"roots\":[\"$HOME/Projects\"],\"appearance\":\"${LOOK:-light}\"}" > ~/Library/Application\ Support/DevTally/config.json
swiftc -o /tmp/drive ci/drive.swift
open dist/DevTally.app; sleep 14
shot(){ screencapture -x /tmp/$1.png && sips -s format jpeg -s formatOptions 60 --resampleWidth 1500 /tmp/$1.png --out /tmp/$1.jpg >/dev/null && echo "SHOT $1 $(base64 -i /tmp/$1.jpg | tr -d '\n')"; }
/tmp/drive; pgrep -lx DevTally || ls ~/Library/Logs/DiagnosticReports; shot 1-projects
osascript -e 'tell application "System Events" to tell process "DevTally" to get name of every window' 2>&1 | head -3
/tmp/drive 90 94; sleep 14; shot 2-second-row
/tmp/drive 90 122; sleep 8; shot 3-third-row
/tmp/drive 90 66; sleep 2; /tmp/drive 260 100; sleep 5; shot 4-detail
osascript -e 'tell application "System Events" to keystroke "," using command down' 2>&1; sleep 4; shot 5-settings
osascript -e 'tell application "DevTally" to quit'; sleep 2; pgrep -lx DevTally || echo "quit cleanly"
log show --last 3m --predicate 'process == "DevTally" AND messageType >= 16' --style compact 2>/dev/null | cut -c1-200 | tail -8
