#!/bin/sh
# Container entrypoint: render the env-driven nginx config, run baked-in
# migrations, then hand over to supervisord (nginx + app binary, decision 10).
set -eu

# APP_PORT defaults to the binary's listen port (SERVER_PORT).
APP_PORT="${APP_PORT:-${SERVER_PORT:-8000}}"
export APP_PORT

# Only NGINX_PORT and APP_PORT are substituted; nginx runtime variables
# ($host, $uri, ...) pass through untouched.
envsubst '$NGINX_PORT $APP_PORT' \
    < /app/docker/nginx.conf.template \
    > /etc/nginx/nginx.conf

# The app needs APP_KEY to render pages (encrypts CSRF/cookies). If it isn't
# provided via the environment, generate one once and persist it on the
# storage volume so the key survives container restarts and never lands in
# the image.
if [ -z "${APP_KEY:-}" ]; then
    KEY_FILE=/app/storage/app/APP_KEY
    if [ ! -f "$KEY_FILE" ]; then
        /app/kanbyte key:generate --show > "$KEY_FILE"
    fi
    APP_KEY="$(cat "$KEY_FILE")"
    export APP_KEY
fi

# Migrations are compiled into the binary; run them before serving. In
# production `migrate` prompts for confirmation, hence --force.
/app/kanbyte migrate --force

exec supervisord -c /etc/supervisord.conf