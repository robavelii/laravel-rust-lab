# syntax=docker/dockerfile:1.7
#
# Offline variant of podium.Dockerfile, for hosts whose containers can't resolve DNS
# (seen on a KVM dev box: the host resolves, containers don't). The crates are vendored
# on the host first, so the build needs no network, and the runtime stage skips apt
# (no tini; the CA bundle is copied from the Rust image, because the framework's HTTP
# client refuses to start without system CA certificates, even for plain-HTTP calls
# such as publishing to Reverb).
#
#   cd app && cargo vendor --locked vendor-offline > /dev/null && cd ..
#   docker build -f bench/docker/podium.offline.Dockerfile --build-context bench=bench \
#       -t lrlab/podium-bench:local app
#   rm -rf app/vendor-offline

ARG RUST_IMAGE=rust:1.100.1-slim-trixie
ARG RUNTIME_IMAGE=debian:trixie-20261123-slim

FROM ${RUST_IMAGE} AS build
WORKDIR /src

ENV CARGO_BUILD_BUILD_DIR=/src/target \
    CARGO_TARGET_DIR=/src/target \
    CARGO_TERM_COLOR=never \
    CARGO_NET_OFFLINE=true \
    CARGO_PROFILE_RELEASE_LTO=thin \
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1

COPY . .
RUN mkdir -p .cargo-offline \
    && printf '[source.crates-io]\nreplace-with = "vendored"\n\n[source.vendored]\ndirectory = "vendor-offline"\n' > .cargo-offline/config.toml \
    && cargo --config .cargo-offline/config.toml build --release --locked --offline \
    && cp target/release/app /usr/local/bin/app \
    && strip /usr/local/bin/app

FROM ${RUNTIME_IMAGE} AS runtime
RUN useradd --system --create-home --home-dir /srv/app app

WORKDIR /srv/app
COPY --from=build /usr/local/bin/app /usr/local/bin/app
COPY --from=build /etc/ssl/certs /etc/ssl/certs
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
ENTRYPOINT ["podium-entrypoint"]
CMD ["app", "serve", "--host", "0.0.0.0", "--port", "8000"]
