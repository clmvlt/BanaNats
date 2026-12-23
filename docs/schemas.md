# Lire et écrire du Protobuf et du CBOR

BanaNats lit ces messages binaires avec vos propres schémas.

## Déposer ses schémas

Copiez vos fichiers dans le [dossier de données](../README.md#où-sont-vos-données) :

- `protoschemas/default` pour les fichiers `.proto` ;
- `cddlschemas/default` pour les fichiers `.cddl`.

Les sous-dossiers sont acceptés. Cliquez ensuite sur **Recharger les schémas**, dans les réglages. Un fichier illisible y est signalé avec sa raison, sans gêner les autres.

Pour un autre dossier, lancez BanaNats avec `--proto-schemas-path` ou `--cddl-schemas-path`. Avec Docker, montez le vôtre sur `/protoschemas/default` ou `/cddlschemas/default`.

## Protobuf

```protobuf
syntax = "proto3";

package verger;

message Origine {
  string pays = 1;
  string producteur = 2;
}
```

Le format **Protobuf** cherche le type du message tout seul. S'il se trompe, choisissez-en un autre : BanaNats retient ce choix pour les sujets de la même forme (`verger.12.recolte` et `verger.13.recolte`, par exemple).

- Les `import` partent de la racine du dossier de schémas. Les types courants de Google (`Timestamp`, `Duration`, `Any`…) sont fournis.
- Si le message contient des champs absents du schéma, leur nombre est indiqué.

## CBOR

Un message CBOR se lit sans schéma. Un schéma CDDL ajoute le nom des champs, vérifie le message et transforme l'envoi en formulaire.

```cddl
; Relevé d'un capteur de mûrisserie
capteur = {
  nom: tstr,            ; emplacement du capteur
  degres: -40.0..80.0,  ; température en °C
  ? alerte: bool,
}
```

La règle qui porte le nom du fichier est proposée en premier : `capteur` pour `capteur.cddl`. Les commentaires s'affichent au survol des champs.

À l'envoi, le formulaire suit le schéma :

| Schéma | Formulaire |
|---|---|
| `? alerte: bool` | Le champ s'ajoute à la demande |
| `[+ ligne]` | Une première ligne, puis autant que voulu |
| `"recue" / "livree"` | Une liste de choix |
| `bstr` | Une saisie en hexadécimal |
| `{ * int => float }` | Des paires clé et valeur |
| `1..50`, `.regexp`, `.size` | L'écart est expliqué sous le champ |

L'onglet texte accepte la [notation de diagnostic](https://www.rfc-editor.org/rfc/rfc8949#name-diagnostic-notation) et le JSON.

## En cas de souci

| Ce que vous voyez | Ce qu'il faut vérifier |
|---|---|
| Aucun schéma | Le dossier, puis **Recharger les schémas** |
| « Schémas illisibles » | Le message donne le fichier et la ligne ; un `import` part de la racine du dossier |
| Des valeurs sans rapport | Le type choisi ; Protobuf ne transporte pas le nom du sien |
| « Ne respecte pas son schéma » | Le message est lu quand même ; l'écart est indiqué |
