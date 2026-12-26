#!/bin/zsh
# Tells the version of the app; `./version.sh patch`, `minor` or `major` raises that part of it first
set -e
cd "${0:a:h}"
now=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
if [[ -n "$1" ]]; then
  parts=(${(s:.:)now})
  case "$1" in
    major) new="$((parts[1] + 1)).0.0" ;;
    minor) new="$parts[1].$((parts[2] + 1)).0" ;;
    patch) new="$parts[1].$parts[2].$((parts[3] + 1))" ;;
    *) echo "patch, minor or major" >&2; exit 2 ;;
  esac
  sed -i '' "1,/^version = /s/^version = \".*\"/version = \"$new\"/" Cargo.toml
  # The same in the lock file, right after the name
  sed -i '' "/^name = \"mix-planner\"$/{n;s/.*/version = \"$new\"/;}" Cargo.lock
  now=$new
fi
echo "$now"
