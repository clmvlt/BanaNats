<p align="center"><img src="crates/app/assets/logo.svg" width="112" alt="Logo de BanaNats"></p>

# BanaNats

Client graphique natif pour [NATS](https://nats.io) et JetStream, en français.

BanaNats est écrit en Rust. L'application dessine elle-même sa fenêtre avec la carte graphique et parle directement à NATS : aucun navigateur n'est embarqué, aucun serveur ne tourne à côté.

## Ce qu'on y fait

- **Connexions** : jeton, mot de passe, NKey, JWT ou fichier `.creds`, TLS et mTLS, import des contextes de la commande `nats`.
- **Streams** : créer, configurer, purger en entier ou seulement les derniers messages, supprimer.
- **Messages** : les nouveaux arrivent en direct ; filtre par sujet, numéro ou date ; lecture en JSON, XML, HTML, texte, hexadécimal, base64, Protobuf et CBOR ; comparaison, renvoi, suppression par lot.
- **Consommateurs** : créer, modifier, mettre en pause, reprendre.
- **Envoi** : sur n'importe quel sujet, avec ou sans réponse attendue.
- **Clé-valeur** : clés, versions, modification, suppression, purge.
- **Object store** : déposer, télécharger, renommer, décrire, supprimer des fichiers.
- **Serveur** : charge, débits et liste des clients.

Les écrans s'ouvrent dans des onglets, à glisser côte à côte ou l'un sous l'autre. La disposition est retrouvée au lancement suivant. Thèmes clair et sombre.

## Installer

Les fichiers pour Windows 64 bits sont sur la page [Releases](https://github.com/clmvlt/BanaNats/releases) :

| Fichier | Usage |
|---|---|
| `bananats-…-windows-installer.exe` | Installe l'application et ses raccourcis, sans droits d'administrateur |
| `bananats-…-windows-portable.exe` | Se lance directement |
| `SHA256SUMS` | Empreintes des deux fichiers |

Les exécutables ne sont pas signés : au premier lancement, Windows SmartScreen affiche un avertissement. Choisissez **Informations complémentaires**, puis **Exécuter quand même**. Pour vérifier un fichier avant de l'ouvrir, comparez son empreinte à `SHA256SUMS` :

```powershell
Get-FileHash .\bananats-*.exe
```

Sous Linux et macOS, [compilez l'application](#développer).

### Dans un navigateur

`bananats-web` sert la même interface, compilée en WebAssembly, à un navigateur :

```sh
docker build -t bananats .
docker run -p 127.0.0.1:31411:31411 -v bananats:/db bananats
```

Ouvrez ensuite <http://127.0.0.1:31411>. Pour vos schémas, montez des dossiers sur `/protoschemas/default` et `/cddlschemas/default`.

## Où sont vos données

| Système | Dossier |
|---|---|
| Windows | `%LOCALAPPDATA%\bananats` |
| Linux | `~/.local/share/bananats` |
| macOS | `~/Library/Application Support/bananats` |

Il contient les connexions (`databases`), les schémas (`protoschemas/default`, `cddlschemas/default`), le journal technique (`logs`) et la disposition des onglets (`interface.json`). `bananats --help` liste les options qui déplacent ces dossiers.

Les schémas Protobuf et CDDL ont leur [mode d'emploi](docs/schemas.md).

## Sécurité

- Les identifiants NATS sont enregistrés sur votre poste **sans chiffrement**.
- L'application de bureau n'écoute sur aucun port.
- `bananats-web` écoute sur `127.0.0.1` et refuse les pages d'autres sites. L'option `--host` l'ouvre au réseau : toute personne qui l'atteint peut alors lire les identifiants enregistrés. Placez-le derrière une authentification.

## Développer

Il faut [Rust](https://rustup.rs) stable. Les tests ont besoin de [`nats-server`](https://github.com/nats-io/nats-server/releases) dans le `PATH`, ou désigné par la variable `NATS_SERVER`.

| Commande | Effet |
|---|---|
| `cargo run -p bananats` | Lance l'application |
| `cargo build --release -p bananats` | Produit l'exécutable dans `target/release` |
| `cargo test` | Teste le moteur, les formats et l'interface contre un vrai serveur NATS |
| `cargo clippy --all-targets` | Analyse le code |
| `trunk build` | Compile l'interface web dans `dist` ; demande [Trunk](https://trunkrs.dev) et `rustup target add wasm32-unknown-unknown` |
| `cargo run -p bananats-server` | Sert l'interface web et l'API sur le port 31411 |

Pour essayer avec des schémas d'exemple :

```sh
cargo run -p bananats -- --proto-schemas-path demo/proto --cddl-schemas-path demo/cddl
```

| Dossier | Contenu |
|---|---|
| `crates/app` | L'interface : fenêtre, onglets, écrans, composants |
| `crates/server` | Le moteur : connexions, JetStream, clé-valeur, fichiers, suivi en direct, et l'[API](docs/api.md) |
| `crates/codec` | Les formats : JSON, CBOR, CDDL, Protobuf, hexadécimal |
| `packaging` | L'installeur Windows |

## Publier une version

Un tag `v1.2.3` poussé sur GitHub relance les vérifications, construit les deux exécutables et crée la page de la version. Un suffixe, comme `v1.2.3-beta.1`, en fait une préversion.

## Licence

Domaine public ([Unlicense](LICENSE)). Les polices Inter et JetBrains Mono restent sous [SIL Open Font License](crates/app/assets/fonts).
