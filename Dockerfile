# BanaNats dans un navigateur : le serveur et son interface, compilés puis réduits à l'essentiel.

FROM rust:1-slim-trixie AS serveur
ARG VERSION=
ENV BANANATS_VERSION=$VERSION
RUN apt-get update && apt-get install -y --no-install-recommends build-essential cmake pkg-config
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p bananats-server

# l'interface est la même quel que soit le processeur : une seule compilation suffit
FROM --platform=$BUILDPLATFORM rust:1-slim-trixie AS interface
ARG BUILDARCH
ARG TRUNK=0.21.14
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl
RUN rustup target add wasm32-unknown-unknown
RUN case "$BUILDARCH" in arm64) cpu=aarch64 ;; *) cpu=x86_64 ;; esac \
  && curl -fsSL "https://github.com/trunk-rs/trunk/releases/download/v$TRUNK/trunk-$cpu-unknown-linux-gnu.tar.gz" \
  | tar -xz -C /usr/local/bin trunk
WORKDIR /src
COPY . .
RUN trunk build --locked

FROM debian:trixie-slim
RUN apt-get update \
  && apt-get install -y --no-install-recommends ca-certificates \
  && rm -rf /var/lib/apt/lists/* \
  && useradd --uid 1001 --user-group --no-create-home bananats \
  && install -d -o bananats -g bananats /db /protoschemas/default /cddlschemas/default
COPY --from=serveur /src/target/release/bananats-web /usr/local/bin/
COPY --from=interface /src/dist /usr/share/bananats
USER bananats
VOLUME /db
EXPOSE 31411
# une option répétée après l'image l'emporte sur celle d'ici
ENTRYPOINT ["bananats-web", "--host=0.0.0.0", "--ui-path=/usr/share/bananats", "--db-path=/db", "--proto-schemas-path=/protoschemas/default", "--cddl-schemas-path=/cddlschemas/default"]
