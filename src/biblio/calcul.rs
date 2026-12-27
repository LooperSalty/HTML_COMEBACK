const GPU: &str = include_str!("gpu.py");

pub fn moteur() -> std::process::Command {
    let defaut = if cfg!(windows) { "python" } else { "python3" };
    let python = std::env::var_os("HTML2_PYTHON").unwrap_or_else(|| defaut.into());
    let mut cmd = std::process::Command::new(python);
    cmd.args(["-P", "-c", GPU]);
    cmd
}

pub fn entrainer_sur_gpu(
    forme: [usize; 4],
    tours: usize,
    pas: f64,
    poids: Vec<&mut f64>,
    donnees: impl Iterator<Item = f64>,
) -> f64 {
    use std::{io::Write, process::Stdio};
    assert!(
        tours > 0 && pas > 0.0 && pas.is_finite(),
        "paramètres d’entraînement invalides"
    );
    let entree: Vec<u8> = poids
        .iter()
        .map(|x| **x)
        .chain(donnees)
        .flat_map(|x| (x as f32).to_le_bytes())
        .collect();
    let mut enfant = moteur()
        .args(forme.map(|v| v.to_string()))
        .arg(tours.to_string())
        .arg(pas.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("Python 3.11+ requis pour GPU");
    let ecriture = enfant.stdin.take().unwrap().write_all(&entree);
    let sortie = enfant.wait_with_output().expect("processus GPU interrompu");
    assert!(
        sortie.status.success() && ecriture.is_ok(),
        "entraînement GPU impossible"
    );
    assert_eq!(
        sortie.stdout.len(),
        4 * (poids.len() + 1),
        "sortie GPU incomplète"
    );
    let valeurs: Vec<_> = sortie
        .stdout
        .chunks_exact(4)
        .map(|v| f32::from_le_bytes(v.try_into().unwrap()) as f64)
        .collect();
    assert!(
        valeurs.iter().all(|v| v.is_finite()),
        "divergence de l’entraînement GPU"
    );
    for (p, v) in poids.into_iter().zip(&valeurs[1..]) {
        *p = *v;
    }
    valeurs[0]
}

pub fn produit(x: &[f64], y: &[f64]) -> f64 {
    assert_eq!(x.len(), y.len(), "dimensions différentes");
    x.iter().zip(y).map(|(a, b)| a * b).sum()
}

pub fn softmax(x: &[f64]) -> Vec<f64> {
    assert!(
        !x.is_empty() && x.iter().all(|v| v.is_finite()),
        "scores invalides"
    );
    let max = x.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut p: Vec<_> = x.iter().map(|v| (v - max).exp()).collect();
    let z: f64 = p.iter().sum();
    for v in &mut p {
        *v /= z;
    }
    p
}

pub fn argmax(scores: &[f64]) -> usize {
    scores
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .expect("vecteur vide")
        .0
}

// Initialisation uniforme de Xavier, reproductible sur CPU.
pub fn matrice(n: usize, m: usize, graine: u64) -> Vec<Vec<f64>> {
    assert!(
        n > 0 && m > 0 && n <= 65536 && m <= 65536 && n * m <= 4_000_000,
        "dimensions invalides"
    );
    let mut etat = graine;
    let echelle = (6.0 / (n + m) as f64).sqrt();
    (0..n)
        .map(|_| {
            (0..m)
                .map(|_| {
                    etat = etat.wrapping_mul(6364136223846793005).wrapping_add(1);
                    ((etat >> 11) as f64 / (1u64 << 52) as f64 - 1.0) * echelle
                })
                .collect()
        })
        .collect()
}
