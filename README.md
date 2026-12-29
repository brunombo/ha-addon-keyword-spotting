# KWS FR – phrases-clés vocales en français pour Home Assistant

Application Home Assistant OS (anciennement « add-on ») qui écoute un micro en continu et reconnaît localement des phrases françaises, **sans mot de réveil**. Chaque phrase reconnue part en JSON vers un webhook Home Assistant, qui déclenche vos automatisations. Aucun son ne quitte la machine.

Cas d'usage d'origine : détecter « je suis tombé », « appelez les secours » ou un mot-code d'agression chez une personne seule, et prévenir ses proches.

> **Ce n'est pas un dispositif d'alarme certifié.** KWS FR complète une téléassistance, il ne la remplace pas. Testez la chaîne complète, jusqu'à la notification, avant de vous y fier.

[![Ajouter le dépôt à votre Home Assistant](https://my.home-assistant.io/badges/supervisor_store.svg)](https://my.home-assistant.io/redirect/supervisor_store/?repository_url=https%3A%2F%2Fgithub.com%2Fbrunombo%2Fha-addon-keyword-spotting)

## Sommaire

- [Fonctionnement](#fonctionnement)
- [Prérequis](#prérequis)
- [Installation](#installation)
- [Configuration](#configuration)
- [Écrire la grammaire](#écrire-la-grammaire)
- [Calibrer les seuils](#calibrer-les-seuils)
- [Dépannage](#dépannage)
- [Développement](#développement)

## Fonctionnement

```
micro ─► parec (16 kHz, mono) ─► kws-fr ─► Vosk, grammaire fermée ─► recherche des phrases ─► webhook Home Assistant
```

1. Au démarrage, `kws-fr` lit `alertes.yaml`, au format `custom_sentences` de Home Assistant. Il développe les syntaxes `(a|b)` et `[option]`.
2. Il contrôle chaque mot dans le lexique du modèle Vosk. Un mot inconnu est d'abord découpé (« dix-huit » → « dix huit », « l'aide » → « l' aide »). Si cela échoue, la phrase est écartée et le journal la cite.
3. Vosk ne peut alors produire que les mots de ces phrases et des leurres de `leurres.yaml`, ou `[unk]` (mot inconnu). L'ordre des phrases est favorisé, pas imposé : une conversation peut donner une suite de ces mots. L'application ajoute `[unk]` elle-même.
4. Une phrase est retenue si elle apparaît en entier et si chacun de ses mots atteint la confiance minimale. À une même position, la phrase la plus longue l'emporte. Un leurre reconnu ne déclenche donc rien, même s'il contient une phrase d'alerte.
5. Une même phrase n'est pas renvoyée avant `cooldown_s` secondes. Le webhook est réessayé trois fois.

Le modèle est le petit modèle français de Vosk, `vosk-model-small-fr-0.22`, d'environ 41 Mo.

## Prérequis

- Home Assistant OS sur une machine **aarch64**, par exemple un Raspberry Pi 5. C'est la seule architecture fournie pour l'instant.
- Un micro USB reconnu par Home Assistant. L'application a été mise au point avec un ReSpeaker USB Mic Array (XMOS XVF3000). Son firmware 1 canal, qui donne la sortie traitée, est préférable.
- Un accès Internet pendant la construction. L'image est construite sur votre machine et télécharge l'image Rust, les paquets Debian, les crates Rust, `libvosk` sur GitHub et le modèle sur alphacephei.com.
- De la mémoire libre : le modèle occupe environ 300 Mo en fonctionnement.

## Installation

Vous avez le choix entre deux méthodes. Le dépôt (A) donne les mises à jour dans l'interface. La copie locale (B) permet de modifier le code sur la machine.

### A. Depuis ce dépôt (recommandé)

1. Cliquez sur le bouton « Ajouter le dépôt » en haut de cette page. Sans lui :
   - ouvrez **Paramètres → Applications → Boutique d'applications** ;
   - ouvrez le menu **⋮** en haut à droite, puis **Dépôts** ;
   - collez `https://github.com/brunombo/ha-addon-keyword-spotting` et validez.
2. Rechargez la boutique (menu **⋮ → Rechercher des mises à jour**), puis ouvrez **KWS FR**.
3. Cliquez sur **Installer**. La construction (Rust, `libvosk`, modèle) se fait sur votre machine et prend plusieurs minutes. Gardez la page ouverte jusqu'à la fin.

Les intitulés de menu varient selon la version de Home Assistant. Depuis 2026, l'interface dit « Applications » au lieu de « Modules complémentaires ».

### B. Par copie locale

1. Ouvrez un terminal sur la machine avec l'application **Terminal & SSH**.
2. Placez le dossier `kws_fr` de ce dépôt dans le dossier des applications locales :

   ```sh
   cd /tmp
   curl -fsSL -o kws.tar.gz https://github.com/brunombo/ha-addon-keyword-spotting/archive/refs/heads/main.tar.gz
   tar xzf kws.tar.gz
   cp -r ha-addon-keyword-spotting-main/kws_fr /root/local_apps/
   ls /root/local_apps/kws_fr/config.yaml
   ```

   Selon la version de l'application SSH, ce dossier s'appelle `/root/local_apps` ou `/addons`. Sans terminal, téléchargez le zip du dépôt depuis GitHub et copiez le dossier `kws_fr` par le partage Samba. `config.yaml` doit être directement dans `kws_fr/`, sans sous-dossier intermédiaire. Sinon, l'application n'apparaît pas, et aucune erreur n'est journalisée.
3. Dans la boutique, menu **⋮ → Rechercher des mises à jour**, puis rechargez la page. KWS FR apparaît dans la section des applications locales. Installez-la.

Les deux méthodes donnent deux applications distinctes, chacune avec ses propres options. N'en gardez qu'une, sinon deux processus écoutent le micro et envoient chaque alerte en double.

### Après l'installation, quelle que soit la méthode

1. **Déposez les phrases.** Créez le dossier `/config/kws_fr/`, par exemple avec File editor ou Samba. Copiez-y `exemples/alertes.yaml` et `exemples/leurres.yaml` de ce dépôt.
   - Vu de l'application, ce dossier est `/homeassistant/kws_fr/`.
   - **Remplacez le mot-code d'exemple** (« il faut arroser les géraniums ») par une phrase convenue avec vos proches. Ne la publiez nulle part.
2. **Choisissez un identifiant de webhook.** Il sert de secret si votre instance est joignable depuis Internet. Dans le terminal, `cat /proc/sys/kernel/random/uuid` en donne un.
3. **Réglez l'application** (onglet **Configuration**) :
   - `webhook_url` : `http://supervisor/core/api/webhook/<votre identifiant>` ;
   - dans **Audio**, choisissez le micro comme entrée.
4. **Créez l'automatisation.** Collez `exemples/automation-alertes.yaml` dans une nouvelle automatisation, en mode YAML. Mettez votre identifiant dans `webhook_id` et gardez `local_only: false`. Créez aussi l'entrée `input_boolean.verification_vocale`.
5. **Démarrez l'application** et lisez son journal. Vous devez y voir :
   - `N phrases retenues (dont M leurres), K hors lexique` ;
   - la liste des phrases hors lexique, s'il y en a ;
   - `écoute en cours`.

   Si les options ou un fichier de phrases sont invalides, l'application s'arrête aussitôt et le journal donne la cause.
6. **Testez.** Dites une phrase d'alerte à voix normale, puis ouvrez **Paramètres → Automatisations → Alerte vocale (KWS FR) → ⋮ → Traces**. Une nouvelle trace prouve que l'automatisation a reçu l'alerte. Le code HTTP 200 du journal ne le prouve pas.

Après chaque modification de `alertes.yaml` ou de `leurres.yaml`, redémarrez l'application.

## Configuration

| Option | Défaut | Rôle |
|---|---|---|
| `model_path` | `/opt/vosk-model-small-fr-0.22` | Modèle Vosk, inclus dans l'image. |
| `sentences_path` | `/homeassistant/kws_fr/alertes.yaml` | Phrases d'alerte et de commande. |
| `decoys_path` | `/homeassistant/kws_fr/leurres.yaml` | Leurres, facultatif. Fichier absent : avertissement, et l'application continue sans leurres. |
| `webhook_url` | `http://supervisor/core/api/webhook/kws_fr_alerte` | Webhook appelé à chaque détection. Remplacez la fin par votre identifiant. |
| `min_conf` | `0.85` | Confiance minimale de chaque mot d'une phrase. |
| `min_conf_single_word` | `0.95` | Même seuil pour les phrases d'un seul mot. |
| `cooldown_s` | `10` | Délai minimal entre deux envois d'une même phrase. |
| `log_all` | `false` | Journalise tout ce qui est entendu, les détections sous le seuil et les leurres. |

Le webhook passe par le proxy du Supervisor, avec le jeton `SUPERVISOR_TOKEN` (`homeassistant_api: true`). Le Supervisor gère seul le TLS : cela fonctionne que Home Assistant serve le port 8123 en HTTP ou en HTTPS. Une URL directe `http://homeassistant:8123/…` reste possible sans HTTPS. Le jeton n'est alors jamais envoyé.

Chaque détection envoie ce JSON :

```json
{
  "intent": "AlerteImmediate",
  "slots": {"motif": "chute ou malaise"},
  "phrase": "je suis tombé par terre",
  "conf": 0.97,
  "heard": "je suis tombé par terre",
  "audio_t": 12.4
}
```

`phrase` est la phrase reconnue, `heard` l'énoncé complet produit par Vosk, et `audio_t` sa position en secondes dans le flux.

## Écrire la grammaire

`alertes.yaml` suit le format `custom_sentences` de Home Assistant : `intents` → `data` → `sentences` et `slots`. Les listes `{…}` et les règles `<…>` ne sont pas prises en charge (la phrase est écartée avec un avertissement).

Vosk travaille en grammaire fermée : il choisit toujours la phrase la plus proche de ce qu'il entend. Quelques règles en découlent.

- **Pas de mot court isolé.** « police », « oui », « sos » ou « halte » sont produits par d'innombrables énoncés ordinaires. Préférez « j'appelle la police ». Visez au moins deux mots et huit lettres.
- **Une seule graphie par prononciation.** « tombé » et « tombée » se partagent la confiance et peuvent rester toutes deux sous le seuil. Écrivez ce fichier pour Vosk, pas pour Assist.
- **Pas de variantes de fautes.** Les fautes ajoutées pour rattraper un autre moteur de reconnaissance (« polisse », « le ça mue ») deviennent ici des cibles de plus, donc des fausses alarmes de plus.
- **Nombres en toutes lettres.** Le lexique ne contient pas de chiffres : « appelez le quinze », pas « le 15 ».
- **Réponses courtes sous condition.** « oui », « non » et « fausse alerte » sont gardés pour la vérification « Tout va bien ? ». L'automatisation d'exemple ne les traite que lorsque `input_boolean.verification_vocale` est actif.
- **N'écrivez pas `[unk]`** dans le fichier : l'application l'ajoute elle-même.

### Les leurres

`leurres.yaml` contient des phrases inoffensives qui ressemblent à l'oreille aux alertes : « je suis tombé amoureux », « au four », « il faut arroser les tomates ». Elles offrent à Vosk une réponse « sans danger » plus proche que l'alerte, ce qui doit réduire les fausses alarmes. Elles ne déclenchent jamais rien.

```yaml
leurres:
  - "je suis tombé (amoureux|sur un ami)"
  - "au (four|jeu|lit|bureau|feu rouge)"
```

Syntaxe identique à `alertes.yaml`. Une phrase présente à la fois dans les alertes et les leurres reste une alerte, avec un avertissement. L'effet des leurres sur le taux de fausses alarmes n'a pas encore été mesuré.

## Calibrer les seuils

Les valeurs par défaut de `min_conf` et `min_conf_single_word` sont des points de départ. Avec `log_all: true`, le journal montre tout ce qui est entendu, les détections sous le seuil et les leurres reconnus.

Le binaire peut aussi rejouer des enregistrements sur un PC Linux x86_64 :

```sh
# libvosk : vosk-linux-x86_64-0.3.45.zip (releases GitHub de alphacep/vosk-api)
cd kws_fr
VOSK_LIB_DIR=$HOME/vosk cargo build --release
export LD_LIBRARY_PATH=$HOME/vosk
./target/release/kws-fr --config local.json --check        # phrases retenues et hors lexique
ffmpeg -loglevel error -i essai.wav -ar 16000 -ac 1 -f s16le - \
  | ./target/release/kws-fr --config local.json --dry-run    # une ligne JSON par détection
```

`local.json` reprend les clés des options (`model_path`, `sentences_path`, `decoys_path`, seuils). Mettez-y `cooldown_s` à `0` : le rejeu va plus vite que le temps réel et le délai de garde masquerait des détections. Une heure de télévision donne le taux de fausses alarmes. Des phrases dites dans la pièce donnent le taux de détection.

## Dépannage

| Symptôme | Cause probable | Correction |
|---|---|---|
| L'application n'apparaît pas dans la boutique | Dossier imbriqué (`kws_fr/kws_fr/config.yaml`) ou boutique non rechargée | Remettre `config.yaml` au premier niveau, puis **⋮ → Rechercher des mises à jour** et recharger la page. Le rechargement peut afficher une erreur de délai et réussir quand même en arrière-plan. |
| Journal `webhook : HTTP 200`, mais aucune trace d'automatisation | `local_only: true` dans le déclencheur. Derrière le proxy du Supervisor, Home Assistant ne lit pas l'adresse d'origine et ignore la requête. | Écrire `local_only: false` explicitement. |
| Aucune trace, et aucun webhook dans le journal | Rien n'est reconnu, ou tout reste sous le seuil | Passer `log_all: true` et lire ce que Vosk entend. |
| `SUPERVISOR_TOKEN absent` au démarrage | `homeassistant_api` retiré de `config.yaml` | Le remettre à `true`. |
| Relances toutes les 5 s, flux audio vide | Aucune entrée audio choisie | Choisir le micro dans l'onglet **Audio** de l'application. |
| Phrase jamais reconnue | Mot hors lexique, phrase écartée au démarrage | Lire la liste « hors lexique » du journal et reformuler. |

## Développement

```
repository.yaml              dépôt d'applications Home Assistant
kws_fr/                      l'application
  config.yaml                options, schéma, version
  Dockerfile                 construction sur la machine (Rust, libvosk, modèle)
  run.sh                     contrôle préalable, puis parec | kws-fr
  src/                       code Rust : modèles de phrases, lexique, Vosk, recherche, webhook
kws_kroko/                   prototype d'observation (voir kws_kroko/DOCS.md)
exemples/                    alertes.yaml, leurres.yaml, automation-alertes.yaml
```

À chaque nouvelle version, modifiez ensemble `version` dans `kws_fr/config.yaml`, `io.hass.version` dans le `Dockerfile`, `version` dans `Cargo.toml` et `CHANGELOG.md`.

**Construction reproductible.**
- `Cargo.lock` fige les dépendances Rust.
- L'empreinte SHA-256 de `libvosk` est vérifiée.
- L'empreinte du modèle ne l'est pas encore. Au premier build, le journal affiche « AVERTISSEMENT : modèle non vérifié, empreinte … » : reportez cette valeur dans `ARG MODEL_SHA256=` du `Dockerfile`.

Tests : `cd kws_fr && VOSK_LIB_DIR=$HOME/vosk LD_LIBRARY_PATH=$HOME/vosk cargo test`.

## Licences

- Code : licence MIT, voir [LICENSE](LICENSE).
- [Vosk](https://github.com/alphacep/vosk-api) et le modèle `vosk-model-small-fr-0.22` : Apache 2.0, téléchargés pendant la construction et non redistribués par ce dépôt.
