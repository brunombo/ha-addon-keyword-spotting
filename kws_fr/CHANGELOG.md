# Journal des versions

## 0.1.5

- Correction : le délai de garde (`cooldown_s`) s'applique par phrase et non plus par intention. « au secours » suivi de « appelle la police » envoie désormais les deux.
- Grammaire d'exemple : une seule graphie par prononciation (« tombé », « appelez », « allumez »). Votre fichier `/config/kws_fr/alertes.yaml` n'est pas modifié : reportez-y le changement.

## 0.1.4

- Leurres : nouveau fichier `leurres.yaml` (option `decoys_path`). Ses phrases entrent dans la grammaire Vosk mais ne déclenchent rien. Un leurre reconnu l'emporte sur une alerte plus courte qu'il contient (« je suis tombé amoureux » contre « je suis tombé »).
- Grammaire d'exemple révisée : pas de mot court isolé, formes en chiffres retirées, mot-code remplacé par un exemple.
- Automatisation d'exemple : `local_only: false`, obligatoire derrière le proxy du Supervisor.
- `Cargo.lock` fourni : versions des dépendances Rust figées.

## 0.1.1 à 0.1.3

- Webhook envoyé par le proxy du Supervisor avec `SUPERVISOR_TOKEN` : fonctionne que Home Assistant serve le port 8123 en HTTP ou en HTTPS.
- Le journal donne le code HTTP et le début de la réponse du webhook.
- Contrôle des options et des phrases au démarrage : l'application s'arrête en erreur au lieu de boucler.
- Empreinte du modèle vérifiable (`MODEL_SHA256`) et labels `io.hass.*` dans le `Dockerfile`.
- Phrases lues dans `/config/kws_fr/`, séparées de `custom_sentences/` utilisé par Assist.
