# SPDX-License-Identifier: AGPL-3.0-or-later
#
# End-to-end tasks for a local Smutje.
#
# Two rules shape this file:
#
#   1. Every Cargo command goes through `mbx` (AGENTS.md). `target/` is a symlink
#      into mbx's cache, so a plain `cargo` run escapes its accounting and mbx's
#      gc can evict the live target directory mid-build. Trunk shells out to
#      Cargo itself, hence the `cargo` shim on PATH for the web build.
#   2. The web bundle is embedded into the server binary at compile time, and the
#      server build FAILS when the bundle is missing or older than the client
#      sources. So `web` is a prerequisite of every target that compiles the
#      server, and `make server` is never stale.
#
# Quick start:  make tools && make run      # then open http://127.0.0.1:8080
# Verify all:   make smoke                 # build, start, curl the shell and the wasm, stop
# Full gate:    make gate                  # fmt, clippy, tests, wasm builds, deny

SHELL := /bin/bash

# One listener serves the API, the WebSocket and the embedded web UI.
PORT ?= 8002
# Postgres for local runs. Kept off 5432 so a system or compose database can
# keep running alongside.
PG_PORT ?= 55432
PG_CONTAINER ?= smutje-make-postgres
PG_IMAGE ?= postgres:16-alpine
DATABASE_URL ?= postgres://smutje:smutje@127.0.0.1:$(PG_PORT)/smutje

MBX ?= mbx
TRUNK ?= trunk
DOCKER ?= docker
# testcontainers and `docker run` need a reachable socket, and every engine puts
# it somewhere else (Rancher, Docker Desktop, Colima, rootless Podman). Docker's
# own context is the best default; override DOCKER_HOST to force one.
DOCKER_HOST ?= $(shell $(DOCKER) context inspect --format '{{.Endpoints.docker.Host}}' 2>/dev/null)

DATA_DIR ?= $(CURDIR)/data
LOG ?= $(CURDIR)/.make-server.log
SHIM := $(CURDIR)/.mbx-shim
SERVER := $(CURDIR)/target/debug/smutje-server

.DEFAULT_GOAL := help
.PHONY: help tools web server db db-down run smoke auth test lint fmt clippy deny gate client executor clean

help:
	@echo "Smutje — local end-to-end tasks"
	@echo ""
	@echo "  make tools      check mbx/trunk/docker and install the cargo shim"
	@echo "  make web        build the web bundle with trunk (cargo via mbx)"
	@echo "  make server     build smutje-server with the bundle embedded"
	@echo "  make db         start Postgres on 127.0.0.1:$(PG_PORT) (idempotent)"
	@echo "  make run        db + server, serving API, WS and UI on :$(PORT)"
	@echo "  make smoke      build, start, assert /healthz, / and the wasm, stop"
	@echo "  make auth       db + server + mock auth: OIDC, Matrix and AT Proto logins"
	@echo "  make test       web + workspace tests, serially"
	@echo "  make lint       fmt + workspace clippy at -D warnings"
	@echo "  make deny       licence, ban, source and advisory policy"
	@echo "  make gate       fmt, clippy, tests, both wasm builds, deny"
	@echo "  make client     the desktop client"
	@echo "  make executor   the headless executor"
	@echo "  make db-down    remove the Postgres container"
	@echo "  make clean      mbx clean, and drop the bundle and shim"
	@echo ""
	@echo "  Override: PORT=$(PORT) PG_PORT=$(PG_PORT) DATABASE_URL=$(DATABASE_URL)"

tools:
	@command -v $(MBX) >/dev/null 2>&1 || { \
		echo "missing $(MBX): install mise's mr_boxington Rust option, or run 'mbx setup' once"; exit 1; }
	@command -v $(TRUNK) >/dev/null 2>&1 || { \
		echo "missing $(TRUNK): brew install trunk  (or cargo install trunk --locked)"; exit 1; }
	@command -v $(DOCKER) >/dev/null 2>&1 || { \
		echo "missing $(DOCKER): needed for the database and the test containers"; exit 1; }
	@echo "mbx $(shell $(MBX) --version 2>/dev/null | head -1)"
	@echo "trunk $(shell $(TRUNK) --version 2>/dev/null | head -1)"
	@echo "docker $(shell $(DOCKER) --version 2>/dev/null | awk '{print $$3}' | tr -d ',')"

# A `cargo` on PATH that is mbx, so trunk's internal builds are accounted for.
$(SHIM)/cargo:
	@mkdir -p $(SHIM)
	@ln -sf "$$(command -v $(MBX))" $(SHIM)/cargo

web: $(SHIM)/cargo
	@echo "==> web bundle"
	@cd bins/client && PATH="$(SHIM):$$PATH" $(TRUNK) build --release

server: web
	@echo "==> smutje-server (bundle embedded)"
	$(MBX) build -p smutje-server

db: tools
	@if ! $(DOCKER) inspect $(PG_CONTAINER) >/dev/null 2>&1; then \
		echo "==> starting $(PG_IMAGE) on 127.0.0.1:$(PG_PORT)"; \
		$(DOCKER) run -d --name $(PG_CONTAINER) \
			-e POSTGRES_USER=smutje -e POSTGRES_PASSWORD=smutje -e POSTGRES_DB=smutje \
			-p 127.0.0.1:$(PG_PORT):5432 $(PG_IMAGE) >/dev/null || exit 1; \
	elif [ "$$($(DOCKER) inspect -f '{{.State.Running}}' $(PG_CONTAINER))" != "true" ]; then \
		echo "==> restarting $(PG_CONTAINER)"; $(DOCKER) start $(PG_CONTAINER) >/dev/null || exit 1; \
	fi
	@printf "==> waiting for postgres"
	@for _ in $$(seq 1 60); do \
		if $(DOCKER) exec $(PG_CONTAINER) pg_isready -U smutje -d smutje >/dev/null 2>&1; then \
			echo " ready"; exit 0; fi; \
		printf "."; sleep 0.5; \
	done; \
	echo ""; echo "postgres did not become ready (docker logs $(PG_CONTAINER))"; exit 1

db-down:
	@$(DOCKER) rm -f $(PG_CONTAINER) >/dev/null 2>&1 && echo "==> removed $(PG_CONTAINER)" || echo "==> $(PG_CONTAINER) was not running"

run: server db
	@mkdir -p $(DATA_DIR)
	@echo "==> http://127.0.0.1:$(PORT)  (Ctrl-C stops the server; 'make db-down' stops the database)"
	@echo "    no login providers: this target does not set SMUTJE_AUTH_CONFIG. Use 'make auth' for the mock OIDC/Matrix/AT Proto logins."
	@DATABASE_URL="$(DATABASE_URL)" \
	 SMUTJE_LISTEN="0.0.0.0:$(PORT)" \
	 SMUTJE_DATA_DIR="$(DATA_DIR)" \
	 $(SERVER)

smoke: server db
	@mkdir -p $(DATA_DIR)
	@echo "==> starting the server on :$(PORT) (log $(LOG))"
	@DATABASE_URL="$(DATABASE_URL)" \
	 SMUTJE_LISTEN="0.0.0.0:$(PORT)" \
	 SMUTJE_DATA_DIR="$(DATA_DIR)" \
	 $(SERVER) >"$(LOG)" 2>&1 & echo $$! > .make-server.pid
	@trap 'kill $$(cat .make-server.pid) 2>/dev/null; rm -f .make-server.pid' EXIT; \
	 ready=""; \
	 for _ in $$(seq 1 160); do \
	 	if curl -fsS "http://127.0.0.1:$(PORT)/healthz" >/dev/null 2>&1; then ready=1; break; fi; \
	 	sleep 0.25; \
	 done; \
	 [ -n "$$ready" ] || { echo "healthz did not answer; see $(LOG)"; exit 1; }; \
	 echo "    /healthz ok"; \
	 curl -fsS "http://127.0.0.1:$(PORT)/" | grep -q "<canvas" \
	 	|| { echo "the client shell is not served at /"; exit 1; }; \
	 echo "    / serves the shell"; \
	 curl -fsS "http://127.0.0.1:$(PORT)/some/spa/path" | grep -q "<canvas" \
	 	|| { echo "the SPA fallback does not serve the shell"; exit 1; }; \
	 echo "    /some/spa/path falls back to the shell"; \
	 type=$$(curl -fsS -o /dev/null -w '%{content_type}' "http://127.0.0.1:$(PORT)/smutje-client_bg.wasm"); \
	 case "$$type" in application/wasm*) ;; *) echo "wasm served as '$$type'"; exit 1 ;; esac; \
	 echo "    /smutje-client_bg.wasm is application/wasm"; \
	 code=$$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$(PORT)/missing-asset.js"); \
	 [ "$$code" = "404" ] || { echo "a missing asset answered $$code, not 404"; exit 1; }; \
	 echo "    a missing asset is a 404"; \
	 echo "==> smoke passed"

# Local login: the mock authorization server on :19000 plus the server configured
# to trust it. The mock approves every consent, so each provider completes
# without a real identity provider.
auth: server db
	@mkdir -p $(DATA_DIR)
	@PORT=$(PORT) PG_PORT=$(PG_PORT) DATA_DIR=$(DATA_DIR) DATABASE_URL=$(DATABASE_URL) \
		MBX=$(MBX) bash scripts/local-auth.sh

test: web
	@echo "==> workspace tests (serial; the client and the containers share state)"
	@DOCKER_HOST="$(DOCKER_HOST)" $(MBX) test --workspace -- --test-threads=1

fmt:
	$(MBX) fmt --all

clippy: web
	$(MBX) clippy --workspace --all-targets -- -D warnings

lint: fmt clippy

deny:
	$(MBX) deny check

# `fmt` must run **before** the bundle: rustfmt rewrites client sources, which
# would make an earlier bundle older than its inputs and trip the server's
# stale-bundle gate.
gate:
	@echo "==> fmt"
	@$(MBX) fmt --all
	@$(MAKE) --no-print-directory web
	@echo "==> clippy"
	@$(MBX) clippy --workspace --all-targets -- -D warnings
	@echo "==> tests (serial)"
	@DOCKER_HOST="$(DOCKER_HOST)" $(MBX) test --workspace -- --test-threads=1
	@echo "==> wasm32 protocol"
	@$(MBX) build -p smutje-protocol --target wasm32-unknown-unknown
	@echo "==> wasm32 client"
	@$(MBX) build -p smutje-client --target wasm32-unknown-unknown
	@echo "==> deny"
	@$(MBX) deny check
	@echo "==> gate green"

client:
	$(MBX) run -p smutje-client

executor:
	$(MBX) run -p smutje-client -- --executor

clean:
	-@$(DOCKER) rm -f $(PG_CONTAINER) >/dev/null 2>&1
	$(MBX) clean
	rm -rf bins/client/dist $(SHIM) "$(LOG)" .make-server.pid
