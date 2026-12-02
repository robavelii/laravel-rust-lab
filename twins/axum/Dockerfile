# Plain Axum + sqlx twin of Podium's benchmark endpoints.
FROM rust:1.100.1-slim-trixie AS build
WORKDIR /src

# Build the dependencies first so code changes don't rebuild them.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src && echo 'fn main() {}' > src/main.rs \
    && cargo build --release --locked \
    && rm -rf src

COPY src ./src
RUN touch src/main.rs && cargo build --release --locked

FROM debian:13.3-slim
RUN useradd --system --no-create-home twin
COPY --from=build /src/target/release/podium-axum-twin /usr/local/bin/podium-axum-twin
USER twin
ENV BIND_ADDR=0.0.0.0:8080
EXPOSE 8080
CMD ["podium-axum-twin"]
