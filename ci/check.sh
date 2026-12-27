#!/bin/bash
# Opens the bundled app on the runner, walks through the pages and prints screenshots as base64.
mkdir -p ~/Projects && git clone -q "https://github.com/$GITHUB_REPOSITORY" ~/Projects/devtally
mkdir -p ~/Projects/web/node_modules/x ~/Library/Application\ Support/DevTally
echo '{}' > ~/Projects/web/package.json; head -c 30000000 /dev/urandom > ~/Projects/web/node_modules/x/a
echo "{\"roots\":[\"$HOME/Projects\"],\"emails\":[\"noreply@anthropic.com\"],\"appearance\":\"dark\"}" > ~/Library/Application\ Support/DevTally/config.json
swiftc -o /tmp/drive ci/drive.swift
open dist/DevTally.app; sleep 12
shot(){ screencapture -x /tmp/$1.png && sips -s format jpeg -s formatOptions 55 --resampleWidth 1500 /tmp/$1.png --out /tmp/$1.jpg >/dev/null && echo "SHOT $1 $(base64 -i /tmp/$1.jpg | tr -d '\n')"; }
/tmp/drive; pgrep -lx DevTally
/tmp/drive 90 101; sleep 45; shot cleaning
/tmp/drive 90 64; sleep 25
P=$(pgrep -x DevTally); echo "idle, project page:"; top -l 3 -s 5 -stats pid,command,cpu,mem | grep -E "DevTally|WebKit|CPU usage"
/tmp/drive 90 136; sleep 5; echo "status page:"; top -l 3 -s 5 -stats pid,command,cpu,mem | grep -E "DevTally|WebKit|CPU usage"
/tmp/drive 763 -17; sleep 2; shot menu; /tmp/drive 500 400; sleep 1
/tmp/drive 14 16; sleep 2; echo "closed: windows=[$(/tmp/drive | grep 'layer 0')] process=$(pgrep -x DevTally)"
echo "hidden:"; top -l 3 -s 5 -stats pid,command,cpu,mem | grep -E "DevTally|CPU usage"
open dist/DevTally.app; sleep 3; echo "reopened: windows=[$(/tmp/drive | grep 'layer 0')] process=$(pgrep -x DevTally)"
osascript -e 'tell application "DevTally" to quit'; sleep 2; pgrep -lx DevTally || echo "quit cleanly"
ls -t ~/Library/Logs/DiagnosticReports 2>/dev/null | grep -i devtally; log show --last 3m --predicate 'process == "DevTally" AND messageType >= 16' --style compact 2>/dev/null | tail -4
