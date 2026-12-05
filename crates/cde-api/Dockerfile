# Dựng từ thư mục gốc repo: docker build -f crates/cde-api/Dockerfile .
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release -p cde-api

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/cde-api /usr/local/bin/cde-api
EXPOSE 8080
CMD ["cde-api"]
