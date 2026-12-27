use super::{Instruction, Op::*};
use crate::biblio::{calcul::*, llm::*, neurones::*};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

type R<T> = Result<T, String>;
#[derive(Clone)]
pub(super) enum Valeur {
    I(i64),
    F(f64),
    B(bool),
    T(String),
    A(Rc<Vec<Valeur>>),
    Net(Rc<RefCell<Reseau>>),
    Texte(Rc<RefCell<Modele>>),
    Vide,
}
use Valeur::*;

impl Valeur {
    fn entier(&self) -> R<usize> {
        if let I(n) = self {
            usize::try_from(*n).map_err(|_| "entier positif attendu".into())
        } else {
            Err("entier attendu".into())
        }
    }
    fn reel(&self) -> R<f64> {
        match self {
            F(x) => Ok(*x),
            I(n) => Ok(*n as f64),
            _ => Err("nombre attendu".into()),
        }
    }
    fn liste(&self) -> R<Vec<f64>> {
        if let A(v) = self {
            v.iter().map(Self::reel).collect()
        } else {
            Err("vecteur attendu".into())
        }
    }
    fn afficher(&self) -> R<String> {
        Ok(match self {
            I(x) => x.to_string(),
            F(x) => x.to_string(),
            B(x) => x.to_string(),
            T(x) => x.clone(),
            _ => return Err("valeur non affichable".into()),
        })
    }
}

fn vecteur(v: Vec<f64>) -> Valeur {
    A(Rc::new(v.into_iter().map(F).collect()))
}

pub(super) fn constante(s: &str) -> R<Valeur> {
    if let Some(texte) = s.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        let mut chaine = String::new();
        let mut chars = texte.chars();
        while let Some(c) = chars.next() {
            if c != '\\' {
                chaine.push(c);
                continue;
            }
            chaine.push(match chars.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some('"') => '"',
                Some('\\') => '\\',
                _ => return Err("échappement non reconnu".into()),
            });
        }
        return Ok(T(chaine));
    }
    let nombre = s.replace('_', "");
    match nombre.as_str() {
        "vrai" => Ok(B(true)),
        "faux" => Ok(B(false)),
        s if s.starts_with("0x") => i64::from_str_radix(&s[2..], 16)
            .map(I)
            .map_err(|_| "hexadécimal invalide".into()),
        s if s.starts_with("0b") => i64::from_str_radix(&s[2..], 2)
            .map(I)
            .map_err(|_| "binaire invalide".into()),
        s if s.contains(['.', 'e', 'E']) => s.parse().map(F).map_err(|_| "réel invalide".into()),
        s => s.parse().map(I).map_err(|_| "entier H2B invalide".into()),
    }
}

fn binaire(op: &str, a: Valeur, b: Valeur) -> R<Valeur> {
    if matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=") {
        let ordre = match (&a, &b) {
            (I(x), I(y)) => x.partial_cmp(y),
            (B(x), B(y)) => x.partial_cmp(y),
            (T(x), T(y)) => x.partial_cmp(y),
            _ => a.reel()?.partial_cmp(&b.reel()?),
        };
        use std::cmp::Ordering::*;
        return Ok(B(match op {
            "==" => ordre == Some(Equal),
            "!=" => ordre != Some(Equal),
            "<" => ordre == Some(Less),
            ">" => ordre == Some(Greater),
            "<=" => matches!(ordre, Some(Less | Equal)),
            _ => matches!(ordre, Some(Greater | Equal)),
        }));
    }
    if let (I(x), I(y)) = (&a, &b) {
        let (x, y) = (*x, *y);
        let z = match op {
            "+" => x.checked_add(y),
            "-" => x.checked_sub(y),
            "*" => x.checked_mul(y),
            "/" => x.checked_div(y),
            "%" => x.checked_rem(y),
            "&" => Some(x & y),
            "|" => Some(x | y),
            "^" => Some(x ^ y),
            "<<" => u32::try_from(y).ok().and_then(|v| x.checked_shl(v)),
            ">>" => u32::try_from(y).ok().and_then(|v| x.checked_shr(v)),
            _ => None,
        };
        return z
            .map(I)
            .ok_or("opération entière invalide ou débordement".into());
    }
    let (a, b) = (a.reel()?, b.reel()?);
    Ok(F(match op {
        "+" => a + b,
        "-" => a - b,
        "*" => a * b,
        "/" => a / b,
        "%" => a % b,
        _ => return Err("opération réelle invalide".into()),
    }))
}

fn appel(nom: &str, args: &[Valeur]) -> R<Valeur> {
    Ok(match (nom, args) {
        ("lire_corpus", [T(chemin)]) => T(lire_corpus(chemin)),
        ("abs", [x]) => F(x.reel()?.abs()),
        ("exp", [x]) => F(x.reel()?.exp()),
        ("ln", [x]) => F(x.reel()?.ln()),
        ("racine", [x]) => F(x.reel()?.sqrt()),
        ("tanh", [x]) => F(x.reel()?.tanh()),
        ("longueur", [A(x)]) => I(x.len() as i64),
        ("longueur", [T(x)]) => I(x.len() as i64),
        ("vers_f64", [x]) => F(x.reel()?),
        ("vers_usize", [x]) => I(x.reel()? as usize as i64),
        ("vers_i32", [x]) => I(x.reel()? as i32 as i64),
        ("vers_u8", [I(x)]) => I(*x as u8 as i64),
        (s, []) if s.starts_with("lire_") => {
            let mut ligne = String::new();
            std::io::stdin()
                .read_line(&mut ligne)
                .map_err(|e| e.to_string())?;
            let s = &s[5..];
            if s == "f64" || s == "f32" {
                F(ligne.trim().parse().map_err(|_| "réel attendu")?)
            } else {
                let v = ligne.trim().parse::<i64>().map_err(|_| "entier attendu")?;
                if s == "u8" && !(0..256).contains(&v) {
                    return Err("octet hors limites".into());
                }
                I(v)
            }
        }
        ("produit", [x, y]) => F(produit(&x.liste()?, &y.liste()?)),
        ("softmax", [x]) => vecteur(softmax(&x.liste()?)),
        ("argmax", [x]) => I(argmax(&x.liste()?) as i64),
        ("reseau", [n, h, k]) => Net(Rc::new(RefCell::new(reseau(
            n.entier()?,
            h.entier()?,
            k.entier()?,
        )))),
        ("classe", [Net(r), x]) => I(classe(&r.borrow(), &x.liste()?) as i64),
        ("probabilites", [Net(r), x]) => vecteur(probabilites(&r.borrow(), &x.liste()?)),
        ("apprendre", [Net(r), x, y, p]) => F(apprendre(
            &mut r.borrow_mut(),
            &x.liste()?,
            y.entier()?,
            p.reel()?,
        )),
        ("entrainer_gpu", [Net(r), x, A(y), n, p]) => {
            let classes = y.iter().map(Valeur::entier).collect::<R<Vec<_>>>()?;
            F(entrainer_gpu(
                &mut r.borrow_mut(),
                &x.liste()?,
                &classes,
                n.entier()?,
                p.reel()?,
            ))
        }
        ("modele_texte", [T(s), k, h]) => Texte(Rc::new(RefCell::new(modele_texte(
            s,
            k.entier()?,
            h.entier()?,
        )))),
        ("entrainer_texte", [Texte(m), T(s), t, p]) => F(entrainer_texte(
            &mut m.borrow_mut(),
            s,
            t.entier()?,
            p.reel()?,
        )),
        ("entrainer_texte_gpu", [Texte(m), T(s), t, p]) => F(entrainer_texte_gpu(
            &mut m.borrow_mut(),
            s,
            t.entier()?,
            p.reel()?,
        )),
        ("generer_texte", [Texte(m), T(s), n]) => T(generer_texte(&m.borrow(), s, n.entier()?)),
        _ => return Err(format!("appel ou arguments invalides pour {nom}")),
    })
}

fn pop(v: &mut Vec<Valeur>) -> R<Valeur> {
    v.pop().ok_or("pile vide".into())
}
fn retirer(v: &mut Vec<Valeur>, n: usize) -> R<Vec<Valeur>> {
    Ok(v.split_off(v.len().checked_sub(n).ok_or("arguments manquants")?))
}
fn indice(s: &str) -> R<usize> {
    s.parse().map_err(|_| "indice invalide".into())
}
fn signature(s: &str) -> R<(&str, usize)> {
    let (id, n) = s.split_once(' ').ok_or("signature invalide")?;
    Ok((id, indice(n)?))
}

#[derive(Default)]
struct Cadre {
    ip: usize,
    pile: Vec<Valeur>,
    locaux: Vec<Valeur>,
}

pub(super) fn executer(code: &[Instruction]) -> R<i32> {
    let mut fonctions = HashMap::new();
    for (i, Instruction(op, s)) in code.iter().enumerate() {
        if *op == Fonction {
            fonctions.insert(signature(s)?, i + 1);
        }
    }
    let mut cadre = Cadre {
        ip: *fonctions
            .get(&("principal", 0))
            .ok_or("principal introuvable")?,
        ..Cadre::default()
    };
    let mut appels: Vec<Cadre> = vec![];
    loop {
        let Instruction(op, s) = code.get(cadre.ip).ok_or("adresse de saut invalide")?;
        cadre.ip += 1;
        let pile = &mut cadre.pile;
        match op {
            Fonction | Fin => return Err("fin de fonction inattendue".into()),
            Const => pile.push(constante(s)?),
            Charge => pile.push(
                cadre
                    .locaux
                    .get(indice(s)?)
                    .ok_or("variable non initialisée")?
                    .clone(),
            ),
            Range => {
                let id = indice(s)?;
                if id > 65535 {
                    return Err("trop de variables".into());
                }
                if id >= cadre.locaux.len() {
                    cadre.locaux.resize(id + 1, Vide);
                }
                cadre.locaux[id] = pop(pile)?;
            }
            Change => {
                let x = pop(pile)?;
                let i = pop(pile)?.entier()?;
                let Some(A(v)) = cadre.locaux.get_mut(indice(s)?) else {
                    return Err("tableau attendu".into());
                };
                *Rc::make_mut(v).get_mut(i).ok_or("indice hors limites")? = x;
            }
            Indice => {
                let i = pop(pile)?.entier()?;
                let A(v) = pop(pile)? else {
                    return Err("tableau attendu".into());
                };
                pile.push(v.get(i).ok_or("indice hors limites")?.clone());
            }
            Tableau => {
                let v = retirer(pile, indice(s)?)?;
                pile.push(A(Rc::new(v)));
            }
            Repete => {
                let n = pop(pile)?.entier()?;
                if n > 4_000_000 {
                    return Err("tableau H2B trop grand".into());
                }
                let x = pop(pile)?;
                pile.push(A(Rc::new(vec![x; n])));
            }
            Binaire => {
                let b = pop(pile)?;
                let a = pop(pile)?;
                pile.push(binaire(s, a, b)?);
            }
            Unaire => {
                let x = match (s.as_str(), pop(pile)?) {
                    ("-", I(n)) => I(n.checked_neg().ok_or("débordement")?),
                    ("-", F(x)) => F(-x),
                    ("!" | "~", I(n)) => I(!n),
                    ("!", B(v)) => B(!v),
                    _ => return Err("opération unaire invalide".into()),
                };
                pile.push(x);
            }
            Appel => {
                let sig = signature(s)?;
                let args = retirer(pile, sig.1)?;
                if let Some(&ip) = fonctions.get(&sig) {
                    if appels.len() >= 4096 {
                        return Err("trop d’appels imbriqués".into());
                    }
                    appels.push(cadre);
                    cadre = Cadre {
                        ip,
                        locaux: args,
                        pile: vec![],
                    };
                } else {
                    pile.push(appel(sig.0, &args)?);
                }
            }
            Retour => {
                let x = if s == "1" { pop(pile)? } else { Vide };
                if let Some(mut ancien) = appels.pop() {
                    ancien.pile.push(x);
                    cadre = ancien;
                } else {
                    return match x {
                        I(n) => i32::try_from(n).map_err(|_| "code de sortie invalide".into()),
                        Vide => Ok(0),
                        _ => Err("principal doit renvoyer un entier ou rien".into()),
                    };
                }
            }
            Affiche => {
                for x in retirer(pile, indice(s)?)? {
                    print!("{}", x.afficher()?);
                }
                println!();
            }
            Verifie => {
                if !matches!(pop(pile)?, B(true)) {
                    return Err(format!("Échec — {s}"));
                }
            }
            Double => pile.push(pile.last().ok_or("pile vide")?.clone()),
            Jette => {
                pop(pile)?;
            }
            Saute => cadre.ip = indice(s)?,
            SiFaux => match pop(pile)? {
                B(false) => cadre.ip = indice(s)?,
                B(true) => (),
                _ => return Err("condition booléenne attendue".into()),
            },
        }
    }
}
