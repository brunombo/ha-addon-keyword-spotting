#!/bin/sh
# Capture la source PulseAudio choisie pour l'app (16 kHz, mono, 16 bits)
# et la passe à kws-fr. Relance après 5 s si l'un des deux s'arrête.

# Contrôle préalable : une configuration ou un fichier de phrases invalide
# arrête l'app en erreur au lieu de boucler sans fin.
kws-fr --config /data/options.json --check > /dev/null || exit 1

while true; do
    parec --raw --format=s16le --rate=16000 --channels=1 --latency-msec=100 \
        | kws-fr --config /data/options.json
    echo "kws-fr : flux interrompu, relance dans 5 s" >&2
    sleep 5
done
