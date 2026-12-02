# syntax=docker/dockerfile:1.7
#
# Release image of Podium (app/) for the benchmarks.
# Build context is app/; see bench/compose.yaml. Nothing under app/ is changed.
#
#   docker compose -f bench/compose.yaml build podium
#
# Plain layers, no BuildKit cache mounts, so a `--no-cache` build is a true cold
# build (scenario S8 measures it).

ARG RUST_IMAGE=rust:1.100.1-slim-trixie
ARG RUNTIME_IMAGE=debian:trixie-20261123-slim

FROM ${RUST_IMAGE} AS build
WORKDIR /src

# app/.cargo/config.toml points build-dir at the host's cargo cache; keep every
# build artefact inside the image instead.
ENV CARGO_BUILD_BUILD_DIR=/src/target \
    CARGO_TARGET_DIR=/src/target \
    CARGO_TERM_COLOR=never

# Same release profile as Laravel's own benchmark app (thin LTO, one codegen unit).
# Podium's Cargo.toml has no [profile.release]; these env vars apply it without
# touching app/. The Axum twin should be built the same way.
ARG CARGO_PROFILE_RELEASE_LTO=thin
ARG CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
ENV CARGO_PROFILE_RELEASE_LTO=${CARGO_PROFILE_RELEASE_LTO} \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=${CARGO_PROFILE_RELEASE_CODEGEN_UNITS}

# Fetch dependencies in their own layer so a source-only change doesn't refetch.
COPY Cargo.toml Cargo.lock build.rs ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs && touch src/lib.rs \
    && cargo fetch --locked \
    && rm -rf src

COPY . .
RUN cargo build --release --locked \
    && cp target/release/app /usr/local/bin/app \
    && strip /usr/local/bin/app

FROM ${RUNTIME_IMAGE} AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tini \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /srv/app app

WORKDIR /srv/app
# The binary embeds migrations and the framework's own views. It reads the app's
# views (resources/views), public/ and storage/ from APP_BASE_PATH at runtime.
COPY --from=build /usr/local/bin/app /usr/local/bin/app
COPY --chown=app:app resources/views ./resources/views
COPY --chown=app:app public ./public
RUN mkdir -p storage/app/public storage/app/private storage/logs && chown -R app:app storage
COPY --chmod=0755 --from=bench docker/podium-entrypoint.sh /usr/local/bin/podium-entrypoint

USER app
ENV APP_BASE_PATH=/srv/app \
    APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr \
    LOG_LEVEL=warning
EXPOSE 8000
ENTRYPOINT ["/usr/bin/tini", "--", "podium-entrypoint"]
CMD ["app", "serve", "--host", "0.0.0.0", "--port", "8000"]
