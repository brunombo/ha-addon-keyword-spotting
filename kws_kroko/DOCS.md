# KWS Kroko (prototype)

Écoute le même micro et lit les mêmes phrases que KWS FR (`/config/kws_fr/alertes.yaml` et `leurres.yaml`), avec une autre méthode : transcription libre en continu, puis recherche des phrases par ressemblance phonétique.

**Observation seule.** L'application n'envoie rien à Home Assistant. KWS FR reste le seul à déclencher des alertes.

## Mise en route

1. Installez l'application, puis choisissez le micro dans l'onglet **Audio**.
2. Démarrez. Le journal doit afficher « phrases retenues », puis « écoute en cours ».
3. Lisez la liste « sources audio » du journal. Si le micro y figure avec 6 canaux (`6ch`), signalez-le : la capture mono mélange alors les canaux, pour KWS FR aussi.

## Résultats

Chaque détection ajoute une ligne à `/share/kws_kroko/detections.jsonl` : `t` (secondes depuis 1970), `intent`, `phrase`, `score`, et `heard`, **la transcription de l'énoncé entier**. Ce fichier contient donc des bribes de conversation. Effacez-le après l'essai.

Comparez ces lignes aux traces de l'automatisation « Alerte vocale (KWS FR) » : phrases vues par l'un et pas par l'autre, et fausses alarmes de chacun.

## Options

- `min_score` : ressemblance minimale, de 50 à 100. Le score est enregistré : gardez 84 pendant l'essai, vous saurez ensuite ce qu'aurait donné un seuil plus haut.
- `hold_s` : attente avant de signaler, pour laisser arriver la suite de la phrase (« je suis tombé… amoureux »).
- `cooldown_s` : délai minimal entre deux signalements d'une même phrase.
- `log_all` : écrit dans le journal toutes les conversations transcrites. À n'activer que brièvement.

Les phrases de moins de 6 phonèmes (« oui », « non », « ça va ») sont ignorées.

## Licences

Code : MIT. Téléchargés à la construction : sherpa-onnx (Apache 2.0) et le modèle français Kroko de Banafo (annoncé CC-BY-SA ; une source tierce indique une licence non commerciale pour cette version). libespeak-ng, installée depuis Debian : GPL 3.
