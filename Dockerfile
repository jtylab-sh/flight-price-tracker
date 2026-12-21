# syntax=docker/dockerfile:1

# Paths under /src mirror the repository, so `../data` (the airport list both
# sides read at build time) resolves as it does in a checkout.

# Web app: static files with .br and .gz beside them.
FROM node:26.15.1-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e AS web
WORKDIR /src/web
COPY web/package.json web/pnpm-lock.yaml web/pnpm-workspace.yaml ./
COPY web/patches ./patches
# The pnpm version comes from `packageManager` in package.json.
RUN npm install --global --no-fund --no-audit "$(node -p 'require("./package.json").packageManager')" \
    && pnpm install --frozen-lockfile
COPY data/ ../data/
COPY web/ ./
# The API types are generated from the committed spec at build time.
COPY docs/openapi.json ../docs/openapi.json
# File times are kept: the server revalidates index.html by Last-Modified.
RUN pnpm build

# Server. Rust here matches server/rust-toolchain.toml and Node above matches
# web/.node-version; CI checks both.
FROM lukemathwalker/cargo-chef:0.1.78-rust-1.100.1-trixie@sha256:885f118718e924b191b9e413a1607351f9d15d94f37ac06e8c26bf8c27708ad6 AS chef
WORKDIR /src/server

FROM chef AS planner
COPY server/ ./
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS server
ENV SQLX_OFFLINE=true CARGO_PROFILE_RELEASE_STRIP=symbols
COPY server/rust-toolchain.toml ./
COPY --from=planner /src/server/recipe.json ./
# Dependencies only: this layer is reused until Cargo.lock changes.
RUN cargo chef cook --release --locked --recipe-path recipe.json
COPY data/ ../data/
COPY server/ ./
RUN cargo build --release --locked --bin fpt \
    && mkdir /data

FROM gcr.io/distroless/cc-debian13:nonroot@sha256:147226966a55b5d45e282d5c504872f2b0abcc2ef2a3a7eba44f8e175f872bdd
LABEL org.opencontainers.image.title="Flight Price Tracker" \
      org.opencontainers.image.description="Self-hosted flight price tracker" \
      org.opencontainers.image.licenses="AGPL-3.0-or-later" \
      org.opencontainers.image.source="https://github.com/jtylab-sh/flight-price-tracker"
ENV LOG_FORMAT=json
COPY --from=server /src/server/target/release/fpt /app/fpt
COPY --from=web /src/web/dist /app/web
COPY LICENSE /app/LICENSE
COPY --from=server --chown=65532:65532 /data /data
VOLUME /data
EXPOSE 8080
USER 65532:65532
HEALTHCHECK --interval=30s --timeout=10s --start-period=20s --start-interval=2s \
    CMD ["/app/fpt", "healthcheck"]
ENTRYPOINT ["/app/fpt"]
