pub mod app;
mod balises;
mod biblio;
mod expressions;
mod generation;
pub mod vm;

#[derive(Debug)]
pub struct Erreur {
    pub position: usize,
    pub message: String,
}

type Resultat<T> = Result<T, Erreur>;

fn erreur(position: usize, message: impl Into<String>) -> Erreur {
    Erreur {
        position,
        message: message.into(),
    }
}

#[derive(Clone, Copy, Debug)]
struct Fragment<'a> {
    texte: &'a str,
    position: usize,
}

pub struct Code {
    pub rust: String,
    pub tests: usize,
    /// Position en octets de la balise associée à chaque ligne générée.
    pub positions: Vec<usize>,
}

pub fn compiler(source: &str) -> Resultat<Code> {
    generation::generer(&balises::lire(source)?, source)
}

pub fn diagnostic_gpu() -> std::result::Result<i32, String> {
    biblio::calcul::moteur()
        .arg("--probe")
        .status()
        .map(|s| s.code().unwrap_or(1))
        .map_err(|e| format!("Python 3.11+ requis, vérifiez HTML2_PYTHON ({e})"))
}
