COMPOSE := docker compose -f infra/compose.yaml

.PHONY: up up-bench down nuke ps logs k6

up:            ## start dev services (postgres, valkey, s3, mailpit)
	$(COMPOSE) up -d --wait

up-bench:      ## also start mysql for the S0 replica
	$(COMPOSE) --profile bench up -d --wait

down:          ## stop services, keep data
	$(COMPOSE) --profile bench down

nuke:          ## stop services AND delete their volumes
	$(COMPOSE) --profile bench down -v

ps:
	$(COMPOSE) --profile bench ps

logs:
	$(COMPOSE) logs -f --tail=100

# usage: make k6 SCRIPT=bench/k6/ping.js
k6:
	docker run --rm -i --network host -v $(PWD)/bench:/bench grafana/k6:2.4.0 run /bench/$(subst bench/,,$(SCRIPT))
