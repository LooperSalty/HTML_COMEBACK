use crate::{erreur, Fragment, Resultat};

const TYPES: &[&str] = &[
    "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32",
    "f64", "bool", "texte",
];
const RESERVES: &[&str] = &[
    "vrai",
    "faux",
    "mut",
    "taille",
    "alignement",
    "longueur",
    "vers",
    "adresse",
    "decale",
    "nul",
    "allouer",
    "liberer",
    "lire",
    "abs",
    "racine",
    "exp",
    "ln",
    "tanh",
];

fn identifiant(s: &str) -> bool {
    s.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

fn nom(t: Fragment<'_>) -> Resultat<String> {
    let s = t.texte;
    if !identifiant(s) {
        return Err(erreur(t.position, "identifiant attendu"));
    }
    if TYPES.contains(&s) || RESERVES.contains(&s) {
        return Err(erreur(t.position, format!("« {s} » est réservé")));
    }
    // Préfixer tous les symboles utilisateur les isole des mots-clés du backend.
    Ok(format!("b_{s}"))
}

pub(crate) fn decouper(f: Fragment<'_>) -> Resultat<Vec<Fragment<'_>>> {
    let mut tokens = Vec::new();
    let mut reste = f.texte;
    loop {
        reste = reste.trim_start();
        let position = f.position + f.texte.len() - reste.len();
        let Some(c) = reste.chars().next() else {
            tokens.push(Fragment {
                texte: "",
                position,
            });
            return Ok(tokens);
        };
        let mut n = c.len_utf8();
        if c.is_alphabetic() || c == '_' {
            n = reste
                .find(|x: char| !x.is_alphanumeric() && x != '_')
                .unwrap_or(reste.len());
        } else if c.is_ascii_digit() {
            n = reste
                .bytes()
                .take_while(|x| x.is_ascii_alphanumeric() || *x == b'_')
                .count();
            if reste[n..].starts_with('.')
                && reste.as_bytes().get(n + 1).is_some_and(u8::is_ascii_digit)
            {
                n += 1;
                n += reste[n..]
                    .bytes()
                    .take_while(|x| x.is_ascii_alphanumeric() || *x == b'_')
                    .count();
            }
            if reste[..n].ends_with(['e', 'E'])
                && !reste.starts_with("0x")
                && reste[n..].starts_with(['-', '+'])
                && reste.as_bytes().get(n + 1).is_some_and(u8::is_ascii_digit)
            {
                n += 1;
                n += reste[n..]
                    .bytes()
                    .take_while(|x| x.is_ascii_alphanumeric() || *x == b'_')
                    .count();
            }
        } else if c == '"' {
            let mut echappe = false;
            let mut ferme = false;
            for x in reste[1..].chars() {
                n += x.len_utf8();
                if matches!(x, '\n' | '\r') {
                    return Err(erreur(position, "utilisez \\n dans un texte"));
                }
                if echappe {
                    echappe = false;
                } else if x == '\\' {
                    echappe = true;
                } else if x == '"' {
                    ferme = true;
                    break;
                }
            }
            if !ferme {
                return Err(erreur(position, "texte non terminé"));
            }
        } else if ["<<", ">>", "<=", ">=", "==", "!=", "&&", "||"]
            .iter()
            .any(|op| reste.starts_with(op))
        {
            n = 2;
        } else if !"()[]{}.,:;+-*/%&|^!~<>".contains(c) {
            return Err(erreur(position, format!("caractère inattendu « {c} »")));
        }
        tokens.push(Fragment {
            texte: &reste[..n],
            position,
        });
        reste = &reste[n..];
    }
}

struct Analyse<'a> {
    tokens: Vec<Fragment<'a>>,
    index: usize,
}

impl<'a> Analyse<'a> {
    fn ici(&self) -> Fragment<'a> {
        self.tokens[self.index]
    }
    fn prendre(&mut self) -> Resultat<Fragment<'a>> {
        let t = self.ici();
        if t.texte.is_empty() {
            return Err(erreur(t.position, "expression incomplète"));
        }
        self.index += 1;
        Ok(t)
    }
    fn accepter(&mut self, s: &str) -> bool {
        if self.ici().texte != s {
            return false;
        }
        self.index += 1;
        true
    }
    fn attendre(&mut self, s: &str) -> Resultat<()> {
        if self.accepter(s) {
            Ok(())
        } else {
            Err(erreur(self.ici().position, format!("« {s} » attendu")))
        }
    }
    fn type_balise(&mut self, niveau: usize) -> Resultat<String> {
        if niveau > 48 {
            return Err(erreur(self.ici().position, "type trop imbriqué"));
        }
        let t = self.prendre()?;
        Ok(match t.texte {
            "texte" => "&'static str".into(),
            s if TYPES.contains(&s) => s.into(),
            "*" => format!("*mut {}", self.type_balise(niveau + 1)?),
            "&" => {
                let mode = if self.accepter("mut") { "mut " } else { "" };
                format!("&{mode}{}", self.type_balise(niveau + 1)?)
            }
            "[" => {
                let element = self.type_balise(niveau + 1)?;
                if self.accepter("]") {
                    return Ok(format!("[{element}]"));
                }
                self.attendre(";")?;
                let taille = self.prendre()?;
                if !taille.texte.bytes().all(|c| c.is_ascii_digit()) {
                    return Err(erreur(
                        taille.position,
                        "taille de tableau entière attendue",
                    ));
                }
                self.attendre("]")?;
                format!("[{element}; {}]", taille.texte)
            }
            _ => nom(t)?,
        })
    }

    fn liste(&mut self, fin: &str, niveau: usize) -> Resultat<Vec<String>> {
        let mut args = Vec::new();
        if self.ici().texte != fin {
            loop {
                args.push(self.expr(0, niveau)?);
                if !self.accepter(",") {
                    break;
                }
            }
        }
        Ok(args)
    }

    fn appel(&mut self, t: Fragment<'a>, niveau: usize) -> Resultat<String> {
        let code = match t.texte {
            "abs" | "racine" | "exp" | "ln" | "tanh" => {
                let methode = if t.texte == "racine" { "sqrt" } else { t.texte };
                format!("f64::{methode}({})", self.expr(0, niveau)?)
            }
            "lire" => {
                let ty = self.prendre()?;
                if !TYPES.contains(&ty.texte) || matches!(ty.texte, "texte" | "bool") {
                    return Err(erreur(ty.position, "lire attend un type numérique"));
                }
                format!("lire_nombre::<{}>()", ty.texte)
            }
            "taille" => format!("std::mem::size_of::<{}>()", self.type_balise(niveau)?),
            "alignement" => format!("std::mem::align_of::<{}>()", self.type_balise(niveau)?),
            "nul" => format!("std::ptr::null_mut::<{}>()", self.type_balise(niveau)?),
            "vers" => {
                let ty = self.type_balise(niveau)?;
                self.attendre(",")?;
                format!("({} as {ty})", self.expr(0, niveau)?)
            }
            "longueur" => format!("({}).len()", self.expr(0, niveau)?),
            "adresse" => format!("(&raw mut {})", self.expr(0, niveau)?),
            "decale" => {
                let ptr = self.expr(0, niveau)?;
                self.attendre(",")?;
                format!(
                    "({ptr}).wrapping_offset({} as isize)",
                    self.expr(0, niveau)?
                )
            }
            "allouer" => format!("Box::into_raw(Box::new({}))", self.expr(0, niveau)?),
            "liberer" => format!("drop(Box::from_raw({}))", self.expr(0, niveau)?),
            _ => format!("{}({})", nom(t)?, self.liste(")", niveau)?.join(", ")),
        };
        self.attendre(")")?;
        Ok(code)
    }

    fn atome(&mut self, niveau: usize) -> Resultat<String> {
        let t = self.prendre()?;
        let s = t.texte;
        Ok(match s {
            "vrai" => "true".into(),
            "faux" => "false".into(),
            "(" => {
                let e = self.expr(0, niveau)?;
                self.attendre(")")?;
                format!("({e})")
            }
            "[" => {
                let mut valeurs = self.liste("]", niveau)?.join(", ");
                if self.accepter(";") {
                    valeurs.push_str("; ");
                    valeurs.push_str(&self.expr(0, niveau)?);
                }
                self.attendre("]")?;
                format!("[{valeurs}]")
            }
            "-" | "!" | "~" | "*" | "&" => {
                let op = match s {
                    "~" => "!",
                    "&" if self.accepter("mut") => "&mut ",
                    _ => s,
                };
                format!("({op}{})", self.expr(11, niveau)?)
            }
            _ if s.starts_with('"') || s.as_bytes()[0].is_ascii_digit() => s.to_owned(),
            _ if identifiant(s) && self.accepter("(") => self.appel(t, niveau)?,
            _ if identifiant(s) && self.accepter("{") => {
                let mut champs = Vec::new();
                while !self.accepter("}") {
                    let cle = nom(self.prendre()?)?;
                    self.attendre(":")?;
                    champs.push(format!("{cle}: {}", self.expr(0, niveau)?));
                    if !self.accepter(",") {
                        self.attendre("}")?;
                        break;
                    }
                }
                format!("({} {{ {} }})", nom(t)?, champs.join(", "))
            }
            _ => nom(t)?,
        })
    }

    // Priorité croissante, opérateurs binaires associatifs à gauche.
    fn expr(&mut self, min: u8, niveau: usize) -> Resultat<String> {
        if niveau > 48 {
            return Err(erreur(self.ici().position, "expression trop imbriquée"));
        }
        let mut gauche = self.atome(niveau + 1)?;
        loop {
            if self.accepter("[") {
                let i = self.expr(0, niveau + 1)?;
                self.attendre("]")?;
                gauche = format!("{gauche}[{i}]");
                continue;
            }
            if self.accepter(".") {
                gauche = format!("{gauche}.{}", nom(self.prendre()?)?);
                continue;
            }
            let op = self.ici().texte;
            let Some(priorite) = priorite(op) else { break };
            if priorite < min {
                break;
            }
            self.prendre()?;
            let droite = self.expr(priorite + 1, niveau + 1)?;
            gauche = format!("({gauche} {op} {droite})");
        }
        Ok(gauche)
    }
}

fn analyser<T>(
    f: Fragment<'_>,
    action: impl FnOnce(&mut Analyse<'_>) -> Resultat<T>,
) -> Resultat<T> {
    let mut a = Analyse {
        tokens: decouper(f)?,
        index: 0,
    };
    let valeur = action(&mut a)?;
    let fin = a.ici();
    if !fin.texte.is_empty() {
        return Err(erreur(fin.position, format!("« {} » inattendu", fin.texte)));
    }
    Ok(valeur)
}

pub fn expression(f: Fragment<'_>) -> Resultat<String> {
    analyser(f, |a| a.expr(0, 0))
}
pub fn liste(f: Fragment<'_>) -> Resultat<Vec<String>> {
    analyser(f, |a| a.liste("", 0))
}
pub fn ident(f: Fragment<'_>) -> Resultat<String> {
    analyser(f, |a| nom(a.prendre()?))
}
pub fn ty(f: Fragment<'_>) -> Resultat<String> {
    analyser(f, |a| a.type_balise(0))
}
pub fn params(f: Fragment<'_>) -> Resultat<String> {
    analyser(f, |a| {
        let mut params = Vec::new();
        if !a.ici().texte.is_empty() {
            loop {
                let id = nom(a.prendre()?)?;
                a.attendre(":")?;
                params.push(format!("{id}: {}", a.type_balise(0)?));
                if !a.accepter(",") {
                    break;
                }
            }
        }
        Ok(params.join(", "))
    })
}

pub(crate) fn priorite(op: &str) -> Option<u8> {
    Some(match op {
        "||" => 1,
        "&&" => 2,
        "|" => 3,
        "^" => 4,
        "&" => 5,
        "==" | "!=" => 6,
        "<" | ">" | "<=" | ">=" => 7,
        "<<" | ">>" => 8,
        "+" | "-" => 9,
        "*" | "/" | "%" => 10,
        _ => return None,
    })
}
