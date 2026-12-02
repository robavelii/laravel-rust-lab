#!/bin/sh
# Their build-time caches, their deploy command (`php artisan migrate --force`, which
# also seeds), then Octane on FrankenPHP with OCTANE_WORKERS workers.
set -eu
cd /app
if [ -z "${APP_KEY:-}" ]; then
    APP_KEY="base64:$(head -c 32 /dev/urandom | base64)"
    export APP_KEY
fi
php artisan config:cache
php artisan route:cache
php artisan migrate --force
exec php artisan octane:start --server=frankenphp --host=0.0.0.0 --port=8000 \
    --workers="${OCTANE_WORKERS:-4}"
