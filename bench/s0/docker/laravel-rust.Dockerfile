# syntax=docker/dockerfile:1.7
# Laravel's own Laravel Rust chirper app (upstream/laravel-rust), built as their Cloud
# build command does: `cargo build --release --locked`, on their pinned toolchain (1.99.1).
# Build context: bench/s0/upstream/laravel-rust.

ARG RUST_IMAGE=rust:1.99.1-slim-trixie
ARG RUNTIME_IMAGE=debian:trixie-20261123-slim

FROM ${RUST_IMAGE} AS build
WORKDIR /src
ENV CARGO_TERM_COLOR=never CARGO_TARGET_DIR=/src/target
COPY . .
RUN cargo build --release --locked \
    && cp target/release/chirper-laravel-rust /usr/local/bin/ \
    && strip /usr/local/bin/chirper-laravel-rust

FROM ${RUNTIME_IMAGE}
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tini \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --create-home --home-dir /srv/app app
WORKDIR /srv/app
COPY --from=build /usr/local/bin/chirper-laravel-rust /usr/local/bin/
RUN mkdir -p storage/logs && chown -R app:app storage
COPY --chmod=0755 --from=s0 docker/laravel-rust-entrypoint.sh /usr/local/bin/s0-entrypoint
USER app
ENV APP_BASE_PATH=/srv/app
EXPOSE 8000
ENTRYPOINT ["/usr/bin/tini", "--", "s0-entrypoint"]
CMD ["chirper-laravel-rust", "serve", "--host", "0.0.0.0", "--port", "8000"]
