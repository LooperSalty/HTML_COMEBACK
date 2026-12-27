use super::{
    Instruction,
    Op::{self, *},
};
use crate::{balises::Balise, biblio, erreur, expressions, Fragment, Resultat};
use std::collections::{BTreeMap, BTreeSet};

// Conserver les annotations séparément pour garder le format H2B v1 stable.
#[derive(Default)]
pub(super) struct Programme {
    pub code: Vec<Instruction>,
    pub positions: Vec<usize>,
    pub annotations: BTreeMap<usize, String>,
    pub emprunts: BTreeMap<usize, bool>,
}

#[derive(Default)]
struct Compilateur {
    natif: bool,
    ir: Programme,
    position: usize,
    fonctions: BTreeMap<String, usize>,
    imports: BTreeSet<String>,
    locaux: BTreeMap<String, (usize, bool)>,
    prochain: usize,
    boucles: Vec<Vec<(usize, bool)>>,
}
impl Compilateur {
    fn emit(&mut self, op: Op, param: impl ToString) -> usize {
        self.ir.positions.push(self.position);
        self.ir.code.push(Instruction(op, param.to_string()));
        self.ir.code.len() - 1
    }
    fn ici(&mut self, i: usize) {
        self.ir.code[i].1 = self.ir.code.len().to_string();
    }
    fn declarer(&mut self, nom: &str, modifiable: bool) -> usize {
        let id = self.prochain;
        self.prochain += 1;
        self.locaux.insert(nom.into(), (id, modifiable));
        id
    }
    fn chercher(&self, t: Fragment, modif: bool) -> Resultat<usize> {
        let &(id, m) = self
            .locaux
            .get(t.texte)
            .ok_or_else(|| erreur(t.position, format!("variable inconnue « {} »", t.texte)))?;
        if modif && !m {
            return Err(erreur(t.position, "variable immuable"));
        }
        Ok(id)
    }
    fn expr(&mut self, f: Fragment) -> Resultat<()> {
        let mut a = Analyse::new(self, f)?;
        a.expr(0, 0)?;
        a.fin()
    }
    fn bloc(&mut self, b: &Balise) -> Resultat<()> {
        let env = self.locaux.clone();
        let mut iter = b.enfants.iter().peekable();
        while let Some(t) = iter.next() {
            self.position = t.position;
            match t.nom {
                "var" | "fixe" => {
                    t.verifier(true, &["nom", "type", "valeur"])?;
                    if let Some(ty) = t.option("type") {
                        expressions::ty(ty)?;
                    }
                    self.expr(t.attr("valeur")?)?;
                    let id = self.declarer(nom(t)?, t.nom == "var");
                    let affectation = self.emit(Range, id);
                    if let Some(ty) = t.option("type") {
                        self.ir.annotations.insert(affectation, ty.texte.into());
                    }
                }
                "modifier" => {
                    t.verifier(true, &["cible", "op", "valeur"])?;
                    let mut a = Analyse::new(self, t.attr("cible")?)?;
                    let cible = a.prendre()?;
                    let id = a.c.chercher(cible, true)?;
                    let index = a.accepter("[");
                    if index {
                        a.expr(0, 0)?;
                        a.exiger("]")?;
                    }
                    a.fin()?;
                    if let Some(op) = t.option("op") {
                        if !matches!(
                            op.texte,
                            "+" | "-" | "*" | "/" | "%" | "<<" | ">>" | "&" | "|" | "^"
                        ) {
                            return Err(erreur(op.position, "opérateur invalide"));
                        }
                        if index {
                            return Err(erreur(
                                t.position,
                                "affectation composée indexée réservée au moteur --rust",
                            ));
                        }
                        self.emit(Charge, id);
                        self.expr(t.attr("valeur")?)?;
                        self.emit(Binaire, op.texte);
                    } else {
                        self.expr(t.attr("valeur")?)?;
                    }
                    self.emit(if index { Change } else { Range }, id);
                }
                "verifier" => {
                    t.verifier(true, &["test", "message"])?;
                    let f = t.attr("test")?;
                    self.expr(f)?;
                    self.emit(Verifie, t.option("message").unwrap_or(f).texte);
                }
                "afficher" | "retour" | "appel" => {
                    if t.nom == "retour" && t.contenu.is_none() {
                        t.verifier(true, &[])?;
                        self.emit(Retour, 0);
                        continue;
                    }
                    t.verifier(false, &[])?;
                    let f = t
                        .contenu
                        .ok_or_else(|| erreur(t.position, "expression attendue"))?;
                    if t.nom == "afficher" {
                        let mut a = Analyse::new(self, f)?;
                        let n = a.liste("", 0)?;
                        a.fin()?;
                        self.emit(Affiche, n);
                    } else {
                        self.expr(f)?;
                        self.emit(if t.nom == "retour" { Retour } else { Jette }, 1);
                    }
                }
                "si" => {
                    let mut sorties = vec![];
                    let mut branche = t;
                    loop {
                        self.position = branche.position;
                        branche.verifier(false, &["test"])?;
                        self.expr(branche.attr("test")?)?;
                        let faux = self.emit(SiFaux, 0);
                        self.bloc(branche)?;
                        sorties.push(self.emit(Saute, 0));
                        self.ici(faux);
                        if let Some(suite) = iter.next_if(|s| s.nom == "sinonsi") {
                            branche = suite;
                            continue;
                        }
                        if let Some(suite) = iter.next_if(|s| s.nom == "sinon") {
                            suite.verifier(false, &[])?;
                            self.bloc(suite)?;
                        }
                        break;
                    }
                    for i in sorties {
                        self.ici(i);
                    }
                }
                "tantque" | "pour" => {
                    let avant = self.locaux.clone();
                    let debut;
                    let mut compteur = None;
                    if t.nom == "pour" {
                        t.verifier(false, &["nom", "de", "a"])?;
                        self.expr(t.attr("de")?)?;
                        self.expr(t.attr("a")?)?;
                        let limite = self.declarer("#", false);
                        let i = self.declarer(nom(t)?, false);
                        compteur = Some(i);
                        self.emit(Range, limite);
                        self.emit(Range, i);
                        debut = self.emit(Charge, i);
                        self.emit(Charge, limite);
                        self.emit(Binaire, "<");
                    } else {
                        t.verifier(false, &["test"])?;
                        debut = self.ir.code.len();
                        self.expr(t.attr("test")?)?;
                    }
                    let fin = self.emit(SiFaux, 0);
                    self.boucles.push(vec![]);
                    self.bloc(t)?;
                    let suite = self.ir.code.len();
                    if let Some(i) = compteur {
                        self.emit(Charge, i);
                        self.emit(Const, 1);
                        self.emit(Binaire, "+");
                        self.emit(Range, i);
                    }
                    self.emit(Saute, debut);
                    self.ici(fin);
                    for (i, continuer) in self.boucles.pop().unwrap() {
                        if continuer {
                            self.ir.code[i].1 = suite.to_string()
                        } else {
                            self.ici(i)
                        }
                    }
                    self.locaux = avant;
                }
                "arreter" | "continuer" => {
                    t.verifier(true, &[])?;
                    let i = self.emit(Saute, 0);
                    self.boucles
                        .last_mut()
                        .ok_or_else(|| erreur(t.position, "hors boucle"))?
                        .push((i, t.nom == "continuer"));
                }
                _ => {
                    return Err(erreur(
                        t.position,
                        format!("<{}> indisponible ici, essayez le moteur --rust", t.nom),
                    ))
                }
            }
        }
        self.locaux = env;
        Ok(())
    }
}

fn nom<'a>(b: &Balise<'a>) -> Resultat<&'a str> {
    let f = b.attr("nom")?;
    expressions::ident(f)?;
    Ok(f.texte.trim())
}

pub(super) fn generer(p: &Balise, tests: bool, natif: bool) -> Resultat<Programme> {
    if p.nom != "programme" {
        return Err(erreur(p.position, "<programme> attendu"));
    }
    p.verifier(false, &[])?;
    let mut c = Compilateur {
        natif,
        ..Default::default()
    };
    let mut corps = vec![];
    for t in &p.enfants {
        match t.nom {
            "importer" => {
                t.verifier(true, &["nom"])?;
                let lib = t.attr("nom")?;
                let (_, _, noms) = biblio::MODULES
                    .iter()
                    .find(|m| m.0 == lib.texte)
                    .ok_or_else(|| erreur(lib.position, "bibliothèque inconnue"))?;
                c.imports.extend(noms.iter().map(|n| n.to_string()));
            }
            "fonction" => {
                t.verifier(false, &["nom", "params", "retour"])?;
                let id = nom(t)?;
                let mut args = vec![];
                if let Some(f) = t.option("params") {
                    expressions::params(f)?;
                    for param in f.texte.split(',').filter(|s| !s.trim().is_empty()) {
                        let (arg, ty) = param.split_once(':').unwrap();
                        let modifiable = ty.trim().starts_with("&mut");
                        if modifiable && !natif {
                            return Err(erreur(
                                f.position,
                                "paramètres &mut réservés au mode natif",
                            ));
                        }
                        args.push((arg.trim(), modifiable));
                    }
                }
                if let Some(ret) = t.option("retour") {
                    expressions::ty(ret)?;
                }
                if c.fonctions.insert(id.into(), args.len()).is_some() {
                    return Err(erreur(t.position, "fonction en double"));
                }
                corps.push((t, id, args));
            }
            "test" if tests => {
                t.verifier(false, &["nom"])?;
                nom(t)?;
                corps.push((t, "$test", vec![]));
            }
            "test" => continue,
            _ => {
                return Err(erreur(
                    t.position,
                    format!("<{}> indisponible en H2B", t.nom),
                ))
            }
        }
    }
    if c.fonctions.get("principal") != Some(&0) {
        return Err(erreur(0, "principal sans paramètres attendu"));
    }
    for (t, id, args) in corps {
        c.position = t.position;
        c.locaux.clear();
        c.prochain = 0;
        c.emit(Fonction, format!("{id} {}", args.len()));
        for (arg, modifiable) in args {
            c.declarer(arg, modifiable);
        }
        c.bloc(t)?;
        c.position = t.position;
        c.emit(Retour, 0);
    }
    c.emit(Fin, "");
    Ok(c.ir)
}

struct Analyse<'a, 'b> {
    c: &'a mut Compilateur,
    mots: Vec<Fragment<'b>>,
    i: usize,
}
impl<'a, 'b> Analyse<'a, 'b> {
    fn new(c: &'a mut Compilateur, f: Fragment<'b>) -> Resultat<Self> {
        Ok(Self {
            c,
            mots: expressions::decouper(f)?,
            i: 0,
        })
    }
    fn ici(&self) -> Fragment<'b> {
        self.mots[self.i]
    }
    fn prendre(&mut self) -> Resultat<Fragment<'b>> {
        let f = self.ici();
        if f.texte.is_empty() {
            return Err(erreur(f.position, "expression incomplète"));
        }
        self.i += 1;
        Ok(f)
    }
    fn accepter(&mut self, s: &str) -> bool {
        if self.ici().texte == s {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn exiger(&mut self, s: &str) -> Resultat<()> {
        if !self.accepter(s) {
            return Err(erreur(self.ici().position, format!("« {s} » attendu")));
        }
        Ok(())
    }
    fn fin(&self) -> Resultat<()> {
        if self.ici().texte.is_empty() {
            Ok(())
        } else {
            Err(erreur(self.ici().position, "fin d’expression attendue"))
        }
    }
    fn liste(&mut self, fin: &str, d: usize) -> Resultat<usize> {
        let mut n = 0;
        if self.ici().texte != fin {
            loop {
                self.expr(0, d + 1)?;
                n += 1;
                if !self.accepter(",") {
                    break;
                }
            }
        }
        Ok(n)
    }
    fn expr(&mut self, min: u8, d: usize) -> Resultat<()> {
        let t = self.prendre()?;
        if d > 48 {
            return Err(erreur(t.position, "expression trop imbriquée"));
        }
        let s = t.texte;
        match s {
            "(" => {
                self.expr(0, d + 1)?;
                self.exiger(")")?;
            }
            "[" => {
                let n = self.liste("]", d)?;
                if n == 1 && self.accepter(";") {
                    self.expr(0, d + 1)?;
                    self.c.emit(Repete, "");
                } else {
                    self.c.emit(Tableau, n);
                }
                self.exiger("]")?;
            }
            "-" | "!" | "~" => {
                self.expr(11, d + 1)?;
                self.c.emit(Unaire, s);
            }
            "&" => {
                let modifiable = self.accepter("mut");
                if modifiable {
                    self.c.chercher(self.ici(), true)?;
                }
                self.expr(11, d + 1)?;
                if self.c.natif {
                    self.c
                        .ir
                        .emprunts
                        .insert(self.c.ir.code.len() - 1, modifiable);
                }
            }
            "vrai" | "faux" => {
                self.c.emit(Const, s);
            }
            _ if s.starts_with('"') || s.as_bytes()[0].is_ascii_digit() => {
                self.c.emit(Const, s);
            }
            _ if self.accepter("(") => {
                let (nom, n) = if s == "vers" || s == "lire" {
                    let ty = self.prendre()?.texte;
                    let appel = format!("{s}_{ty}");
                    if s == "vers" {
                        self.exiger(",")?;
                        self.expr(0, d + 1)?;
                    }
                    (appel, usize::from(s == "vers"))
                } else {
                    let n = self.liste(")", d)?;
                    if let Some(&requis) = self.c.fonctions.get(s) {
                        if n != requis {
                            return Err(erreur(t.position, "nombre d’arguments incorrect"));
                        }
                    } else if !self.c.imports.contains(s)
                        && !matches!(s, "longueur" | "racine" | "abs" | "ln" | "tanh" | "exp")
                    {
                        return Err(erreur(t.position, format!("fonction inconnue « {s} »")));
                    }
                    (s.into(), n)
                };
                self.exiger(")")?;
                self.c.emit(Appel, format!("{nom} {n}"));
            }
            _ => {
                let id = self.c.chercher(t, false)?;
                self.c.emit(Charge, id);
            }
        }
        loop {
            if self.accepter("[") {
                self.expr(0, d + 1)?;
                self.exiger("]")?;
                self.c.emit(Indice, "");
                continue;
            }
            let op = self.ici().texte;
            let Some(p) = expressions::priorite(op) else {
                break;
            };
            if p < min {
                break;
            }
            self.prendre()?;
            if matches!(op, "&&" | "||") {
                self.c.emit(Double, "");
                if op == "||" {
                    self.c.emit(Unaire, "!");
                }
                let saut = self.c.emit(SiFaux, 0);
                self.c.emit(Jette, "");
                self.expr(p + 1, d + 1)?;
                self.c.ici(saut);
            } else {
                self.expr(p + 1, d + 1)?;
                self.c.emit(Binaire, op);
            }
        }
        Ok(())
    }
}
