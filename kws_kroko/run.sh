#!/bin/sh
# Même capture que KWS FR. Les détections vont dans le journal de l'app et
# dans /share/kws_kroko/detections.jsonl. Rien n'est envoyé à Home Assistant.

kws-kroko --config /data/options.json --check > /dev/null || exit 1

# Contrôle du micro : une source à 6 canaux serait mélangée par --channels=1.
echo "sources audio :" >&2
pactl list short sources >&2

mkdir -p /share/kws_kroko
while true; do
    parec --raw --format=s16le --rate=16000 --channels=1 --latency-msec=100 \
        | kws-kroko --config /data/options.json \
        | tee -a /share/kws_kroko/detections.jsonl
    echo "kws-kroko : flux interrompu, relance dans 5 s" >&2
    sleep 5
done
