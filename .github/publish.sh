#!/usr/bin/env bash
# Puts a built program where the app looks for new versions (docs/decisions/0014-updates.md).
# publish.sh <program> <channel> <commit>
set -euo pipefail
program=$1 channel=$2 commit=$3
release="build-$channel"
file="video_app-${commit:0:12}.exe"
mkdir -p out
cp "$program" "out/$file"

# The first line of every commit, in plain words: no code names in front and no tags for machines.
git log --no-merges -60 --format='%H%x09%ct%x09%s' "$commit" |
  sed -E 's/^([^\t]*\t[^\t]*\t)[a-z0-9_-]+(\([^)]*\))?: /\1/; s/ *\[(skip ci|ci skip)\]//' |
  jq -R 'split("\t") | {commit: .[0], made: (.[1] | tonumber), words: .[2]}' |
  jq -s --arg commit "$commit" --arg file "$file" --arg sha256 "$(sha256sum "out/$file" | cut -d' ' -f1)" \
    --argjson bytes "$(stat -c %s "out/$file")" '{commit: $commit, file: $file, bytes: $bytes, sha256: $sha256, notes: .}' \
    > out/build.json
if [ -n "${ONLY_LOOK:-}" ]; then exit; fi

gh release view "$release" > /dev/null 2>&1 ||
  gh release create "$release" --prerelease --target "$commit" --title "$release" --notes "The newest build. The app fetches it by itself."
# The program first: the description must never point at something that is not there.
gh release upload "$release" "out/$file" --clobber
gh release upload "$release" out/build.json --clobber
# The one before stays a while, for an app that is fetching it now.
gh release view "$release" --json assets --jq '.assets | map(select(.name | endswith(".exe"))) | sort_by(.createdAt) | .[:-2][].name' |
  while read -r old; do gh release delete-asset "$release" "$old" --yes; done
