#!/usr/bin/env bash
# Build the native stable release on the Mac that will supply the artifact.
set -euo pipefail
cd "$(dirname "$0")/.."
publish=false
allow_local_build=false
for arg in "$@"; do
  case "$arg" in
    --publish) publish=true ;;
    --allow-local-build) allow_local_build=true ;;
    *) echo "Usage: $0 --allow-local-build [--publish]" >&2; exit 2 ;;
  esac
done
# A full local release build pins every core for a long time and is easy to
# start by accident. Builds go through GitHub Actions (the github-build-install
# flow); this script runs only when that is explicitly overridden.
if [[ $allow_local_build != true ]]; then
  cat >&2 <<'EOF'
Refusing to run a full local release build.
Build in the cloud instead: the github-build-install flow runs
.github/workflows/macos-native.yml and installs the verified artifact.
To build on this Mac anyway, rerun with --allow-local-build.
EOF
  exit 3
fi
[[ "$(uname -s)" == Darwin ]] || { echo 'Run on macOS.' >&2; exit 1; }
if [[ $publish == true && -n "$(git status --porcelain)" ]]; then
  echo 'Publish from a clean release commit.' >&2
  exit 1
fi

version=$(node -p "require('./package.json').version")
export MONOCODE_NATIVE_VERSION="$version"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/crates/monocode-gpui/target}"
node scripts/build-native.mjs
app="$CARGO_TARGET_DIR${CARGO_BUILD_TARGET:+/$CARGO_BUILD_TARGET}/release/Monocode Native.app"
binary="$app/Contents/MacOS/monocode-gpui"
plist_version=$(plutil -extract CFBundleShortVersionString raw "$app/Contents/Info.plist")
if [[ "$plist_version" != "$version" || "$("$binary" --version)" != "Monocode Native $version" ]]; then
  echo "Expected native app version $version." >&2
  exit 1
fi
codesign --verify --deep --strict "$app"

mkdir -p dist
work=$(mktemp -d "$PWD/dist/.macos-XXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/image"
ditto "$app" "$work/image/Monocode Native.app"
ln -s /Applications "$work/image/Applications"
dmg="dist/Workbench-$version-$(lipo -archs "$binary").dmg"
hdiutil create -fs HFS+ -format UDZO -volname "Workbench $version" \
  -srcfolder "$work/image" "$work/release.dmg"
hdiutil verify "$work/release.dmg"
mv -f "$work/release.dmg" "$dmg"
echo "DMG: $dmg"

if [[ $publish == true ]]; then
  repo=DarkHorse2007111/workbench
  tag="workbench-v$version"
  gh auth status --hostname github.com
  git push origin "HEAD:refs/tags/$tag"
  gh release create "$tag" "$dmg" --repo "$repo" --verify-tag \
    --title "工作台 $version" --generate-notes
fi
