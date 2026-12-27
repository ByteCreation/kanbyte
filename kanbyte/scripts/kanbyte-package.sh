#!/usr/bin/env bash
# KanByte release packager (add-in-project-mode task 1.1; design D3).
#
# Builds a self-contained .kanbyte/app/ payload from the source repo:
# cargo build --release + npm ci + npm run build → a staging dir holding the
# kanbyte binary, public/ (incl. build/), resources/views/, prompts/ (the
# stock stage prompt files — the manual restore source), and VERSION
# (git describe). The payload needs NEITHER the source repo NOR a build
# toolchain at runtime (migrations are compiled into the binary; the views are
# copied exactly as the Dockerfile does).
#
# Usage:
#   kanbyte-package.sh [--output <dir>] [--tarball]
#
#   --output <dir>  staging dir (default: <app-repo>/dist/kanbyte-app)
#   --tarball       also write <output>.tar.gz next to the staging dir
#
# REFUSES a dirty tree (design D3 — the --dirty guard): a release stamp must
# be clean. There is deliberately no --allow-dirty flag. Tag releases when
# convenient: with 0 tags today, git describe stamps a bare commit hash — fine
# as an immutable pin (docs/DEPLOYMENT.md).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
APP_REPO="$(cd "$SCRIPT_DIR/.." && pwd)"

die() { echo "package: $*" >&2; exit 1; }

usage() {
    cat >&2 <<'EOF'
Usage: kanbyte-package.sh [--output <dir>] [--tarball]

  --output <dir>  staging dir (default: <app-repo>/dist/kanbyte-app)
  --tarball       also write <output>.tar.gz next to the staging dir
EOF
    exit 1
}

OUT="$APP_REPO/dist/kanbyte-app"
TARBALL=0

while [ $# -gt 0 ]; do
    case "$1" in
        --output)   [ $# -ge 2 ] || usage; OUT="$2"; shift 2 ;;
        --output=*) OUT="${1#--output=}"; shift ;;
        --tarball)  TARBALL=1; shift ;;
        -h|--help)  usage ;;
        *)          die "unknown argument: $1" ;;
    esac
done

cd "$APP_REPO"

# --- dirty guard (design D3) ------------------------------------------------
git rev-parse --git-dir >/dev/null 2>&1 || die "not inside a git repo — cannot stamp a release"
if [ -n "$(git status --porcelain)" ]; then
    die "refusing to package a DIRTY tree (design D3): a release stamp must be clean. Commit or stash your changes and re-run. (No --allow-dirty flag exists by design.)"
fi

VERSION="$(git describe --tags --always)"

# --- builds ------------------------------------------------------------------
cargo build --release
npm ci
npm run build

[ -x target/release/kanbyte ] || die "release binary missing: target/release/kanbyte"
[ -f public/build/manifest.json ] || die "frontend build produced no manifest: public/build/manifest.json"

# --- stage the payload -------------------------------------------------------
rm -rf "$OUT"
mkdir -p "$OUT/resources"
cp target/release/kanbyte "$OUT/kanbyte"
cp -a public "$OUT/public"
cp -a resources/views "$OUT/resources/views"
cp -a prompts "$OUT/prompts"
printf '%s\n' "$VERSION" > "$OUT/VERSION"

if [ "$TARBALL" = 1 ]; then
    OUT_PARENT="$(cd "$(dirname "$OUT")" && pwd)"
    OUT_BASE="$(basename "$OUT")"
    tar -C "$OUT_PARENT" -czf "${OUT}.tar.gz" "$OUT_BASE"
    echo "tarball: ${OUT}.tar.gz"
fi

echo "payload: $OUT"
echo "VERSION: $VERSION"
du -sh "$OUT" | awk '{print "size:    " $1}'
echo "self-contained: binary + public/ (incl. build/) + resources/views/ + prompts/ — no source repo or toolchain needed at runtime."