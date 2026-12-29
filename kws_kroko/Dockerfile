# App Home Assistant OS, aarch64 (Raspberry Pi 5). Construite sur le Pi lui-même.

FROM rust:1-bookworm AS build
ARG SHERPA_VERSION=2.0.4
ARG SHERPA_SHA256=c0bf26fb6bee71201992fed8b331d5788041f95c5a38697f10d4926787502916
ARG MODEL=sherpa-onnx-streaming-zipformer-fr-kroko-2025-08-06
ARG MODEL_SHA256=e6ffd3dc43725cd6c8137b05c739f15607d0df946b9b90eb141e10059efca024

RUN apt-get update \
 && apt-get install -y --no-install-recommends bzip2 libespeak-ng-dev \
 && rm -rf /var/lib/apt/lists/*

# Bibliothèques sherpa-onnx précompilées, reprises par la construction de la crate sherpa-onnx-sys
RUN mkdir /opt/sherpa && cd /opt/sherpa \
 && f=sherpa-onnx-v${SHERPA_VERSION}-linux-aarch64-static-lib.tar.bz2 \
 && curl -fsSLO https://github.com/k2-fsa/sherpa-onnx/releases/download/v${SHERPA_VERSION}/$f \
 && echo "${SHERPA_SHA256}  $f" | sha256sum -c -

# Modèle Kroko français de Banafo (licence annoncée : CC-BY-SA)
RUN curl -fsSL -o /tmp/model.tar.bz2 https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/${MODEL}.tar.bz2 \
 && echo "${MODEL_SHA256}  /tmp/model.tar.bz2" | sha256sum -c - \
 && mkdir /opt/kroko \
 && tar xjf /tmp/model.tar.bz2 -C /opt/kroko --strip-components=1 \
 && rm -r /tmp/model.tar.bz2 /opt/kroko/test_wavs

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN SHERPA_ONNX_ARCHIVE_DIR=/opt/sherpa cargo build --release --locked

FROM debian:bookworm-slim
# io.hass.version doit suivre « version » de config.yaml
LABEL io.hass.version="0.1.0" io.hass.type="app" io.hass.arch="aarch64"
RUN apt-get update \
 && apt-get install -y --no-install-recommends pulseaudio-utils libespeak-ng1 libstdc++6 \
 && rm -rf /var/lib/apt/lists/*
COPY --from=build /opt/kroko /opt/kroko
COPY --from=build /src/target/release/kws-kroko /usr/local/bin/kws-kroko
COPY run.sh /run.sh
RUN chmod a+x /run.sh
CMD ["/run.sh"]
