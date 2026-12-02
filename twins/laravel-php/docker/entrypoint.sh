#!/bin/sh
set -e

# A throwaway key for this local twin; nothing it serves is encrypted.
if [ -z "${APP_KEY:-}" ]; then
    APP_KEY="base64:$(head -c 32 /dev/urandom | base64)"
    export APP_KEY
fi

# The config cache bakes in the environment, so it is built at start, not in the image.
php artisan config:cache --no-interaction >/dev/null

exec php artisan octane:frankenphp \
    --host=0.0.0.0 \
    --port=8000 \
    --workers="${OCTANE_WORKERS}" \
    --max-requests="${OCTANE_MAX_REQUESTS}" \
    --log-level="${OCTANE_LOG_LEVEL:-WARN}"
