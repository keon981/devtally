#!/bin/bash
# Opens the bundled app on the runner, walks through the pages and prints screenshots as base64.
mkdir -p ~/Projects && git clone -q "https://github.com/$GITHUB_REPOSITORY" ~/Projects/devtally
mkdir -p ~/Projects/web/node_modules/x ~/Library/Application\ Support/DevTally
echo '{}' > ~/Projects/web/package.json; head -c 30000000 /dev/urandom > ~/Projects/web/node_modules/x/a
echo "{\"roots\":[\"$HOME/Projects\"],\"emails\":[\"noreply@anthropic.com\"],\"appearance\":\"dark\"}" > ~/Library/Application\ Support/DevTally/config.json
swiftc -o /tmp/drive ci/drive.swift
open dist/DevTally.app; sleep 12
shot(){ screencapture -x /tmp/$1.png && sips -s format jpeg -s formatOptions 55 --resampleWidth 1500 /tmp/$1.png --out /tmp/$1.jpg >/dev/null && echo "SHOT $1 $(base64 -i /tmp/$1.jpg | tr -d '\n')"; }
/tmp/drive; pgrep -lx DevTally; shot projects
/tmp/drive 600 190; sleep 4; shot detail
/tmp/drive 90 122; sleep 12; shot cleaning
/tmp/drive 90 157; sleep 8; shot status
osascript -e 'tell application "DevTally" to quit'; sleep 2; pgrep -lx DevTally || echo "quit cleanly"
ls -t ~/Library/Logs/DiagnosticReports 2>/dev/null | grep -i devtally; log show --last 3m --predicate 'process == "DevTally" AND messageType >= 16' --style compact 2>/dev/null | tail -15
