#!/usr/bin/env bash
# Packages target/*-jar-with-dependencies.jar as an app with its own icon and Java runtime, into the given folder.
# Needs JDK 17 or newer. Usage: packaging/package.sh dist
set -euo pipefail
cd "$(dirname "$0")/.."
out=${1:?output folder}
version=$(sed -n 's/.*VERSION = "\(.*\)";/\1/p' src/main/java/ninjabrainbot/Main.java)
name="Ninjabrain Bot Fixed"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir -p "$out" "$work/input"
cp target/*-jar-with-dependencies.jar "$work/input/ninjabrainbot.jar"

case "$(uname -s)" in
  Darwin) icon=packaging/icon.icns; type=dmg ;;
  MINGW* | MSYS*) icon=packaging/icon.ico; type=app-image ;;
  *) echo "Use the jar on this system" >&2; exit 1 ;;
esac

# jpackage only takes numeric versions
jpackage --type "$type" --name "$name" --app-version "${version%%-*}" --vendor "MartyJRE" \
  --input "$work/input" --main-jar ninjabrainbot.jar --main-class ninjabrainbot.Main --icon "$icon" --dest "$work/output" \
  --add-modules java.desktop,java.logging,java.management,java.prefs,jdk.crypto.ec,jdk.httpserver,jdk.unsupported,jdk.accessibility

if [[ $type == dmg ]]; then
  mv "$work/output"/*.dmg "$out/ninjabrain-bot-$version-macos-$(uname -m).dmg"
else
  cp LICENSE "$work/output/$name/"
  (cd "$work/output" && 7z a -tzip package.zip "$name" > /dev/null)
  mv "$work/output/package.zip" "$out/ninjabrain-bot-$version-windows-x64.zip"
fi
