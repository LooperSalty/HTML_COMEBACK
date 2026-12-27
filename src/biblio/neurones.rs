use super::calcul::*;

pub fn entrainer_gpu(r: &mut Reseau, x: &[f64], y: &[usize], tours: usize, pas: f64) -> f64 {
    let (n, h, k) = (r.entree[0].len(), r.entree.len(), r.sortie.len());
    assert!(
        !y.is_empty() && x.len() == n * y.len() && y.iter().all(|&v| v < k),
        "dimensions ou classes invalides"
    );
    let poids = r
        .entree
        .iter_mut()
        .chain(&mut r.sortie)
        .flatten()
        .chain(&mut r.biais)
        .chain(&mut r.seuils)
        .collect();
    let donnees = x
        .chunks_exact(n)
        .zip(y)
        .flat_map(|(ligne, &classe)| ligne.iter().copied().chain(std::iter::once(classe as f64)));
    entrainer_sur_gpu([0, n, h, k], tours, pas, poids, donnees)
}

pub struct Reseau {
    entree: Vec<Vec<f64>>,
    sortie: Vec<Vec<f64>>,
    biais: Vec<f64>,
    seuils: Vec<f64>,
}

pub fn reseau(entrees: usize, caches: usize, classes: usize) -> Reseau {
    Reseau {
        entree: matrice(caches, entrees, 17),
        sortie: matrice(classes, caches, 31),
        biais: vec![0.0; caches],
        seuils: vec![0.0; classes],
    }
}

fn passage(r: &Reseau, x: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let h: Vec<_> = r
        .entree
        .iter()
        .zip(&r.biais)
        .map(|(w, b)| (produit(w, x) + b).tanh())
        .collect();
    let scores: Vec<_> = r
        .sortie
        .iter()
        .zip(&r.seuils)
        .map(|(w, b)| produit(w, &h) + b)
        .collect();
    (h, softmax(&scores))
}

pub fn probabilites(r: &Reseau, x: &[f64]) -> Vec<f64> {
    passage(r, x).1
}
pub fn classe(r: &Reseau, x: &[f64]) -> usize {
    argmax(&probabilites(r, x))
}

// Un pas de descente de gradient sur l’entropie croisée.
pub fn apprendre(r: &mut Reseau, x: &[f64], cible: usize, pas: f64) -> f64 {
    assert!(
        pas.is_finite() && pas > 0.0 && cible < r.sortie.len(),
        "pas ou classe invalide"
    );
    let (h, mut dy) = passage(r, x);
    let perte = -dy[cible].max(1e-300).ln();
    dy[cible] -= 1.0;
    let mut dh = vec![0.0; h.len()];
    for (k, ligne) in r.sortie.iter_mut().enumerate() {
        for (j, w) in ligne.iter_mut().enumerate() {
            dh[j] += *w * dy[k];
            *w -= pas * dy[k] * h[j];
        }
        r.seuils[k] -= pas * dy[k];
    }
    for (j, ligne) in r.entree.iter_mut().enumerate() {
        let grad = dh[j] * (1.0 - h[j] * h[j]);
        r.biais[j] -= pas * grad;
        for (w, v) in ligne.iter_mut().zip(x) {
            *w -= pas * grad * v;
        }
    }
    perte
}
