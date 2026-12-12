# KWS FR

Reconnaît localement, sans mot de réveil, les phrases françaises de `/config/kws_fr/alertes.yaml` et envoie chaque détection à un webhook Home Assistant.

**Ce n'est pas un dispositif d'alarme certifié.** Il complète une téléassistance, il ne la remplace pas.

## Mise en route

1. Copiez `exemples/alertes.yaml` et `exemples/leurres.yaml` du dépôt dans `/config/kws_fr/`. Remplacez le mot-code d'exemple.
2. Choisissez un identifiant de webhook long et aléatoire. Mettez-le à la fin de `webhook_url`.
3. Dans l'onglet **Audio**, choisissez le micro comme entrée.
4. Créez l'automatisation à partir de `exemples/automation-alertes.yaml`, avec le même identifiant et `local_only: false`.
5. Démarrez, puis vérifiez dans le journal : « phrases retenues », la liste « hors lexique » et « écoute en cours ».

Redémarrez l'application après chaque modification des fichiers de phrases.

## Options

- `sentences_path` : phrases d'alerte, au format `custom_sentences`.
- `decoys_path` : leurres, facultatif. Ils sont reconnus mais ne déclenchent rien.
- `webhook_url` : `http://supervisor/core/api/webhook/<identifiant>`.
- `min_conf`, `min_conf_single_word` : confiance minimale par mot.
- `cooldown_s` : délai minimal entre deux envois d'une même intention.
- `log_all` : journalise tout ce qui est entendu, pour calibrer.

Documentation complète, grammaire et dépannage : https://github.com/brunombo/ha-addon-keyword-spotting
