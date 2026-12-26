FROM rust:1.100-bookworm AS build
WORKDIR /src
COPY Linux/vendor/tinyasr Linux/vendor/tinyasr
COPY Server Server
WORKDIR /src/Server
RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/Server/target/release/transcriptico-server /usr/local/bin/transcriptico-server
ENV TRANSCRIPTICO_SERVER_DATA=/data
ENV TRANSCRIPTICO_SERVER_BIND=0.0.0.0:9853
EXPOSE 9853
VOLUME /data
CMD ["transcriptico-server"]
