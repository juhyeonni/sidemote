#!/bin/sh
# Installs the app in /Applications and starts it at login. --remove undoes both.
set -e
cd "$(dirname "$0")"
id=com.juhyeonni.phone-trackpad
app="/Applications/Phone Trackpad.app"
agent="$HOME/Library/LaunchAgents/$id.plist"
domain="gui/$(id -u)"

if [ "$1" = --remove ]; then
  launchctl bootout "$domain/$id" 2>/dev/null || true
  rm -rf "$agent" "$app"
  echo "Removed"
  exit
fi

# Build first, so that a failure leaves the running app alone.
./bundle.sh
launchctl bootout "$domain/$id" 2>/dev/null || true
pkill -f "Phone Trackpad.app/Contents/MacOS/phone-trackpad" || true
rm -rf "$app"
cp -R "dist/Phone Trackpad.app" "$app"
mkdir -p "$(dirname "$agent")"
sed "s|@APP@|$app|" macos/agent.plist > "$agent"
sleep 1
launchctl bootstrap "$domain" "$agent"
echo "Installed. It starts at login and is running now."
