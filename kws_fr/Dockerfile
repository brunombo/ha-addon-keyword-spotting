# App Home Assistant OS, aarch64 (Raspberry Pi 5). Construit sur le Pi lui-même.

FROM rust:1-bookworm AS build
ARG VOSK_VERSION=0.3.45
ARG VOSK_SHA256=45e95d37755deb07568e79497d7feba8c03aee5a9e071df29961aa023fd94541
ARG MODEL=vosk-model-small-fr-0.22
# Empreinte SHA-256 du zip du modèle. Vide : non vérifiée, l'empreinte calculée
# est affichée dans le journal de construction pour être reportée ici.
ARG MODEL_SHA256=

RUN apt-get update \
 && apt-get install -y --no-install-recommends unzip libatomic1 \
 && rm -rf /var/lib/apt/lists/*

# libvosk.so précompilée (dépôt alphacep/vosk-api), vérifiée par empreinte
RUN curl -fsSL -o /tmp/vosk.zip \
      https://github.com/alphacep/vosk-api/releases/download/v${VOSK_VERSION}/vosk-linux-aarch64-${VOSK_VERSION}.zip \
 && echo "${VOSK_SHA256}  /tmp/vosk.zip" | sha256sum -c - \
 && unzip -j /tmp/vosk.zip '*/libvosk.so' -d /opt/vosk

# Petit modèle français (Apache 2.0)
RUN curl -fsSL -o /tmp/model.zip https://alphacephei.com/vosk/models/${MODEL}.zip \
 && if [ -n "${MODEL_SHA256}" ]; then \
      echo "${MODEL_SHA256}  /tmp/model.zip" | sha256sum -c - ; \
    else \
      echo "AVERTISSEMENT : modèle non vérifié, empreinte $(sha256sum /tmp/model.zip | cut -d' ' -f1)" ; \
    fi \
 && unzip -q /tmp/model.zip -d /opt \
 && rm /tmp/model.zip

WORKDIR /src
# Cargo.lock est facultatif (le motif ne casse pas la construction s'il manque)
COPY Cargo.toml Cargo.lock* build.rs ./
COPY src ./src
RUN VOSK_LIB_DIR=/opt/vosk cargo build --release

FROM debian:bookworm-slim
ARG MODEL=vosk-model-small-fr-0.22
# io.hass.version doit suivre « version » de config.yaml
LABEL io.hass.version="0.1.3" io.hass.type="app" io.hass.arch="aarch64"
RUN apt-get update \
 && apt-get install -y --no-install-recommends pulseaudio-utils libatomic1 \
 && rm -rf /var/lib/apt/lists/*
COPY --from=build /opt/vosk/libvosk.so /usr/local/lib/
RUN ldconfig
COPY --from=build /opt/${MODEL} /opt/${MODEL}
COPY --from=build /src/target/release/kws-fr /usr/local/bin/kws-fr
COPY run.sh /run.sh
RUN chmod a+x /run.sh
CMD ["/run.sh"]
