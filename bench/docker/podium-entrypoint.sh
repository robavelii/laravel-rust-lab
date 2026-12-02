#!/bin/sh
# Entrypoint for the Podium bench container.
# - APP_KEY: taken from the environment; if empty, a throwaway key is generated
#   for this container's lifetime. API bearer tokens are SHA-256 hashes and don't
#   depend on APP_KEY, so a fresh key per start is fine for benchmarking.
# - PODIUM_MIGRATE=1 runs `app migrate --force` before serving.
set -eu

if [ -z "${APP_KEY:-}" ]; then
    APP_KEY="base64:$(head -c 32 /dev/urandom | base64)"
    export APP_KEY
fi

if [ "${PODIUM_MIGRATE:-0}" = "1" ]; then
    app migrate --force
fi

exec "$@"
