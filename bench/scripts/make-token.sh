#!/usr/bin/env bash
# Creates a bearer token for a seeded user and prints the plain token on stdout.
# The row stores only the SHA-256 hash, exactly as Podium's ApiTokens guard expects
# (see bench/CONTRACT.md), so the same token works on every contender sharing the DB.
#
#   TOKEN=$(bench/scripts/make-token.sh)                       # speaker@example.com, podium_bench
#   TOKEN=$(bench/scripts/make-token.sh organizer@example.com)
#
# Env: PODIUM_DB (default podium_bench), PG_CONTAINER (default lrlab-postgres-1).
set -euo pipefail

email=${1:-speaker@example.com}
db=${PODIUM_DB:-podium_bench}
container=${PG_CONTAINER:-lrlab-postgres-1}

# 40 random bytes -> 80 hex chars; no secrets leave this machine.
token=$(head -c 40 /dev/urandom | od -An -tx1 | tr -d ' \n')

# Email and token go in as psql variables (quoted with :'name'), never spliced into SQL.
inserted=$(docker exec -i "$container" psql -U podium -d "$db" -v ON_ERROR_STOP=1 -qtA \
    -v email="$email" -v token="$token" <<'SQL'
INSERT INTO personal_access_tokens (user_id, name, token_hash, created_at, updated_at)
SELECT id, 'bench', encode(sha256(convert_to(:'token', 'UTF8')), 'hex'), now(), now()
FROM users WHERE email = :'email'
RETURNING id;
SQL
)

if [ -z "$inserted" ]; then
    echo "make-token: no user with email '$email' in database '$db' (seed it first)" >&2
    exit 1
fi

printf '%s\n' "$token"
