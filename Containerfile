# 1. The workshop: big, with the compiler. It stays behind.
FROM docker.io/library/rust:1.98.1-bookworm AS build
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
ARG RELEASE=local
RUN RELEASE="$RELEASE" cargo build --release --locked

# 2. The box that travels: only what is needed to run.
FROM docker.io/library/debian:bookworm-slim
COPY --from=build /build/target/release/release-line /usr/local/bin/app
USER 10001:10001
ENV ADDRESS=0.0.0.0:8080
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/app"]
