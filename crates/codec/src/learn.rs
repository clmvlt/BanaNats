//! Mémoire des types reconnus par sujet. Une fois `capteurs.1` à `capteurs.5` identifiés,
//! `capteurs.6` est proposé du même type sans rien demander.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

const TRUSTED: f32 = 0.5;
const FIRST_GUESS: f32 = 0.6;
const SUCCESS: f32 = 0.05;
const FAILURE: f32 = 0.15;
/// Sujets concordants nécessaires avant d'étendre un type à leurs voisins.
const SIBLINGS: usize = 5;
const MAX_SUBJECTS: usize = 2000;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    subjects: BTreeMap<String, Known>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Known {
    choice: String,
    confidence: f32,
    /// Choisi par l'utilisateur : une erreur de décodage ne le fait pas oublier.
    #[serde(default)]
    manual: bool,
}

impl Memory {
    pub fn recall(&self, subject: &str) -> Option<&str> {
        match self.subjects.get(subject) {
            Some(known) if known.manual || known.confidence >= TRUSTED => Some(&known.choice),
            _ => self.siblings(subject),
        }
    }

    /// Le type commun à tous les sujets qui ne diffèrent que par un segment.
    fn siblings(&self, subject: &str) -> Option<&str> {
        let tokens: Vec<&str> = subject.split('.').collect();
        (0..tokens.len()).rev().find_map(|free| {
            let mut alike = self.subjects.iter().filter(|(other, known)| {
                let mut others = other.split('.');
                known.confidence >= TRUSTED
                    && tokens
                        .iter()
                        .enumerate()
                        .all(|(i, token)| others.next().is_some_and(|other| i == free || other == *token))
                    && others.next().is_none()
            });
            let first = &alike.next()?.1.choice;
            let mut count = 1;
            let same = alike.all(|(_, known)| {
                count += 1;
                known.choice == *first
            });
            (same && count >= SIBLINGS).then_some(first.as_str())
        })
    }

    /// Le type a permis de lire un message de ce sujet.
    pub fn confirm(&mut self, subject: &str, choice: &str) {
        self.make_room();
        let known = self.subjects.entry(subject.to_owned()).or_insert_with(|| Known {
            choice: choice.to_owned(),
            confidence: FIRST_GUESS - SUCCESS,
            manual: false,
        });
        if known.choice == choice {
            known.confidence = (known.confidence + SUCCESS).min(1.0);
        } else if !known.manual {
            *known = Known { choice: choice.to_owned(), confidence: FIRST_GUESS, manual: false };
        }
    }

    pub fn reject(&mut self, subject: &str, choice: &str) {
        if let Some(known) = self.subjects.get_mut(subject).filter(|known| known.choice == choice) {
            known.confidence -= FAILURE;
            if known.confidence <= 0.0 && !known.manual {
                self.subjects.remove(subject);
            }
        }
    }

    pub fn choose(&mut self, subject: &str, choice: &str) {
        self.make_room();
        let known = Known { choice: choice.to_owned(), confidence: 1.0, manual: true };
        self.subjects.insert(subject.to_owned(), known);
    }

    pub fn forget(&mut self, subject: &str) {
        self.subjects.remove(subject);
    }

    fn make_room(&mut self) {
        if self.subjects.len() >= MAX_SUBJECTS {
            let mut weakest: Vec<(f32, String)> = self
                .subjects
                .iter()
                .filter(|(_, known)| !known.manual)
                .map(|(subject, known)| (known.confidence, subject.clone()))
                .collect();
            weakest.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, subject) in weakest.into_iter().take(MAX_SUBJECTS / 10) {
                self.subjects.remove(&subject);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_failures_make_it_forget() {
        let mut memory = Memory::default();
        memory.confirm("a", "x");
        assert_eq!(memory.recall("a"), Some("x"));
        memory.reject("a", "x");
        assert_eq!(memory.recall("a"), None);
        memory.choose("a", "y");
        for _ in 0..20 {
            memory.reject("a", "y");
        }
        assert_eq!(memory.recall("a"), Some("y"), "un choix explicite reste");
        memory.confirm("a", "x");
        assert_eq!(memory.recall("a"), Some("y"));
        memory.forget("a");
        assert_eq!(memory.recall("a"), None);
    }

    #[test]
    fn a_family_of_subjects_shares_its_type() {
        let mut memory = Memory::default();
        for i in 0..4 {
            memory.confirm(&format!("capteurs.{i}.temp"), "mesure");
        }
        assert_eq!(memory.recall("capteurs.9.temp"), None);
        memory.confirm("capteurs.4.temp", "mesure");
        assert_eq!(memory.recall("capteurs.9.temp"), Some("mesure"));
        assert_eq!(memory.recall("capteurs.9.autre"), None);
        assert_eq!(memory.recall("capteurs.9"), None);
        memory.confirm("capteurs.5.temp", "autre");
        assert_eq!(memory.recall("capteurs.9.temp"), None, "la famille n'est plus unanime");
    }
}
