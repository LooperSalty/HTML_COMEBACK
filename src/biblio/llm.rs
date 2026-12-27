use super::calcul::*;
use std::collections::BTreeMap;

pub fn lire_corpus(chemin: &str) -> String {
    std::fs::read_to_string(chemin)
        .unwrap_or_else(|e| panic!("Lecture du corpus {chemin} impossible — {e}"))
}

pub fn entrainer_texte_gpu(m: &mut Modele, corpus: &str, tours: usize, pas: f64) -> f64 {
    let tokens = m.encoder(corpus);
    assert!(tokens.len() > 1, "au moins deux caractères requis");
    let forme = [1, m.alphabet.len(), m.vecteurs[0].len(), m.position.len()];
    let poids = m
        .vecteurs
        .iter_mut()
        .chain(&mut m.projection)
        .flatten()
        .chain(&mut m.position)
        .collect();
    entrainer_sur_gpu(
        forme,
        tours,
        pas,
        poids,
        tokens.into_iter().map(|v| v as f64),
    )
}

pub struct Modele {
    alphabet: Vec<char>,
    ids: BTreeMap<char, usize>,
    vecteurs: Vec<Vec<f64>>,
    projection: Vec<Vec<f64>>,
    position: Vec<f64>,
}

pub fn modele_texte(corpus: &str, contexte: usize, dimension: usize) -> Modele {
    assert!((1..=1024).contains(&contexte), "contexte hors limites");
    let mut alphabet: Vec<_> = corpus.chars().collect();
    alphabet.sort_unstable();
    alphabet.dedup();
    let n = alphabet.len();
    let ids = alphabet
        .iter()
        .copied()
        .enumerate()
        .map(|(i, c)| (c, i))
        .collect();
    Modele {
        alphabet,
        ids,
        vecteurs: matrice(n, dimension, 43),
        projection: matrice(n, dimension, 67),
        position: (0..contexte).map(|i| -0.2 * i as f64).collect(),
    }
}

impl Modele {
    fn encoder(&self, texte: &str) -> Vec<usize> {
        texte
            .chars()
            .map(|c| *self.ids.get(&c).expect("caractère absent du vocabulaire"))
            .collect()
    }

    // Contexte du plus récent au plus ancien. Les trois rôles Q, K et V
    // partagent les mêmes plongements, avec un biais par distance.
    fn attention(&self, ids: &[usize]) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let q = &self.vecteurs[ids[0]];
        let echelle = (q.len() as f64).sqrt();
        let scores: Vec<_> = ids
            .iter()
            .enumerate()
            .map(|(i, &t)| produit(q, &self.vecteurs[t]) / echelle + self.position[i])
            .collect();
        let a = softmax(&scores);
        let mut h = q.clone();
        for (&t, poids) in ids.iter().zip(&a) {
            for (v, x) in h.iter_mut().zip(&self.vecteurs[t]) {
                *v += poids * x;
            }
        }
        let logits: Vec<_> = self.projection.iter().map(|w| produit(w, &h)).collect();
        (a, h, softmax(&logits))
    }

    fn etape(&mut self, ids: &[usize], cible: usize, pas: f64) -> f64 {
        let (a, h, mut dy) = self.attention(ids);
        let perte = -dy[cible].max(1e-300).ln();
        dy[cible] -= 1.0;
        let mut dh = vec![0.0; h.len()];
        for (ligne, g) in self.projection.iter_mut().zip(dy) {
            for (j, w) in ligne.iter_mut().enumerate() {
                dh[j] += *w * g;
                *w -= pas * g * h[j];
            }
        }
        // Calculer tous les gradients avant de modifier un vecteur partagé.
        let q = &self.vecteurs[ids[0]];
        let echelle = (q.len() as f64).sqrt();
        let moyenne = produit(&dh, &h) - produit(&dh, q);
        let mut dq = dh.clone();
        let mut dv = Vec::new();
        for (i, &t) in ids.iter().enumerate() {
            let k = &self.vecteurs[t];
            let ds = a[i] * (produit(&dh, k) - moyenne);
            self.position[i] -= pas * ds;
            let mut grad = Vec::with_capacity(h.len());
            for j in 0..h.len() {
                dq[j] += ds * k[j] / echelle;
                grad.push(a[i] * dh[j] + ds * q[j] / echelle);
            }
            dv.push(grad);
        }
        for (&t, g) in ids.iter().zip(dv).chain(std::iter::once((&ids[0], dq))) {
            for (v, d) in self.vecteurs[t].iter_mut().zip(g) {
                *v -= pas * d;
            }
        }
        perte
    }
}

pub fn entrainer_texte(m: &mut Modele, corpus: &str, tours: usize, pas: f64) -> f64 {
    let tokens = m.encoder(corpus);
    assert!(
        tokens.len() > 1 && tours > 0 && pas > 0.0 && pas.is_finite(),
        "entraînement invalide"
    );
    let mut perte = 0.0;
    for _ in 0..tours {
        perte = 0.0;
        for i in 1..tokens.len() {
            let ids: Vec<_> = tokens[..i]
                .iter()
                .rev()
                .take(m.position.len())
                .copied()
                .collect();
            perte += m.etape(&ids, tokens[i], pas);
        }
    }
    perte / (tokens.len() - 1) as f64
}

pub fn generer_texte(m: &Modele, amorce: &str, nombre: usize) -> String {
    let mut tokens = m.encoder(amorce);
    assert!(!tokens.is_empty(), "amorce vide");
    let mut texte = amorce.to_owned();
    for _ in 0..nombre {
        let ids: Vec<_> = tokens
            .iter()
            .rev()
            .take(m.position.len())
            .copied()
            .collect();
        let suivant = argmax(&m.attention(&ids).2);
        tokens.push(suivant);
        texte.push(m.alphabet[suivant]);
    }
    texte
}
