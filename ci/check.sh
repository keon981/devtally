#!/bin/bash
# TEMPORARY: opens the app on the runner, walks through it and prints screenshots as base64.
mkdir -p ~/Projects && git clone -q "https://github.com/$GITHUB_REPOSITORY" ~/Projects/devtally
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
for i in 1 2; do A=$(now); open dist/DevTally.app; until /tmp/drive | grep -q "layer 0"; do sleep 0.05; done; echo "launch $i: window after $(echo "$(now) - $A" | bc)s"; sleep 6; [ $i = 1 ] && { osascript -e 'tell application "DevTally" to quit'; sleep 2; }; done
lsappinfo info -only ApplicationType,LSDisplayName "$(lsappinfo find LSDisplayName=DevTally | head -1)"; screencapture -x /tmp/0-screen.png; send 0-screen 1500
sleep 15; win 1-projects; usage "projects page, idle"
/tmp/drive 90 122; sleep 6; usage "status page"; win 2-status
/tmp/drive 90 94; sleep 12; /tmp/drive 976 29; sleep 2; win 3-suggested
/tmp/drive 1000 678; sleep 2; win 4-confirm; ax "key code 53"; sleep 1
ax 'click button "取消選取" of group 1 of window 1' >/dev/null; /tmp/drive 976 29; /tmp/drive 224 123; sleep 1
echo "before: $(ls ~/Projects/web)"; win 5-picked
/tmp/drive 90 66; sleep 2; ax "click menu bar item 1 of menu bar 2"; sleep 2; screencapture -x /tmp/6-panel.png; send 6-panel 1500; ax "key code 53"; sleep 1
ax "click button 1 of window 1"; sleep 2; echo "closed: windows=[$(/tmp/drive | grep 'layer 0')] process=$(pgrep -x DevTally)"; usage "closed"
open dist/DevTally.app; sleep 3; echo "reopened from Dock: [$(/tmp/drive | grep 'layer 0')]"
osascript -e 'tell application "DevTally" to quit'; sleep 2; pgrep -lx DevTally || echo "quit cleanly"; ls ~/Library/Logs/DiagnosticReports | grep -i devtally
