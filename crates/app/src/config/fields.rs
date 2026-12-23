//! Les réglages proposés pour chaque sorte de ressource.

use serde_json::{Value, json};

use super::{Field, Kind, Section, Spec};

const NO_LIMIT: Option<i64> = Some(-1);

/// Caractères que NATS refuse dans le nom d'un stream ou d'un consommateur.
fn forbidden_in_names(c: char) -> bool {
    c.is_whitespace() || c.is_control() || ".*>/\\".contains(c)
}

/// Un bucket n'accepte que des lettres sans accent, des chiffres, `-` et `_`.
fn forbidden_in_buckets(c: char) -> bool {
    !(c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

const fn field(key: &'static str, label: &'static str, kind: Kind) -> Field {
    Field { key, label, help: "", kind, create_only: false, show_if: None }
}

impl Field {
    const fn once(mut self) -> Self {
        self.create_only = true;
        self
    }

    const fn help(mut self, help: &'static str) -> Self {
        self.help = help;
        self
    }

    const fn when(mut self, show_if: fn(&Value) -> bool) -> Self {
        self.show_if = Some(show_if);
        self
    }
}

const STORAGE: Field =
    field("storage", "Stockage", Kind::Select(&[("file", "Sur disque"), ("memory", "En mémoire")])).once();
const REPLICAS: Field = field("num_replicas", "Copies dans le cluster", Kind::Number { empty: None });
const DESCRIPTION: Field = field("description", "Description", Kind::Text);
const METADATA: Section = Section {
    title: "Métadonnées",
    fields: &[field("metadata", "Informations libres", Kind::Pairs)
        .help("Des paires nom et valeur, sans effet sur NATS.")],
};

pub static STREAM: Spec = Spec {
    defaults: || {
        json!({
            "name": "", "subjects": [], "retention": "limits", "storage": "file", "discard": "old",
            "num_replicas": 1, "compression": "none", "max_consumers": -1, "max_msgs": -1, "max_bytes": -1,
            "max_msgs_per_subject": -1, "max_msg_size": -1, "max_age": 0, "allow_direct": true, "mirror_direct": false,
        })
    },
    sections: &[
        Section {
            title: "L'essentiel",
            fields: &[
                field("name", "Nom", Kind::Name { forbidden: forbidden_in_names, hint: "RECOLTE" }).once(),
                DESCRIPTION,
                field("subjects", "Sujets enregistrés", Kind::Subjects)
                    .help("« * » remplace un segment, « > » tout ce qui suit."),
            ],
        },
        Section {
            title: "Conservation",
            fields: &[
                field(
                    "retention",
                    "Les messages restent",
                    Kind::Select(&[
                        ("limits", "Jusqu'aux limites fixées"),
                        ("interest", "Tant qu'un consommateur les attend"),
                        ("workqueue", "Jusqu'à leur premier traitement"),
                    ]),
                )
                .once(),
                STORAGE,
                field(
                    "discard",
                    "Une fois plein",
                    Kind::Select(&[("old", "Effacer les plus anciens"), ("new", "Refuser les nouveaux")]),
                ),
                REPLICAS,
                field("compression", "Compression", Kind::Select(&[("none", "Aucune"), ("s2", "S2")])),
            ],
        },
        Section {
            title: "Limites",
            fields: &[
                field("max_msgs", "Nombre de messages", Kind::Number { empty: NO_LIMIT }),
                field("max_msgs_per_subject", "Messages par sujet", Kind::Number { empty: NO_LIMIT }),
                field("max_bytes", "Taille totale", Kind::Bytes { empty: NO_LIMIT }),
                field("max_msg_size", "Taille d'un message", Kind::Bytes { empty: NO_LIMIT }),
                field("max_age", "Âge maximal", Kind::Duration),
                field("max_consumers", "Nombre de consommateurs", Kind::Number { empty: NO_LIMIT }).once(),
                field("duplicate_window", "Détection des doublons", Kind::Duration)
                    .help("Durée pendant laquelle un même Nats-Msg-Id est ignoré."),
            ],
        },
        Section {
            title: "Protection",
            fields: &[
                field("deny_delete", "Interdire la suppression de messages", Kind::Switch)
                    .once()
                    .help("Choix définitif."),
                field("deny_purge", "Interdire la purge", Kind::Switch).once().help("Choix définitif."),
            ],
        },
        Section {
            title: "Réglages avancés",
            fields: &[
                field("allow_direct", "Lecture directe sur les copies", Kind::Switch),
                field("allow_rollup_hdrs", "Accepter Nats-Rollup", Kind::Switch),
                field("allow_msg_ttl", "Durée de vie par message", Kind::Switch),
                field("no_ack", "Ne pas confirmer les écritures", Kind::Switch),
                field("discard_new_per_subject", "Refuser aussi par sujet", Kind::Switch)
                    .when(|config| config["discard"] == "new"),
                field("subject_delete_marker_ttl", "Durée des marques de suppression", Kind::Duration)
                    .when(|config| config["allow_msg_ttl"] == true),
            ],
        },
        METADATA,
    ],
};

fn is_push(config: &Value) -> bool {
    config["deliver_subject"].as_str().is_some_and(|subject| !subject.is_empty())
}

fn is_pull(config: &Value) -> bool {
    !is_push(config)
}

pub static CONSUMER: Spec = Spec {
    defaults: || {
        json!({
            "durable_name": "", "deliver_policy": "all", "ack_policy": "explicit", "replay_policy": "instant",
            "ack_wait": 30_000_000_000_i64, "max_deliver": -1, "num_replicas": 0,
        })
    },
    sections: &[
        Section {
            title: "L'essentiel",
            fields: &[
                field(
                    "durable_name",
                    "Nom",
                    Kind::Name { forbidden: forbidden_in_names, hint: "expedition" },
                )
                .once(),
                DESCRIPTION,
                field("filter_subject", "Seulement ce sujet", Kind::Text)
                    .when(|config| config["filter_subjects"].as_array().is_none_or(Vec::is_empty)),
                field("filter_subjects", "Seulement ces sujets", Kind::Subjects)
                    .when(|config| config["filter_subject"].as_str().is_none_or(str::is_empty)),
            ],
        },
        Section {
            title: "Lecture",
            fields: &[
                field(
                    "deliver_policy",
                    "Commencer par",
                    Kind::Select(&[
                        ("all", "Tous les messages"),
                        ("last", "Le dernier message"),
                        ("new", "Les prochains messages"),
                        ("last_per_subject", "Le dernier de chaque sujet"),
                        ("by_start_sequence", "Un numéro précis"),
                        ("by_start_time", "Une date"),
                    ]),
                )
                .once(),
                field("opt_start_seq", "Premier numéro", Kind::Number { empty: None })
                    .once()
                    .when(|config| config["deliver_policy"] == "by_start_sequence"),
                field("opt_start_time", "Date de départ", Kind::Date)
                    .once()
                    .when(|config| config["deliver_policy"] == "by_start_time"),
                field(
                    "replay_policy",
                    "Rythme",
                    Kind::Select(&[("instant", "Le plus vite possible"), ("original", "Celui d'origine")]),
                )
                .once(),
                field("headers_only", "En-têtes seulement", Kind::Switch),
            ],
        },
        Section {
            title: "Accusés de réception",
            fields: &[
                field(
                    "ack_policy",
                    "Confirmer",
                    Kind::Select(&[
                        ("explicit", "Chaque message"),
                        ("all", "Un message et tous les précédents"),
                        ("none", "Rien"),
                    ]),
                )
                .once(),
                field("ack_wait", "Délai avant un nouvel envoi", Kind::Duration),
                field("max_deliver", "Nombre d'essais", Kind::Number { empty: NO_LIMIT }),
                field("max_ack_pending", "Messages en attente de confirmation", Kind::Number { empty: None }),
            ],
        },
        Section {
            title: "Lecture à la demande",
            fields: &[
                field("max_waiting", "Demandes simultanées", Kind::Number { empty: None })
                    .once()
                    .when(is_pull),
                field("max_batch", "Messages par demande", Kind::Number { empty: None }).when(is_pull),
                field("max_expires", "Durée d'une demande", Kind::Duration).when(is_pull),
                field("max_bytes", "Taille par demande", Kind::Bytes { empty: None }).when(is_pull),
            ],
        },
        Section {
            title: "Envoi automatique",
            fields: &[
                field("deliver_group", "Groupe de livraison", Kind::Text).once().when(is_push),
                field("rate_limit_bps", "Débit maximal (bits par seconde)", Kind::Number { empty: None })
                    .when(is_push),
                field("idle_heartbeat", "Signal d'activité", Kind::Duration).when(is_push),
                field("flow_control", "Contrôle de flux", Kind::Switch).when(is_push),
            ],
        },
        Section {
            title: "Réglages avancés",
            fields: &[
                field("inactive_threshold", "Supprimer après inactivité", Kind::Duration),
                REPLICAS,
                field("mem_storage", "Garder l'état en mémoire", Kind::Switch),
            ],
        },
        METADATA,
    ],
};

const BUCKET_NAME: Field =
    field("bucket", "Nom", Kind::Name { forbidden: forbidden_in_buckets, hint: "stocks" })
        .once()
        .help("Lettres sans accent, chiffres, « - » et « _ ».");
const COMPRESSED: Field = field("compression", "Compresser", Kind::Switch);

pub static BUCKET: Spec = Spec {
    defaults: || {
        json!({
            "bucket": "", "history": 1, "storage": "file", "num_replicas": 1, "compression": false,
            "max_bytes": -1, "max_value_size": -1, "ttl": 0,
        })
    },
    sections: &[
        Section {
            title: "L'essentiel",
            fields: &[
                BUCKET_NAME,
                DESCRIPTION,
                field("history", "Versions gardées par clé", Kind::Number { empty: None }).help("De 1 à 64."),
                field("ttl", "Durée de vie des valeurs", Kind::Duration),
                STORAGE,
                REPLICAS,
                COMPRESSED,
            ],
        },
        Section {
            title: "Limites",
            fields: &[
                field("max_bytes", "Taille totale", Kind::Bytes { empty: NO_LIMIT }),
                field("max_value_size", "Taille d'une valeur", Kind::Bytes { empty: NO_LIMIT }),
                field("limit_marker_ttl", "Durée des marques de suppression", Kind::Duration)
                    .help("Nécessaire pour donner une durée de vie à une clé en particulier."),
            ],
        },
        METADATA,
    ],
};

pub static STORE: Spec = Spec {
    defaults: || json!({ "bucket": "", "storage": "file", "num_replicas": 1, "compression": false, "max_bytes": -1, "max_age": 0 }),
    sections: &[
        Section {
            title: "L'essentiel",
            fields: &[
                BUCKET_NAME,
                DESCRIPTION,
                field("max_age", "Durée de vie des fichiers", Kind::Duration),
                field("max_bytes", "Taille totale", Kind::Bytes { empty: NO_LIMIT }),
                STORAGE,
                REPLICAS,
                COMPRESSED,
            ],
        },
        METADATA,
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forbidden_characters_follow_the_resource() {
        assert!("a.b c*>/\\".chars().filter(|c| forbidden_in_names(*c)).count() == 6);
        assert!(!"récolte_2026-B".chars().any(forbidden_in_names));
        assert!("é.".chars().all(forbidden_in_buckets));
    }

    #[test]
    fn conditional_fields_follow_the_configuration() {
        assert!(is_pull(&json!({})) && is_pull(&json!({ "deliver_subject": "" })));
        assert!(is_push(&json!({ "deliver_subject": "a" })));
    }
}
