# Deployment

Kanbyte ships as a single container image: nginx front listener + Laravel
Rust binary under supervisord, with SQLite on a portable named volume
(build plan A3; design decisions 10 + 12). Every host-specific value is
environment-driven — see `.env.example` for the full list (listen ports,
container overrides, data volume paths). No workstation-specific paths
exist in code, configs, or the Dockerfile. The app's RUNTIME settings live
in the `kanbyte.env` settings file, not the environment (see the Settings
paragraph below).

## Requirements

- Any Docker-capable host (dev laptop, server, CI) with Docker Engine and
  BuildKit (`docker buildx`).
- For a different CPU architecture than the build host: QEMU binfmt
  (`docker run --privileged --rm tonistiigi/binfmt --install all`) so
  `docker buildx build --platform linux/arm64` works under emulation.

## Deploy on this host (compose)

```sh
cp .env.example .env        # dev config only; compose never reads it into the container
docker compose up -d --build
curl -i http://127.0.0.1:8080/up   # expect 200
```

Defaults bind the published port to `127.0.0.1:8080`. Override per host with
the `KANBYTE_`-prefixed variables (read from the shell or a gitignored
`.env` next to `docker-compose.yml` — never from the app's `.env`):

| Variable | Default | Meaning |
| --- | --- | --- |
| `KANBYTE_BIND` | `127.0.0.1` | Interface the published port binds to (`0.0.0.0` for network reach) |
| `KANBYTE_PORT` | `8080` | Host-side published port |
| `KANBYTE_APP_URL` | `http://127.0.0.1:8080` | Must match the Host header the app receives (the framework's TrustHosts middleware rejects mismatches with a 400 in production; the port is ignored) |
| `KANBYTE_APP_KEY` | *(empty)* | Empty = the entrypoint generates a key once and persists it on the storage volume |
| `KANBYTE_DATABASE_URL` | `sqlite://storage/app/database.sqlite?...` | Database location; the relative default resolves onto the named volume |
| `KANBYTE_ENV` | *(empty — CWD discovery)* | Settings-file path override; set it to a path on the storage volume (e.g. `/app/storage/kanbyte.env`) so `kanbyte.env` survives container replacement — the same treatment as the database |

The table above is deployment-level: those values stay environment-owned. The
app's RUNTIME settings (theme, live spawn, the OpenCode endpoint + model, the
timeout pair, high thinking, the API base, herdr bin) live in the SETTINGS
FILE `kanbyte.env` (add-file-driven-config D4 — the db-override layer and the
settings env tier retired): CWD-relative discovery — the container's CWD is
the app root `/app`, so the file defaults to `/app/kanbyte.env`. The Settings
page (`/settings`, gear on the board header) writes the file through the
parity endpoints (`PUT /api/settings/{key}`; `DELETE /api/settings/{key}`
clears an entry back to the built-in default) — entries resolve file →
default, served with source badges `file`/`default`/`env`; see docs/AGENT_API.md
§3.7. The process-env settings keys (`.env.example`'s `KANBYTE_LIVE_SPAWN`,
`OPENCODE_MODEL`, …) seed the file ONCE at first start (the missing-file
migration), after which the file is the single source of truth. The env-only
secrets (`OPENCODE_PASSWORD`, `KANBYTE_SEED_TOKEN`) stay environment-owned,
are never served, and are never seeded into the file (design D5).

**Config persistence in the container**: the default `/app/kanbyte.env` sits
on the container filesystem — EPHEMERAL (a container replacement loses it;
the next boot re-runs the first-start wizard). Same treatment as the
database: compose passes `KANBYTE_ENV` through (the `KANBYTE_`-prefixed
override pattern above) — set it to a path on the `kanbyte-data` volume,
e.g. `KANBYTE_ENV=/app/storage/kanbyte.env`, and settings survive container
replacement (back up = volume snapshot, together with the db).

## Deploy to a DIFFERENT host (documented procedure)

Host portability scenario 1 (build plan §9; platform-and-testing R5): the
same image runs on another Docker host with its own env config, starting
and serving WITHOUT workstation-specific configuration. This is env/config
only — no code changes. Per the single-host constraint this procedure is
documented, not executed here.

1. **Get the image onto the target host.** Either build there from the
   repo (arch-agnostic Dockerfile — no platform pinning, no arch-specific
   steps):

   ```sh
   git clone <repo> kanbyte && cd kanbyte
   docker buildx build --platform linux/$(uname -m | sed 's/x86_64/amd64/') -t kanbyte:latest --load .
   ```

   or transfer the built image:

   ```sh
   # build host
   docker save kanbyte:latest | gzip > kanbyte.tar.gz
   # target host
   gunzip -c kanbyte.tar.gz | docker load
   ```

2. **Set the host's env config** (no code edits):

   ```sh
   export KANBYTE_BIND=0.0.0.0            # or 127.0.0.1 for loopback-only
   export KANBYTE_PORT=8080               # any free port
   export KANBYTE_APP_URL="http://<target-host>:${KANBYTE_PORT}"
   # Optional: KANBYTE_APP_KEY, KANBYTE_DATABASE_URL, KANBYTE_ENV
   ```

3. **Start and verify:**

   ```sh
   docker compose up -d kanbyte
   curl -i "http://<target-host>:${KANBYTE_PORT}/up"   # expect 200
   ```

   Expected outcome: nginx serves the Inertia UI through the proxy, the app
   binary boots behind it, migrations run on first boot, the SQLite database
   lands on the `kanbyte-data` named volume (survives container replacement;
   back up = volume snapshot, rollback = redeploy pinned image), and the
   first start runs the settings wizard (`/setup`) — point `KANBYTE_ENV` at
   the volume to keep `kanbyte.env` across container replacements. If the
   app returns 400, `KANBYTE_APP_URL` does not match the Host header used to
   reach it — fix the variable, not the code.

## Arch-agnostic build (scenario 2)

The Dockerfile is arch-agnostic: every base image is multi-arch and no
stage pins a platform. Build for another architecture with QEMU:

```sh
docker buildx build --platform linux/arm64 -t kanbyte:arm64 --load .
```

Run it on any arm64 (or emulated) host exactly as above.

## In-project (.kanbyte/) deployment

The second supported deployment shape (add-in-project-mode): a consuming
project carries kanbyte in a hidden `.kanbyte/` vendored subtree — part of the
project and separate from it at the same time, the host-native equivalent of
the Docker one-container-per-project model. Same codebase, zero app-code
divergence: the layout maps 1:1 onto the container model (`app/` ≈ image
contents, `config/` ≈ environment, `state/` ≈ the named volume's database +
logs); Docker deployment stays supported and unchanged. The platform-and-testing
"Stack pinning and packaging" + "Host portability" requirements are not
superseded — the wrapper computes every runtime path at RUNTIME from its own
location (no absolute path is baked anywhere), so moving a project directory
never breaks an instance.

```
<project>/
+-- .gitignore            (.kanbyte/ ignored)
+-- .kanbyte/
    +-- VERSION           pinned release (kanbyte's "composer.lock")
    +-- kanbyte           the wrapper — run THIS (.kanbyte/kanbyte serve)
    +-- app/              vendored tool (immutable per version): binary + public/ + resources/views/ + prompts/ (stage-prompt stock)
    +-- app/storage       anchor symlink → ../state (re-created on every install/update)
    +-- config/           per-project .env (gitignored; framework infra + env-only secrets; the APP_KEY lives here)
    +-- kanbyte.env       settings storage (gitignored) — the first-start wizard
    |                    collects the min set here; the Settings page edits it after
    +-- state/            evolving data (gitignored): kanbyte.sqlite + logs/
    +-- workspaces/       isolated agent output (gitignored), per ticket ref: <REF>/work/
```

### Install

From a kanbyte checkout (or a copy of the packaged payload):

```sh
scripts/kanbyte-install.sh <project-dir> [payload]
```

The payload is a packaged dir or tarball (from `scripts/kanbyte-package.sh`),
or the kanbyte source repo itself (local-build path — `cargo build` +
`npm run build` first; omitted payload defaults to the script's own repo).
Install scaffolds `.kanbyte/`: the `app/` payload, `VERSION`, `config/.env`
from the template with a GENERATED `APP_KEY` (`key:generate --show` prints
without changing `.env`), `state/` + `logs/` + `workspaces/`, the
`app/storage → ../state` anchor, the generated `kanbyte` wrapper, a
`.kanbyte/` gitignore entry, and `.kanbyte/README.md` (the layout + the
agent-output workspace convention for that project). Settings are NOT
scaffolded: the first `serve` runs the first-start wizard (add-file-driven-config
D6) — the browser lands on `/setup`, which collects the min set into
`.kanbyte/kanbyte.env`.

### Run

```sh
<project>/.kanbyte/kanbyte serve    # applies compiled migrations, then serves
curl -i http://127.0.0.1:8000/up    # expect 200
```

The wrapper sources `config/.env` into the process env, computes
`APP_BASE_PATH` at runtime, and `cd`s into `.kanbyte/` before exec'ing the
binary — neutralizing the framework's CWD `.env` discovery so a host `.env`
in the project root can never leak framework keys the template doesn't set.
No nginx needed: the binary serves `public/` itself.

### Update

Re-run the installer against the same project with the new payload —
idempotent by design: `app/` + `VERSION` are replaced, `config/` + `state/` +
`kanbyte.env` survive untouched (settings, tickets, history stand; the APP_KEY
is never regenerated), the anchor is re-created, and the next start migrates
the new schema (the Docker entrypoint's proven sequence).

### Uninstall

```sh
rm -rf <project>/.kanbyte/
```

DESTRUCTIVE — `state/` is the project's kanbyte data (database, logs, and the
APP_KEY that decrypts its cookies). No undo; there is deliberately no
one-command uninstall script.

### Config template

`kanbyte/config/.kanbyte.env.example` — placeholders only, no secrets,
mirroring `.env.example` discipline. It carries ONLY framework infra +
env-owned secrets + the non-settings runtime knob: `APP_ENV`, `APP_DEBUG`,
`DB_CONNECTION`, `APP_URL`, `DATABASE_URL` (relative — resolves through the
anchor onto `state/kanbyte.sqlite`), `SERVER_HOST`, `SERVER_PORT`,
`LOG_CHANNEL=daily`, `APP_KEY` (install fills), `OPENCODE_TIMEOUT_SECONDS`,
`OPENCODE_PASSWORD` (+ the `KANBYTE_SEED_TOKEN` note). The SETTINGS keys left
this template when the settings env tier retired (add-file-driven-config):
`KANBYTE_LIVE_SPAWN`, `KANBYTE_API_BASE`, the timeout pair,
`KANBYTE_HIGH_THINKING`, the OpenCode block, `HERDR_BIN` — the first-start
wizard collects them into `.kanbyte/kanbyte.env` instead (Settings page edits
them after). EVERY value is DOUBLE-QUOTED on purpose: the wrapper
shell-sources the file, and an unquoted `&` would truncate `DATABASE_URL` at
the first `&` (losing `journal_mode=wal`/`synchronous=normal`) — double
quotes are compatible with both the shell and dotenvy. (`kanbyte.env` is NOT
shell-sourced — flat `key = value`, raw trimmed values, no quoting.)

### Settings (kanbyte.env)

`.kanbyte/kanbyte.env` is this instance's settings storage — the single
source of truth (add-file-driven-config D4; the db-override layer and the
settings env tier retired). Flat `key = value` (`#` comments survive saves);
resolved kanbyte.env → built-in default, through a process-wide read-once
cache (D3). The FIRST start runs the setup wizard (the browser lands on
`/setup`): project dir + OpenCode endpoint + model (via the `/api/models`
discovery proxy — the password stays env-only) → the min set is written;
`kanbyte:setup` is the CLI mirror. The Settings page (`/settings`) edits the
entries (source badges `file`/`default`/`env`) and carries the
flush-config-cache button (re-reads a HAND-EDITED file — there is no file
watcher; `POST /api/settings/flush-cache` is the API door). Env-only secrets
(`OPENCODE_PASSWORD`, `KANBYTE_SEED_TOKEN`) stay in `config/.env` — the wizard
warns about them, never collects them. Live spawn stays OFF until opted in
(Settings → Developer).

### Port override (a dev instance on the same machine)

Edit `SERVER_PORT` in `.kanbyte/config/.env` and keep `APP_URL` tracking it
(the template references `<SERVER_PORT>`, resolved at install). The
framework's TrustHosts middleware ignores the port in its host check, but
`APP_URL` DRIVES GENERATED URLs — Docker pairs the two
(`KANBYTE_APP_URL` + `KANBYTE_PORT`); the in-project layout does the same in
one file. The agent-facing base URL (`kanbyte_api_base`, default
`http://127.0.0.1:8000/api`) is a SETTINGS key now — edit it on the Settings
page when you override the port (it rides the connection header injected into
spawned agents).

### VERSION pin commit (optional, documented — not the install default)

The install default gitignores the whole subtree (`.kanbyte/`). Git cannot
re-include files inside an ignored directory, so committing the VERSION pin
requires the CONTENTS-ignore variant instead:

```
.kanbyte/*
!.kanbyte/VERSION
```

Then `.kanbyte/VERSION` is tracked (the pin survives `git clean` of the
subtree) while `app/`, `config/`, `state/`, and `workspaces/` stay ignored.
The repo has 0 tags today: `git describe --tags --always` stamps a bare
commit hash until the first tag — fine as an immutable pin; tag releases when
convenient.

### Stage prompt files

The stage prompts are PROJECT-COMMITTED files (add-stage-prompt-files):
`<project_dir>/kanbyte/prompts/<stage>.md` — six files (brief, spec, tasks,
review, test, done). A present, non-blank file IS the stage's prompt (source
badge `project`); otherwise kanbyte's embedded stock default applies
(`default`). Resolution is uncached: a hand edit or a `git pull` reaches the
next trigger with no restart. The project's git history IS the version log
(the DB version log is retired) — COMMIT these files to keep your
customizations.

The stock files ship with the app: embedded in the binary (`include_str!`)
and packaged at `.kanbyte/app/prompts/` (the manual restore source). Three
restore doors — every one writes the stock content INTO the project file (the
file remains, diffable in git; the badge reads `project`):

1. **Settings → Stage prompts → Restore default** (per stage);
2. **`POST /api/prompts/{stage}/restore-default`** (`prompts:write` — the
   agent door; identical state, actor-only difference);
3. **`kanbyte:prompts-init --force`** (CLI — all six; without `--force` the
   command is idempotent and skips existing files).

`kanbyte:prompts-init` (target: the `project_dir` setting or an explicit path
argument) materializes the stock files for a first adoption. The write doors
need `project_dir` set (422 when unset — the prompts live in the project's
files); with `project_dir` unset, resolution serves the embedded stock only.
