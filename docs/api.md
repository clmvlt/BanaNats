# API de `bananats-web`

L'application de bureau et l'interface web utilisent les mêmes routes. L'application les appelle sans passer par le réseau.

- Les corps sont en JSON, sauf mention contraire. Les contenus des messages et des clés sont en base64.
- Une erreur répond `{"error": "raison"}`. Codes : `403` page étrangère, `404` ressource inconnue, `408` réponse NATS trop lente, `422` demande invalide, `500` refus de NATS.
- Les configurations de streams et de consommateurs sont celles de l'[API JetStream](https://docs.nats.io/reference/reference-protocols/nats_api_reference). Leurs durées sont en nanosecondes.
- Un nom qui contient `/` ou un caractère spécial s'écrit encodé (`%2F`).

## Général

| Route | Effet |
|---|---|
| `GET /health` | `200` si le service répond |
| `GET /api/about` | `{current_version, latest_version, should_update}` |

## Connexions

| Route | Effet |
|---|---|
| `GET /api/connection` | Toutes les connexions |
| `POST /api/connection` | En crée une ; elle est gardée même si le serveur la refuse |
| `GET`, `POST`, `DELETE /api/connection/{id}` | Lit, remplace, supprime |
| `POST /api/connection/import/nats-cli` | `{path}` : importe les contextes de la commande `nats` ; répond `{connections, imports}` |
| `GET`, `POST /api/connection/{id}/messages/subscription` | Sujets écoutés : `[{subject}]` |

```json
{
  "name": "Verger",
  "hosts": ["nats://127.0.0.1:4222"],
  "inbox_prefix": "",
  "auth": [{ "active": true, "mode": "auth_user_password", "username": "lea", "password": "…" }],
  "tls_auth": { "enabled": false, "ca_path": "", "cert_path": "", "key_path": "", "handshake_first": false },
  "metrics": {
    "http_source": { "active": true, "url": "http://127.0.0.1:8222" },
    "nats_source": { "active": false, "auth": {} }
  },
  "metadata": {}
}
```

`mode` et ses champs : `auth_none`, `auth_token` (`token`), `auth_user_password` (`username`, `password`), `auth_nkey` (`n_key_seed`), `auth_jwt` (`jwt`, `n_key_seed`), `auth_jwt_bearer` (`jwt`), `auth_creds_file` (`creds`, le chemin du fichier).

Les routes suivantes partent toutes de `/api/connection/{id}`.

## Envoi

| Route | Corps |
|---|---|
| `POST …/messages/publish` | `{subject, payload, headers}` |
| `POST …/request` | `{subject, payload, headers, timeout_ms}` ; répond `{subject, payload, headers}`. Délai par défaut : 2000 ms |

`headers` associe à chaque nom une liste de valeurs : `{"Origine": ["verger"]}`.

## Streams

| Route | Effet |
|---|---|
| `GET …/stream` | Tous les streams |
| `POST …/stream` | En crée un à partir de sa configuration |
| `GET …/stream/{nom}` | État, configuration et messages par sujet |
| `POST …/stream/{nom}` | Remplace la configuration |
| `DELETE …/stream/{nom}` | Supprime |
| `POST …/stream/{nom}/purge` | Efface les messages ; voir plus bas |

Sans corps, la purge efface tout. Sinon :

| Champ | Effet |
|---|---|
| `subject` | Seulement les messages de ce sujet |
| `seq` | Seulement les messages avant ce numéro |
| `keep` | Tout sauf les plus récents ; ne se combine pas avec `seq` |
| `last` | Seulement les plus récents ; ne se combine avec rien |

Un champ inconnu est refusé, pour qu'une faute de frappe n'efface pas tout le stream.

## Messages d'un stream

| Route | Effet |
|---|---|
| `GET …/stream/{nom}/messages` | `[{seq_num, subject, payload, received_at, headers}]`, dans l'ordre du stream |
| `DELETE …/stream/{nom}/messages/{seq}` | Supprime un message |
| `POST …/stream/{nom}/messages/delete` | `{seqs: [1, 2]}`, 1000 au plus ; répond `{deleted, failed: [{seq, error}]}` |

Paramètres de lecture :

| Paramètre | Effet |
|---|---|
| `interval` | Nombre de messages, 25 par défaut et 10 000 au plus. Négatif : ceux qui précèdent `seq_start` |
| `seq_start` | Numéro de départ, compris |
| `start_time` | Date de départ (RFC 3339) ; lit toujours vers l'avant |
| `subjects` | Filtres séparés par des virgules |

## Consommateurs

| Route | Effet |
|---|---|
| `GET`, `POST …/stream/{nom}/consumer` | Liste, crée |
| `GET`, `POST`, `DELETE …/stream/{nom}/consumer/{consommateur}` | Lit, modifie, supprime |
| `POST …/consumer/{consommateur}/pause_resume` | `{action: "pause", pause_until: "2030-01-01T08:00:00Z"}` ou `{action: "resume"}` |

## Clé-valeur

| Route | Effet |
|---|---|
| `GET`, `POST …/kv` | Liste, crée un bucket |
| `GET`, `POST`, `DELETE …/kv/{bucket}` | Lit, reconfigure, supprime |
| `POST …/kv/{bucket}/purge_deleted` | Efface les clés supprimées et leur historique |
| `GET …/kv/{bucket}/key` | Dernier état de chaque clé, sans son contenu |
| `GET …/kv/{bucket}/key/{clé}` | Contenu et versions (`history`) |
| `POST …/kv/{bucket}/key/{clé}` | `{payload, ttl}` : enregistre une valeur |
| `DELETE …/kv/{bucket}/key/{clé}` | Supprime en gardant l'historique |
| `POST …/kv/{bucket}/key/{clé}/purge` | Supprime avec l'historique |

`operation` vaut `KeyValuePutOp`, `KeyValueDeleteOp` ou `KeyValuePurgeOp`.

## Object store

| Route | Effet |
|---|---|
| `GET`, `POST …/obj` | Liste, crée un store |
| `GET`, `POST`, `DELETE …/obj/{store}` | Lit, reconfigure, supprime |
| `GET …/obj/{store}/object` | Fiches des fichiers |
| `GET`, `POST`, `DELETE …/obj/{store}/object/{fichier}` | Lit la fiche, change `name`, `description`, `headers` et `metadata`, supprime |
| `GET …/obj/{store}/object/{fichier}/content` | Télécharge |
| `POST …/obj/{store}/object/{fichier}/content` | Envoie un formulaire `multipart/form-data`, champ `payload` ; 512 Mio au plus |

`show_deleted=true` montre aussi les fichiers supprimés.

## Schémas

| Route | Effet |
|---|---|
| `GET /api/proto`, `GET /api/cddl` | `[{id, name, content}]` |
| `GET /api/proto/{id}`, `GET /api/cddl/{id}` | Un schéma |
| `GET /api/proto/{id}/content`, `GET /api/cddl/{id}/content` | Son texte |

## Suivi en direct

`GET /ws/sub?id={id}` ouvre un WebSocket. Chaque message a la forme `{type, payload}`.

| Envoyé par le client | Effet |
|---|---|
| `subscriptions_req` `{subjects: ["verger.>"]}` | Remplace les sujets écoutés |
| `metrics_req` `{enabled: true}` | Commence ou arrête les statistiques |

| Reçu | Contenu |
|---|---|
| `connection_status` | `{status, error}` ; `status` vaut `connected` ou `disconnected` |
| `nats_msg` | Un message : `{subject, payload, received_at, headers, seq_num}` |
| `metrics_resp` | `{nats: {varz, connz}, error}` |
| `error` | `{error}` |

Codes de fermeture : `4404` connexion inconnue ou supprimée, `4422` paramètre `id` absent, `4500` connexion impossible.
