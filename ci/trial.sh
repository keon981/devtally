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
for look in dark light; do for edge in default hard soft hidden; do
osascript -e 'tell application "DevTally" to quit' 2>/dev/null; sleep 2
sed -i '' "s/\"appearance\":[^,}]*/\"appearance\": \"$look\"/" ~/Library/Application\ Support/DevTally/config.json
open dist/DevTally.app --args -edge $edge; sleep 7; /tmp/drive 90 94 >/dev/null; sleep 9; win $look-$edge
done; done
/tmp/drive 90 66; sleep 2; /tmp/drive 250 100; sleep 5; win detail; sysctl -n machdep.cpu.brand_string
/tmp/drive 90 122; sleep 6; win status
