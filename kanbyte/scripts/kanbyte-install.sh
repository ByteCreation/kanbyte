#!/usr/bin/env bash
# KanByte in-project installer (add-in-project-mode task 2.1; design D4).
#
# Scaffolds .kanbyte/ into a consuming project. Idempotent: re-running against
# an existing .kanbyte/ is the UPDATE path — app/ + VERSION replaced, config/ +
# state/ preserved, the storage anchor re-created, the wrapper regenerated.
#
# Usage:
#   kanbyte-install.sh <project-dir> [payload]
#
#   <project-dir>  the project to install kanbyte into (must exist).
#   [payload]      the app payload source:
#                    - a packaged payload dir (contains kanbyte + public/ +
#                      resources/views/ + prompts/ [+ VERSION] — from
#                      kanbyte-package.sh);
#                    - a packaged tarball (.tar.gz / .tgz);
#                    - the kanbyte SOURCE REPO (LOCAL-BUILD path: assembles
#                      target/release|debug/kanbyte + public/ +
#                      resources/views/ + prompts/ + a git-describe VERSION).
#                  Omitted: this script's own repo (local-build path).
#
# What it does (design D4):
#   1. copies the app/ payload (staged in a temp dir, replaced wholesale);
#   2. writes VERSION;
#   3. creates config/.env from the template ONCE (never overwritten) with a
#      GENERATED APP_KEY (`app/kanbyte key:generate --show` — prints without
#      changing .env) and the template's <SERVER_PORT> placeholders resolved;
#   4. mkdir -p state/logs state/app workspaces;
#   5. creates the storage anchor (ln -sfn ../state app/storage — design D2;
#      re-created EVERY run = the update path);
#   6. generates the wrapper .kanbyte/kanbyte (design D1) + chmod +x;
#   7. appends .kanbyte/ to the project's .gitignore if absent;
#   8. writes .kanbyte/README.md from the template;
#   9. prints next steps (port, URL, the settings/wizard note).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
APP_REPO="$(cd "$SCRIPT_DIR/.." && pwd)"
ENV_TEMPLATE="$APP_REPO/config/.kanbyte.env.example"
README_TEMPLATE="$APP_REPO/config/.kanbyte.README.example"

die() { echo "install: $*" >&2; exit 1; }

usage() {
    cat >&2 <<'EOF'
Usage: kanbyte-install.sh <project-dir> [payload]

  <project-dir>  the project to install kanbyte into (must exist).
  [payload]      the app payload source: a packaged payload dir (kanbyte +
                 public/ + resources/views/ + prompts/ [+ VERSION]), a
                 packaged tarball (.tar.gz/.tgz), or the kanbyte source repo
                 (local-build path). Omitted: this script's own repo
                 (local-build path).
EOF
    exit 1
}

if [ $# -lt 1 ] || [ $# -gt 2 ]; then usage; fi
PROJECT_DIR="$1"
PAYLOAD="${2:-$APP_REPO}"

[ -d "$PROJECT_DIR" ] || die "project dir does not exist: $PROJECT_DIR"
PROJECT_DIR="$(cd "$PROJECT_DIR" && pwd)"
KB="$PROJECT_DIR/.kanbyte"

# --- resolve the payload into $SRC (a dir with kanbyte + public/ + resources/views/ + prompts/)
STAGE="$(mktemp -d)"
trap 'rm -rf "$STAGE"' EXIT

VERSION=""
if [ -d "$PAYLOAD" ] && [ -f "$PAYLOAD/Cargo.toml" ]; then
    # LOCAL-BUILD path: assemble the payload from the source repo.
    BIN=""
    for cand in "$PAYLOAD/target/release/kanbyte" "$PAYLOAD/target/debug/kanbyte"; do
        if [ -x "$cand" ]; then BIN="$cand"; break; fi
    done
    [ -n "$BIN" ] || die "no kanbyte binary in $PAYLOAD — run 'cargo build' (release or debug) first"
    [ -f "$PAYLOAD/public/build/manifest.json" ] || die "frontend assets missing in $PAYLOAD — run 'npm run build' first"
    SRC="$STAGE/payload"
    mkdir -p "$SRC/resources"
    cp "$BIN" "$SRC/kanbyte"
    cp -a "$PAYLOAD/public" "$SRC/public"
    cp -a "$PAYLOAD/resources/views" "$SRC/resources/views"
    cp -a "$PAYLOAD/prompts" "$SRC/prompts"
    VERSION="$(git -C "$PAYLOAD" describe --tags --always 2>/dev/null || true)"
    [ -n "$VERSION" ] || die "cannot stamp VERSION: $PAYLOAD is not a git repo with commits"
    echo "payload: local build from $PAYLOAD (VERSION $VERSION)"
elif [ -d "$PAYLOAD" ] && [ -x "$PAYLOAD/kanbyte" ]; then
    # Packaged payload dir.
    SRC="$PAYLOAD"
    echo "payload: packaged dir $PAYLOAD"
elif [ -f "$PAYLOAD" ]; then
    # Packaged tarball: extract, then locate the payload root (top level or a
    # single wrapping dir).
    case "$PAYLOAD" in
        *.tar.gz|*.tgz) ;;
        *) die "not a tarball (.tar.gz/.tgz): $PAYLOAD" ;;
    esac
    EXTRACT="$STAGE/extract"
    mkdir -p "$EXTRACT"
    tar -xzf "$PAYLOAD" -C "$EXTRACT"
    if [ -x "$EXTRACT/kanbyte" ]; then
        SRC="$EXTRACT"
    else
        SUBS=()
        for entry in "$EXTRACT"/*; do
            [ -e "$entry" ] || continue
            SUBS+=("$entry")
        done
        if [ "${#SUBS[@]}" -eq 1 ] && [ -d "${SUBS[0]}" ] && [ -x "${SUBS[0]}/kanbyte" ]; then
            SRC="${SUBS[0]}"
        else
            die "tarball layout unrecognized (no kanbyte binary at top level or in a single wrapping dir)"
        fi
    fi
    echo "payload: tarball $PAYLOAD"
else
    die "payload source not found: $PAYLOAD"
fi

[ -x "$SRC/kanbyte" ] || die "payload has no kanbyte binary: $SRC"
[ -d "$SRC/public" ] || die "payload has no public/: $SRC"
[ -d "$SRC/resources/views" ] || die "payload has no resources/views/: $SRC"
[ -d "$SRC/prompts" ] || die "payload has no prompts/: $SRC"
if [ -z "$VERSION" ]; then
    [ -f "$SRC/VERSION" ] || die "payload has no VERSION stamp (package it with scripts/kanbyte-package.sh)"
    VERSION="$(tr -d '[:space:]' < "$SRC/VERSION")"
fi

# --- scaffold / update ------------------------------------------------------
if [ -d "$KB" ]; then
    echo "UPDATE: replacing app/ + VERSION; config/ + state/ preserved"
else
    echo "INSTALL: scaffolding .kanbyte/ into $PROJECT_DIR"
fi

# 1. app/ payload — replaced wholesale (the update path; the anchor inside it
#    is re-created in step 5 — design D2: the lifecycle owns the invariant).
rm -rf "$KB/app"
mkdir -p "$KB/app"
cp -a "$SRC/." "$KB/app/"

# 2. VERSION.
printf '%s\n' "$VERSION" > "$KB/VERSION"

# 3. config/.env — created ONCE, never overwritten (update path).
mkdir -p "$KB/config"
if [ ! -f "$KB/config/.env" ]; then
    [ -f "$ENV_TEMPLATE" ] || die "config template missing: $ENV_TEMPLATE"
    SERVER_PORT_VAL="$(sed -n 's/^SERVER_PORT="\(.*\)"$/\1/p' "$ENV_TEMPLATE")"
    SERVER_PORT_VAL="${SERVER_PORT_VAL:-8000}"
    sed "s|<SERVER_PORT>|${SERVER_PORT_VAL}|g" "$ENV_TEMPLATE" > "$KB/config/.env"
    # Generated APP_KEY — run from $KB (a neutral CWD: .kanbyte/ carries no
    # .env at that level, design D1 fix 2), so no host .env can leak in.
    APP_KEY_VAL="$(cd "$KB" && ./app/kanbyte key:generate --show)"
    [ -n "$APP_KEY_VAL" ] || die "key:generate --show produced no key"
    APP_KEY_VAL="$APP_KEY_VAL" awk '
        $0 == "APP_KEY=\"\"" { printf "APP_KEY=\"%s\"\n", ENVIRON["APP_KEY_VAL"]; next }
        { print }
    ' "$KB/config/.env" > "$KB/config/.env.tmp"
    mv "$KB/config/.env.tmp" "$KB/config/.env"
    echo "config: created config/.env (APP_KEY generated; SERVER_PORT $SERVER_PORT_VAL)"
else
    echo "config: config/.env preserved (update — never overwritten)"
fi

# 4. state dirs (state/app for Docker parity — a future key-file or
#    storage-adjacent use has its home; the in-project key lives in config/).
mkdir -p "$KB/state/logs" "$KB/state/app" "$KB/workspaces"

# 5. storage anchor (design D2) — re-created EVERY run = the update path.
ln -sfn ../state "$KB/app/storage"

# 6. wrapper (design D1 — order-safe, all absolute; generated, not copied:
#    static content, install owns the layout coupling).
cat > "$KB/kanbyte" <<'WRAPPER'
#!/usr/bin/env bash
# KanByte in-project wrapper (generated by scripts/kanbyte-install.sh — do not
# edit by hand; re-running install regenerates it). Design D1 — order-safe:
#
#   1. resolve the PROJECT ROOT (the directory CONTAINING .kanbyte/) to an
#      absolute path — one level up from this script's own location
#      (portable across project moves — no absolute path is baked anywhere;
#      NOTE: the design's first-draft literal ROOT formula was off by one
#      directory level — its $ROOT/.kanbyte/... path expressions require ROOT
#      = the project root, so the /.. is load-bearing; the 2026-12-23
#      adjudication + reconciliation record BOTH readings and the verified
#      resolution in the design's divergence note);
#   2. source config/.env into the process env (process env takes precedence
#      over the framework's CWD .env discovery on overlapping keys);
#   3. compute APP_BASE_PATH at runtime (anchors storage/, public/, resources/
#      + relative DATABASE_URL resolution onto .kanbyte/app);
#   4. cd "$ROOT/.kanbyte" — neutralize the framework's CWD .env discovery
#      (reviewer blocking fix 2): invoked from the project root, a host .env
#      there would otherwise leak every framework key the template doesn't set
#      (DB_CONNECTION, SESSION_DRIVER, CACHE_STORE, QUEUE_CONNECTION,
#      DB_WRITE_URL, ...); .kanbyte/ carries NO .env at that level — keep the
#      layout that way;
#   5. apply compiled migrations (idempotent — the Docker entrypoint
#      precedent), then exec the binary with the caller's arguments (serve,
#      and any other command, works).
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

set -a
. "$ROOT/.kanbyte/config/.env"
set +a

APP_BASE_PATH="$ROOT/.kanbyte/app"
export APP_BASE_PATH

cd "$ROOT/.kanbyte"

app/kanbyte migrate --force
exec app/kanbyte "$@"
WRAPPER
chmod +x "$KB/kanbyte"

# 7. .gitignore entry (the simple default; the VERSION-pin commit variant is
#    documented in docs/DEPLOYMENT.md, not the install default).
GITIGNORE="$PROJECT_DIR/.gitignore"
if [ ! -f "$GITIGNORE" ]; then
    printf '.kanbyte/\n' > "$GITIGNORE"
elif ! grep -qxF '.kanbyte/' "$GITIGNORE"; then
    # Ensure a trailing newline before appending.
    [ -n "$(tail -c1 "$GITIGNORE")" ] && printf '\n' >> "$GITIGNORE"
    printf '.kanbyte/\n' >> "$GITIGNORE"
fi

# 8. README (the D1 convention's home for agents working in that project).
[ -f "$README_TEMPLATE" ] || die "README template missing: $README_TEMPLATE"
cp "$README_TEMPLATE" "$KB/README.md"

# 9. next steps.
SERVER_PORT_VAL="$(sed -n 's/^SERVER_PORT="\(.*\)"$/\1/p' "$KB/config/.env")"
SERVER_PORT_VAL="${SERVER_PORT_VAL:-8000}"
echo
echo "KanByte installed at $KB"
echo "  version:  $VERSION"
echo "  run:      $KB/kanbyte serve"
echo "  url:      http://127.0.0.1:${SERVER_PORT_VAL}"
echo "  config:   $KB/config/.env  (framework infra + env-only secrets; APP_URL tracks SERVER_PORT — edit when overriding the port)"
echo "  settings: the first-start wizard owns them — serve, then the browser lands on /setup and collects the min set into $KB/kanbyte.env (the Settings page edits them after)"
echo "  agents:   TEST output → $KB/workspaces/<REF>/work/ ; PRODUCTION work → the project repo"
echo "  note:     live spawn is OFF (the wizard never flips it — opt in later via Settings → Developer); for agent API auth set KANBYTE_SEED_TOKEN in config/.env (env-only)"