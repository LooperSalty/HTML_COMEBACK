use super::R;
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Type {
    Entier(&'static str),
    Reel,
    Texte,
    Bool,
    Vide,
    Tableau(Box<Type>, Option<usize>),
}
use Type::*;
impl Type {
    pub fn lire(s: &str) -> R<Self> {
        let s = s.trim();
        if let Some(t) = s.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
            let (item, n) = match t.split_once(';') {
                Some((v, n)) => (
                    v,
                    Some(
                        n.trim()
                            .parse::<usize>()
                            .map_err(|_| "longueur non valide")?,
                    ),
                ),
                None => (t, None),
            };
            let element = Self::lire(item)?;
            if matches!(element, Tableau(..) | Vide) {
                return Err("tableau simple attendu".into());
            }
            return Ok(Tableau(Box::new(element), n));
        }
        Ok(match s {
            "f64" => Reel,
            "texte" => Texte,
            "bool" => Bool,
            "" => Vide,
            _ => {
                let nom = [
                    "i8", "u8", "i16", "u16", "i32", "u32", "i64", "u64", "isize", "usize",
                ]
                .into_iter()
                .find(|&n| n == s)
                .ok_or_else(|| format!("type « {s} » non géré en natif direct"))?;
                Entier(nom)
            }
        })
    }
    pub fn nom(&self) -> &'static str {
        match self {
            Entier("") => "entier",
            Entier(n) => n,
            Reel => "f64",
            Texte => "texte",
            Bool => "bool",
            Vide => "vide",
            Tableau(..) => "tableau",
        }
    }
    pub fn entier(&self) -> bool {
        matches!(self, Entier(_))
    }
    pub fn nombre(&self) -> bool {
        self.entier() || *self == Reel
    }
    pub fn largeur(&self) -> u8 {
        match self.nom() {
            "i8" | "u8" => 8,
            "i16" | "u16" => 16,
            "i32" | "u32" => 32,
            _ => 64,
        }
    }
    pub fn bornes(&self) -> Option<(i64, i64)> {
        if !self.entier() {
            return None;
        }
        let n = self.largeur();
        if self.nom().starts_with('u') {
            return Some((0, if n == 64 { i64::MAX } else { (1i64 << n) - 1 }));
        }
        if n == 64 {
            return None;
        }
        let max = 1i64 << (n - 1);
        Some((-max, max - 1))
    }

    pub fn unifier(&self, autre: &Self) -> R<Self> {
        match (self, autre) {
            (a, b) if a == b => Ok(a.clone()),
            (Entier(""), Entier(_)) => Ok(autre.clone()),
            (Entier(_), Entier("")) => Ok(self.clone()),
            (Tableau(a, n), Tableau(b, m)) if n == m || n.is_none() || m.is_none() => {
                let elem = if **a == Vide {
                    b.clone()
                } else if **b == Vide {
                    a.clone()
                } else {
                    Box::new(a.unifier(b)?)
                };
                Ok(Tableau(elem, n.or(*m)))
            }
            _ => Err(format!(
                "types incompatibles : {} et {}",
                self.nom(),
                autre.nom()
            )),
        }
    }
}
