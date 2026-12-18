FROM rust:1.90-bookworm AS build
WORKDIR /src
COPY .kiri-cache/libduckdb-linux-amd64.zip /tmp/duckdb.zip
RUN echo "09cc288295964d897b47665d1898e16e8ef176cae9ea615797fc136eae15bd5d  /tmp/duckdb.zip" | sha256sum -c - && apt-get update && apt-get install -y --no-install-recommends unzip && rm -rf /var/lib/apt/lists/* \
    && unzip -q /tmp/duckdb.zip -d /duckdb
ENV DUCKDB_LIB_DIR=/duckdb LD_LIBRARY_PATH=/duckdb CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
COPY Cargo.toml Cargo.lock ./
COPY src/ src/
COPY web/ web/
RUN cargo test --locked --no-default-features && cargo build --locked --no-default-features

FROM debian:bookworm-slim
RUN groupadd --gid 10001 opentally && useradd --uid 10001 --gid 10001 --no-create-home opentally \
    && install -d -o 10001 -g 10001 /data
COPY --from=build /duckdb/libduckdb.so /usr/local/lib/
RUN ldconfig
COPY --from=build /src/target/debug/opentally /usr/local/bin/opentally
ENV OPENTALLY_BIND_ADDR=0.0.0.0 OPENTALLY_DB=/data/vouchers.duckdb
USER 10001:10001
EXPOSE 3000
ENTRYPOINT ["/usr/local/bin/opentally"]
