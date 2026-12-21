# Deployment

KanByte ships as a single container image: nginx front listener + Laravel
Rust binary under supervisord, with SQLite on a portable named volume
(build plan A3; design decisions 10 + 12). Every host-specific value is
environment-driven — see `.env.example` for the full list (listen ports,
OpenCode endpoint, herdr binary path, timeouts, data volume paths). No
workstation-specific paths exist in code, configs, or the Dockerfile.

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

The table above is deployment-level: those values stay environment-owned. The
app's RUNTIME env values (`.env.example`'s `KANBYTE_LIVE_SPAWN`,
`OPENCODE_MODEL`, `OPENCODE_API_URL`, `HERDR_BIN`, the timeout pairs,
`HIGH_THINKING`, `KANBYTE_API_BASE`, plus `theme`) are UI-overridable per
deployment: the Settings page (`/settings`, gear on the board header) writes
db overrides through the parity endpoints (`PUT /api/settings/{key}`), and a
db override wins over the env tier until cleared (`DELETE /api/settings/{key}`)
— see docs/AGENT_API.md §3.7. The one exception is `OPENCODE_PASSWORD`:
secrets are env-only and never served (design D5).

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
   # Optional: KANBYTE_APP_KEY, KANBYTE_DATABASE_URL
   ```

3. **Start and verify:**

   ```sh
   docker compose up -d kanbyte
   curl -i "http://<target-host>:${KANBYTE_PORT}/up"   # expect 200
   ```

   Expected outcome: nginx serves the Inertia UI through the proxy, the app
   binary boots behind it, migrations run on first boot, and the SQLite
   database lands on the `kanbyte-data` named volume (survives container
   replacement; back up = volume snapshot, rollback = redeploy pinned
   image). If the app returns 400, `KANBYTE_APP_URL` does not match the
   Host header used to reach it — fix the variable, not the code.

## Arch-agnostic build (scenario 2)

The Dockerfile is arch-agnostic: every base image is multi-arch and no
stage pins a platform. Build for another architecture with QEMU:

```sh
docker buildx build --platform linux/arm64 -t kanbyte:arm64 --load .
```

Run it on any arm64 (or emulated) host exactly as above.