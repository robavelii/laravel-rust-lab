#!/bin/sh
# Their Cloud deploy command (`chirper-laravel-rust migrate --force`, which also seeds
# 10 authors and 200 chirps), then their start command.
set -eu
if [ -z "${APP_KEY:-}" ]; then
    # As their README: printf 'base64:%s\n' "$(openssl rand -base64 32)"
    APP_KEY="base64:$(head -c 32 /dev/urandom | base64)"
    export APP_KEY
fi
chirper-laravel-rust migrate --force
exec "$@"
