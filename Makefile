COMPOSE := docker compose -f infra/compose.yaml

.PHONY: up up-bench up-otel down nuke ps logs k6 bench-up bench-down s0-up s0-down twins-up twins-down twin-php-up twin-php-down

up:            ## start dev services (postgres, valkey, s3, mailpit)
	$(COMPOSE) up -d --wait

up-bench:      ## also start mysql for the S0 replica
	$(COMPOSE) --profile bench up -d --wait

up-otel:       ## also start Grafana LGTM for OpenTelemetry traces (OTLP :54318, Grafana :53000)
	$(COMPOSE) --profile observability up -d --wait

down:          ## stop services, keep data
	$(COMPOSE) --profile bench --profile observability down

nuke:          ## stop services AND delete their volumes
	$(COMPOSE) --profile bench --profile observability down -v

ps:
	$(COMPOSE) --profile bench ps

logs:
	$(COMPOSE) logs -f --tail=100

# usage: make k6 SCRIPT=bench/k6/s1-ping.js [K6_ARGS='-e RATE=10 -e DURATION=5s'] [K6_DOCKER_ARGS=...]
# bench/scripts/run.sh wraps this and saves results; see bench/README.md.
K6_ARGS ?=
K6_DOCKER_ARGS ?=
K6_IMAGE ?= grafana/k6:2.4.0
k6:
	docker run --rm -i --network host $(K6_DOCKER_ARGS) -v $(CURDIR)/bench:/bench $(K6_IMAGE) run $(K6_ARGS) /bench/$(subst bench/,,$(SCRIPT))

# Podium release container on 127.0.0.1:58100 (needs `make up`). PODIUM_DB picks the database.
PODIUM_DB ?= podium_bench
BENCH := docker compose -f bench/compose.yaml
bench-up:      ## build and start the Podium bench container (migrates its own DB)
	docker exec lrlab-postgres-1 psql -U podium -d postgres -tAc "SELECT 1 FROM pg_database WHERE datname = '$(PODIUM_DB)'" | grep -q 1 \
		|| docker exec lrlab-postgres-1 createdb -U podium $(PODIUM_DB)
	PODIUM_DB=$(PODIUM_DB) $(BENCH) up -d --build --wait

bench-down:
	$(BENCH) down

# S0: Laravel's own benchmark apps (Rust :58110, PHP :58111) on MySQL 8.4. Needs bench/s0/fetch.sh.
S0 := docker compose -f bench/s0/compose.yaml
s0-up:         ## start MySQL, build both S0 apps, migrate + seed, start them
	$(COMPOSE) --profile bench up -d --wait mysql
	bench/s0/fetch.sh
	$(S0) up -d --build --wait

s0-down:
	$(S0) down

# The comparison twins (Laravel PHP :58101, Axum :58102); need `make up`.
TWINS := docker compose -f twins/compose.yaml
twins-up:      ## build and start both twins
	$(TWINS) up -d --build

twins-down:
	$(TWINS) down

twin-php-up:   ## build and start only the Laravel PHP (Octane) twin
	$(TWINS) up -d --build laravel-php

twin-php-down:
	$(TWINS) rm -sf laravel-php
