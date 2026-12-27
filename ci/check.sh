#!/bin/bash
# TEMPORARY: opens the app on the runner, walks through it and prints screenshots as base64.
lipo -archs dist/DevTally.app/Contents/MacOS/DevTally; ls -la dist; mkdir -p ~/Projects && git clone -q "https://github.com/$GITHUB_REPOSITORY" ~/Projects/devtally
mkdir -p ~/Projects/web/node_modules/x ~/Library/Application\ Support/DevTally
echo '{}' > ~/Projects/web/package.json; head -c 30000000 /dev/urandom > ~/Projects/web/node_modules/x/a
git config --global user.email noreply@anthropic.com
echo "{\"roots\":[\"$HOME/Projects\"],\"appearance\":\"dark\"}" > ~/Library/Application\ Support/DevTally/config.json
swiftc -o /tmp/drive ci/drive.swift
send(){ sips -s format jpeg -s formatOptions 65 --resampleWidth ${2:-1300} /tmp/$1.png --out /tmp/$1.jpg >/dev/null && echo "SHOT $1 $(base64 -i /tmp/$1.jpg | tr -d '\n')"; }
win(){ screencapture -x -o -l$(/tmp/drive | awk '/layer 0/{print $2; exit}') /tmp/$1.png && send $1; }
ax(){ osascript -e "tell application \"System Events\" to tell process \"DevTally\" to $1" 2>&1 | cut -c1-200; }
usage(){ echo "usage $1:"; top -l 4 -s 4 -stats pid,command,cpu,mem | grep DevTally | tail -3; }
now(){ perl -MTime::HiRes=time -e 'printf "%.2f\n", time'; }
osascript -e 'tell application "DevTally" to quit'; sleep 2
A=$(now); open dist/DevTally.app; until /tmp/drive | grep -q "layer 0"; do sleep 0.05; done; echo "launch: window after $(echo "$(now) - $A" | bc)s"; sleep 8
screencapture -x /tmp/0-screen.png; send 0-screen 1500; usage "projects page, idle"
/tmp/drive 90 94; sleep 14; win 1a-cleaning; /tmp/drive 221 120; sleep 2; win 1-picked; /tmp/drive 1023 680; sleep 2; win 2-confirm
echo "before: $(ls ~/Projects/web | tr '\n' ' ') trash: $(ls ~/.Trash | tr '\n' ' ')"; /tmp/drive 704 390; sleep 4
echo "after: $(ls ~/Projects/web | tr '\n' ' ') trash: $(ls ~/.Trash | tr '\n' ' ')"; win 3-outcome
/tmp/drive 90 122; sleep 5; usage "status page"; /tmp/drive 90 66; sleep 1; /tmp/drive 250 100; sleep 5; win 4-detail
/tmp/drive 24 24; sleep 2; echo "closed: windows=[$(/tmp/drive | grep 'layer 0')] process=$(pgrep -x DevTally)"; usage "closed"
open dist/DevTally.app; sleep 3; echo "reopened from Dock: [$(/tmp/drive | grep 'layer 0')]"
/tmp/drive 24 24; sleep 2; ax "click menu bar item 1 of menu bar 2"; sleep 2; screencapture -x /tmp/5-panel.png; send 5-panel 1500; /tmp/drive abs 1512 256; sleep 3; echo "reopened from menu bar: [$(/tmp/drive | grep 'layer 0')]"
osascript -e 'tell application "DevTally" to quit'; sleep 2; pgrep -lx DevTally || echo "quit cleanly"; ls ~/Library/Logs/DiagnosticReports | grep -i devtally; true
