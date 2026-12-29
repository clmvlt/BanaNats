# BanaNats

Client graphique pour [NATS](https://nats.io), en français, à la banane. 🍌

Même sérieux pour gérer vos streams, juste un peu plus de potassium.

## Ce que fait l'app

- **Onglets** : à glisser à gauche, à droite ou en bas pour voir plusieurs écrans à la fois ; la disposition est gardée.
- **Streams** : création, configuration, purge complète ou des derniers messages, suppression.
- **Messages** : arrivée des nouveaux messages en direct ; filtre par subject, séquence ou date ; lecture en JSON, texte, hexadécimal, base64, Protobuf et CBOR ; comparaison ; renvoi tel quel ou modifié ; suppression d'un ou de plusieurs messages.
- **Consumers** : création, modification, pause et reprise.
- **Envoyer un message** : sur n'importe quel subject, avec ou sans réponse attendue ; en-têtes automatiques (UUID, date) à définir dans les Réglages.
- **Clé-valeur** : clés, historique, modification, suppression et purge.
- **Object store** : envoi, téléchargement, métadonnées et suppression de fichiers.
- **Connexions** : authentification, TLS, import des contextes du CLI NATS, métriques du serveur et liste des clients.

Thèmes clair et sombre.

## Installer

Les fichiers sont dans la page [Releases](https://github.com/clmvlt/BanaNats/releases), pour Windows 64 bits :

| Fichier | Usage |
|---|---|
| `bananats-…-windows-installer.exe` | Installe l'app et ses raccourcis |
| `bananats-…-windows-portable.exe` | Se lance directement |
| `SHA256SUMS` | Empreintes des deux fichiers |

Les exécutables ne sont pas signés. Au premier lancement, Windows SmartScreen affiche donc un avertissement : **Informations complémentaires**, puis **Exécuter quand même**. Pour vérifier un fichier avant de l'ouvrir, comparez le résultat de cette commande à `SHA256SUMS` :

```powershell
Get-FileHash .\bananats-*.exe
```

## Mettre à jour

L'app cherche une nouvelle version au lancement, puis toutes les six heures. S'il y en a une, **Mettre à jour** apparaît dans la barre latérale : l'app télécharge la version, vérifie son empreinte, puis redémarre. Windows demande une autorisation si l'app a été installée avec l'installeur ; la version portable se remplace sur place.

## Sécurité

L'app de bureau écoute sur `127.0.0.1:31412` et n'accepte que ses propres pages. Les identifiants NATS sont enregistrés sur votre poste, sans chiffrement.

Le serveur web (`cmd/server`) écoute lui aussi en local. L'option `--host` l'ouvre au réseau : toute personne qui l'atteint peut alors lire les identifiants enregistrés. Placez-le derrière une authentification.

## Développer

Il faut Go 1.26 ou plus récent et Node 22. [Wails](https://wails.io) est figé dans `tools/go.mod` : rien d'autre à installer. Fermez `wails dev` avant de construire, sinon `node_modules` reste verrouillé.

| Commande | Effet |
|---|---|
| `go tool -modfile=tools/go.mod wails dev` | Lance l'app avec rechargement automatique |
| `go tool -modfile=tools/go.mod wails build` | Produit `build/bin/bananats.exe` |
| `go test ./...` | Teste le backend ; demande d'avoir construit le frontend une fois |
| `npm test` (dans `frontend`) | Teste le frontend |
| `npm run typecheck` (dans `frontend`) | Vérifie les types |

Organisation du code :

- `internal/` : API Go (connexions, streams, clé-valeur, object store, WebSocket).
- `frontend/src/features/` : un dossier par domaine.
- `frontend/src/ui/` : composants communs, couleurs et mesures.
- `frontend/src/i18n/fr.ts` : tous les textes.
- `frontend/src/brand/` : logo et banane de chargement.

Guides des schémas (en anglais) : [Protobuf](internal/schemas/PROTOBUF_USAGE.md), [CBOR et CDDL](internal/schemas/CDDL_USAGE.md).

## Publier une version

Un tag `v1.2.3` poussé sur GitHub relance les tests, construit les deux exécutables et crée la release. Les apps déjà installées la proposent ensuite, sauf une préversion comme `v1.2.3-beta.1`.

## Licence et origine

Domaine public ([Unlicense](LICENSE)). BanaNats est dérivé de [nats-nui](https://github.com/teamcodeme/nats-nui), publié sous la même licence.
