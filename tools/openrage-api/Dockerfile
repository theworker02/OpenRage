FROM rust:1.85-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release -p openrage-api

FROM debian:bookworm-slim
RUN useradd --system --create-home --uid 10001 openrage
WORKDIR /app
COPY --from=build /src/target/release/openrage-api /usr/local/bin/openrage-api
COPY --from=build /src/orkb /app/orkb
USER openrage
EXPOSE 8080
ENTRYPOINT ["openrage-api", "--bind", "0.0.0.0", "--orkb", "/app/orkb"]
