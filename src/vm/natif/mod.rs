// Génération directe de code Windows x64 depuis les instructions intermédiaires.
// La pile d'évaluation n'existe qu'à la compilation. Chaque valeur occupe une
// case fixe dans le cadre machine de la fonction.
mod bureau;
pub(crate) use bureau::bureau;
mod pe;
mod ty;
mod x64;
use super::{compilation, execution, Instruction, Op::*};
use crate::{balises, erreur, Resultat};
use pe::{Cible, Image};
use std::collections::{BTreeMap, BTreeSet};
use ty::Type::{self, *};
use x64::{EGAL, OVERFLOW};

type R<T> = Result<T, String>;
#[derive(Clone)]
struct Valeur {
    pos: i32,
    ty: Type,
    constante: Option<i64>,
    emprunt: Option<bool>,
    origine: Option<usize>,
    neuf: bool,
}

#[derive(Default)]
struct Cadre {
    cases: i32,
    sortants: usize,
    locaux: BTreeMap<usize, Valeur>,
    temporaires: Vec<i32>,
    pile: Vec<Valeur>,
    tampon: Option<i32>,
    logique: BTreeSet<usize>,
}
impl Cadre {
    fn reserver(&mut self, n: usize) -> R<i32> {
        if n > 496 || self.cases as usize + n > 496 {
            return Err("pile locale supérieure à 4 Ko".into());
        }
        self.cases += n as i32;
        Ok(-8 * self.cases)
    }
    fn depiler(&mut self) -> R<Valeur> {
        self.pile.pop().ok_or("expression sans valeur".into())
    }
    fn retirer(&mut self, n: usize) -> R<Vec<Valeur>> {
        Ok(self.pile.split_off(
            self.pile
                .len()
                .checked_sub(n)
                .ok_or("arguments manquants")?,
        ))
    }
    fn pousser(&mut self, m: &mut Image, ty: Type) -> R<()> {
        if self.pile.len() == self.temporaires.len() {
            let slot = self.reserver(1)?;
            self.temporaires.push(slot);
        }
        let pos = self.temporaires[self.pile.len()];
        m.stocke(pos);
        self.pile.push(Valeur {
            pos,
            ty,
            constante: None,
            emprunt: None,
            origine: None,
            neuf: false,
        });
        Ok(())
    }
    fn local(&self, id: usize) -> R<&Valeur> {
        self.locaux
            .get(&id)
            .ok_or("variable non initialisée".into())
    }
    fn affecter(&mut self, m: &mut Image, id: usize, ty: Type) -> R<()> {
        let pos = if let Some(var) = self.locaux.get(&id) {
            var.pos
        } else {
            self.reserver(1)?
        };
        m.stocke(pos);
        self.locaux.insert(
            id,
            Valeur {
                pos,
                ty,
                constante: None,
                emprunt: None,
                origine: None,
                neuf: false,
            },
        );
        Ok(())
    }
}

struct Fonction {
    debut: usize,
    fin: usize,
    params: Vec<(Type, bool)>,
    retour: Type,
    nom: String,
    test: bool,
}

fn index(s: &str) -> R<usize> {
    s.parse().map_err(|_| "indice interne invalide".into())
}

fn signatures(p: &balises::Balise, ir: &compilation::Programme) -> Resultat<Vec<Fonction>> {
    let mut defs = Vec::new();
    let mut noms = BTreeSet::new();
    let mut debuts = ir
        .code
        .iter()
        .enumerate()
        .filter(|(_, ins)| matches!(ins.0, super::Op::Fonction | Fin))
        .map(|(i, _)| i)
        .peekable();
    while let Some(i) = debuts.next() {
        let Some(&fin) = debuts.peek() else { break };
        let pos = ir.positions[i];
        let b = p.enfants.iter().find(|t| t.position == pos).unwrap();
        let nom = b.attr("nom")?.texte.trim().to_owned();
        let test = b.nom == "test";
        if !noms.insert((test, nom.clone())) {
            return Err(erreur(pos, "nom en double"));
        }
        let mut params = Vec::new();
        let mut args = BTreeSet::new();
        if let Some(f) = b.option("params") {
            for param in f.texte.split(',').filter(|x| !x.trim().is_empty()) {
                let (arg, t) = param.split_once(':').unwrap();
                if !args.insert(arg.trim()) {
                    return Err(erreur(pos, "paramètre en double"));
                }
                let t = t.trim();
                let mutable = t.starts_with("&mut");
                let contenu = t
                    .strip_prefix("&mut")
                    .or_else(|| t.strip_prefix('&'))
                    .unwrap_or(t);
                let ty = Type::lire(contenu).map_err(|e| erreur(pos, e))?;
                if matches!(ty, Type::Tableau(..)) != t.starts_with('&') {
                    return Err(erreur(
                        pos,
                        "passez les tableaux par & ou &mut, les scalaires par valeur",
                    ));
                }
                params.push((ty, mutable));
            }
        }
        let retour =
            Type::lire(b.option("retour").map_or("", |x| x.texte)).map_err(|e| erreur(pos, e))?;
        if matches!(retour, Type::Tableau(..))
            || (!test && nom == "principal" && !matches!(retour, Vide | Entier("i32")))
        {
            return Err(erreur(pos, "type de retour non géré en natif direct"));
        }
        defs.push(Fonction {
            debut: i,
            fin,
            params,
            retour,
            nom,
            test,
        });
    }
    Ok(defs)
}

// Suivre les branches jusqu'au retour implicite pour interdire les chemins
// sans valeur dans une fonction déclarant un résultat.
fn sans_retour(f: &Fonction, code: &[Instruction]) -> R<bool> {
    let mut vus = BTreeSet::new();
    let mut suivants = vec![f.debut + 1];
    while let Some(i) = suivants.pop() {
        if i == f.fin - 1 {
            return Ok(true);
        }
        if !vus.insert(i) {
            continue;
        }
        let Instruction(op, s) = &code[i];
        if matches!(op, Saute | SiFaux) {
            suivants.push(index(s)?)
        }
        if !matches!(op, Retour | Saute) {
            suivants.push(i + 1)
        }
    }
    Ok(false)
}

pub fn compiler(source: &str, tests: bool) -> Resultat<Vec<u8>> {
    let racine = charger(source)?;
    produire(&racine, tests)
}

pub fn verifier(source: &str) -> Resultat<()> {
    let racine = charger(source)?;
    produire(&racine, racine.enfants.iter().any(|b| b.nom == "test")).map(|_| ())
}

fn charger(source: &str) -> Resultat<balises::Balise<'_>> {
    let mut racine = balises::lire(source)?;
    let mut calcul = None;
    for t in &racine.enfants {
        match t.nom {
            "importer" if t.attr("nom")?.texte == "calcul" => {
                calcul = match calcul {
                    Some(_) => return Err(erreur(t.position, "import de calcul en double")),
                    None => Some(t.position),
                };
            }
            "structure" | "importer" => {
                return Err(erreur(
                    t.position,
                    format!("<{}> requiert le moteur étendu --rust", t.nom),
                ))
            }
            _ => (),
        }
    }
    if let Some(pos) = calcul {
        let module = balises::lire(include_str!("../../biblio/calcul.html2"))
            .map_err(|e| erreur(pos, e.message))?;
        for mut fonction in module.enfants {
            let nom = fonction.attr("nom")?.texte;
            if let Some(conflit) = racine.enfants.iter().find(|f| {
                f.nom == "fonction"
                    && f.option("nom")
                        .is_some_and(|a| a.texte.trim() == nom || a.texte.trim() == "softmax")
            }) {
                return Err(erreur(conflit.position, "fonction déjà définie par calcul"));
            }
            // Les signatures sont indexées par position. Distinguer les deux fichiers.
            fonction.position += source.len();
            racine.enfants.push(fonction);
        }
    }
    Ok(racine)
}

fn produire(racine: &balises::Balise, tests: bool) -> Resultat<Vec<u8>> {
    let ir = compilation::generer(racine, tests, true)?;
    let fonctions = signatures(racine, &ir)?;
    let mut m = Image::default();
    let debut = m.debut();
    // stdout binaire : comme la VM, écrire exactement les octets UTF-8 et LF.
    m.octets(&[0xb9, 1, 0, 0, 0, 0xba, 0, 0x80, 0, 0]);
    m.appel("_setmode");
    if tests {
        let mut total = 0;
        for f in fonctions.iter().filter(|f| f.test) {
            m.relatif(&[0xe8], Cible::Code(f.debut));
            m.litteral(0x0d, &format!("{} ... ok", f.nom));
            m.appel("puts");
            total += 1;
        }
        if total == 0 {
            return Err(erreur(0, "aucun bloc <test> trouvé"));
        }
        m.octets(&[0x31, 0xc9]);
    } else {
        let principal = fonctions
            .iter()
            .find(|f| !f.test && f.nom == "principal")
            .unwrap();
        m.relatif(&[0xe8], Cible::Code(principal.debut));
        m.octets(&[0x89, 0xc1]);
    }
    m.appel("exit");
    m.finir(debut, 0).map_err(|e| erreur(0, e))?;
    for f in &fonctions {
        let pos = ir.positions[f.debut];
        if f.retour != Vide && sans_retour(f, &ir.code).map_err(|e| erreur(pos, e))? {
            return Err(erreur(pos, "retour manquant sur un chemin de la fonction"));
        }
        m.marquer(f.debut);
        let entree = m.debut();
        let mut c = Cadre::default();
        for (i, (ty, _)) in f.params.iter().enumerate() {
            // Paramètres après l'adresse de retour, l'ancien RBP et les 32 octets réservés.
            m.charge(48 + 8 * i as i32);
            c.affecter(&mut m, i, ty.clone())
                .map_err(|e| erreur(pos, e))?;
        }
        for i in f.debut + 1..f.fin {
            m.marquer(i);
            c.instruction(&mut m, &ir, i, f, &fonctions)
                .map_err(|e| erreur(ir.positions[i], e))?;
            if let Some(&mutable) = ir.emprunts.get(&i) {
                let val = c.pile.last_mut().unwrap();
                if !matches!(val.ty, Type::Tableau(..)) {
                    return Err(erreur(
                        ir.positions[i],
                        "seuls les tableaux sont empruntables en natif direct",
                    ));
                }
                val.emprunt = Some(mutable);
            }
            if c.logique.contains(&(i + 1)) && c.pile.last().map(|x| &x.ty) != Some(&Bool) {
                return Err(erreur(ir.positions[i], "condition booléenne attendue"));
            }
        }
        m.finir(entree, 8 * (c.cases as usize + c.sortants))
            .map_err(|e| erreur(pos, e))?;
    }
    m.lier().map_err(|e| erreur(0, e))
}

impl Cadre {
    fn instruction(
        &mut self,
        m: &mut Image,
        ir: &compilation::Programme,
        i: usize,
        f: &Fonction,
        defs: &[Fonction],
    ) -> R<()> {
        let Instruction(op, s) = &ir.code[i];
        match op {
            Const => {
                use execution::Valeur as V;
                let mut constante = None;
                let ty = match execution::constante(s)? {
                    V::I(n) => {
                        m.imm(n);
                        constante = Some(n);
                        Entier("")
                    }
                    V::F(v) => {
                        m.imm(v.to_bits() as i64);
                        Reel
                    }
                    V::B(v) => {
                        m.imm(i64::from(v));
                        Bool
                    }
                    V::T(t) => {
                        m.litteral(5, &t);
                        Texte
                    }
                    _ => return Err("constante non prise en charge".into()),
                };
                self.pousser(m, ty)?;
                self.pile.last_mut().unwrap().constante = constante;
            }
            Charge => {
                let id = index(s)?;
                let v = self.local(id)?;
                m.charge(v.pos);
                self.pousser(m, v.ty.clone())?;
                let charge = self.pile.last_mut().unwrap();
                if matches!(charge.ty, Type::Tableau(..)) {
                    charge.origine = Some(id);
                    charge.emprunt = f.params.get(id).map(|(_, mutable)| *mutable);
                }
            }
            Range => {
                let v = self.depiler()?;
                let id = index(s)?;
                let annotation = ir.annotations.get(&i).map(|s| Type::lire(s)).transpose()?;
                let cible = annotation.or_else(|| self.locaux.get(&id).map(|x| x.ty.clone()));
                let ty = if let Some(ref t) = cible {
                    t.unifier(&v.ty)?
                } else {
                    v.ty.clone()
                };
                if matches!(ty, Vide) {
                    return Err("une variable doit avoir une valeur".into());
                }
                if let Type::Tableau(ref elem, n) = ty {
                    if !v.neuf || v.emprunt.is_some() || self.locaux.contains_key(&id) {
                        return Err("un tableau local doit être initialisé par un littéral".into());
                    }
                    if elem.bornes().is_some() {
                        for j in 0..n.unwrap_or(0) {
                            m.droite(v.pos);
                            m.octets(&[0x48, 0x8b, 0x81]);
                            m.entier((8 + 8 * j) as i32);
                            m.verifie_plage(elem);
                        }
                    }
                }
                m.charge(v.pos);
                m.verifie_plage(&ty);
                self.affecter(m, id, ty)?;
            }
            Binaire => {
                let b = self.depiler()?;
                let a = self.depiler()?;
                let ty = if matches!(s.as_str(), "<<" | ">>") && a.ty.entier() && b.ty.entier() {
                    a.ty.clone()
                } else {
                    a.ty.unifier(&b.ty)?
                };
                m.charge(a.pos);
                m.droite(b.pos);
                let res = m.calcul(s, &ty)?;
                self.pousser(m, res)?;
            }
            Unaire => {
                let v = self.depiler()?;
                m.charge(v.pos);
                match (s.as_str(), &v.ty) {
                    ("-", Reel) => {
                        m.octets(&[0x48, 0x0f, 0xba, 0xf8, 63]);
                    }
                    ("-", Entier(_)) => {
                        m.octets(&[0x48, 0xf7, 0xd8]);
                        m.si_erreur(OVERFLOW, "débordement entier", false);
                    }
                    ("!" | "~", Entier(_)) => {
                        m.octets(&[0x48, 0xf7, 0xd0]);
                        m.tronquer(&v.ty);
                    }
                    ("!" | "~", Bool) => m.octets(&[0x48, 0x83, 0xf0, 1]),
                    _ => return Err("opération unaire invalide".into()),
                }
                m.verifie_plage(&v.ty);
                self.pousser(m, v.ty)?;
            }
            Appel => {
                let (nom, n) = s.split_once(' ').unwrap();
                let mut args = self.retirer(index(n)?)?;
                // Le résultat de softmax ne doit pas référencer la pile de l'appelé.
                let mut resultat = None;
                let mut nom = nom;
                if nom == "softmax" && !defs.iter().any(|d| !d.test && d.nom == nom) {
                    let [v] = args.as_slice() else {
                        return Err("un vecteur attendu par softmax".into());
                    };
                    let Type::Tableau(ref elem, Some(n)) = v.ty else {
                        return Err(
                            "softmax exige un tableau de longueur connue en natif direct".into(),
                        );
                    };
                    if **elem != Reel {
                        return Err("softmax exige un tableau f64".into());
                    }
                    let base = self.reserver(n.saturating_add(1))?;
                    m.imm(n as i64);
                    m.stocke(base);
                    m.adresse(base);
                    let pos = self.reserver(1)?;
                    m.stocke(pos);
                    resultat = Some((pos, v.ty.clone()));
                    args.push(Valeur {
                        pos,
                        ty: v.ty.clone(),
                        constante: None,
                        emprunt: Some(true),
                        origine: None,
                        neuf: true,
                    });
                    nom = "html2_softmax";
                }
                let ty = if let Some(def) = defs.iter().find(|d| !d.test && d.nom == nom) {
                    self.sortants = self.sortants.max(args.len());
                    for (j, (v, (ty, mutable))) in args.iter().zip(&def.params).enumerate() {
                        ty.unifier(&v.ty)?;
                        if *mutable && v.emprunt != Some(true) {
                            return Err("tableau &mut attendu".into());
                        }
                        if let Some(id) = v.origine {
                            if args[..j].iter().any(|a| {
                                a.origine == Some(id)
                                    && (a.emprunt == Some(true) || v.emprunt == Some(true))
                            }) {
                                return Err("emprunts incompatibles du même tableau".into());
                            }
                        }
                        if let Type::Tableau(_, Some(n)) = ty {
                            m.charge(v.pos);
                            m.octets(&[0x48, 0x81, 0x38]);
                            m.entier(*n as i32);
                            m.si_erreur(x64::DIFFERENT, "longueur de tableau incorrecte", false);
                        }
                        m.charge(v.pos);
                        m.verifie_plage(ty);
                        m.octets(&[0x48, 0x89, 0x84, 0x24]);
                        m.entier(32 + 8 * j as i32);
                    }
                    m.relatif(&[0xe8], Cible::Code(def.debut));
                    def.retour.clone()
                } else {
                    self.integree(m, nom, &args)?
                };
                if let Some((pos, ty)) = resultat {
                    m.charge(pos);
                    self.pousser(m, ty)?;
                    self.pile.last_mut().unwrap().neuf = true;
                } else {
                    self.pousser(m, ty)?;
                }
            }
            Retour => {
                if s == "1" {
                    let v = self.depiler()?;
                    f.retour.unifier(&v.ty)?;
                    m.charge(v.pos);
                    m.verifie_plage(&f.retour);
                } else {
                    if i != f.fin - 1 && f.retour != Vide {
                        return Err("valeur de retour manquante".into());
                    }
                    m.octets(&[0x31, 0xc0]);
                }
                m.retour();
            }
            Saute => m.relatif(&[0xe9], Cible::Code(index(s)?)),
            SiFaux | Verifie => {
                let v = self.depiler()?;
                if v.ty != Bool {
                    return Err("condition booléenne attendue".into());
                }
                m.charge(v.pos);
                m.octets(&[0x48, 0x85, 0xc0]);
                if *op == SiFaux {
                    if !self.pile.is_empty() {
                        self.logique.insert(index(s)?);
                    }
                    m.relatif(&[0x0f, EGAL], Cible::Code(index(s)?));
                } else {
                    m.si_erreur(EGAL, &format!("Échec — {s}"), true);
                }
            }
            Double => {
                let v = self.pile.last().ok_or("pile vide")?;
                if v.ty != Bool {
                    return Err("condition booléenne attendue".into());
                }
                m.charge(v.pos);
                self.pousser(m, Bool)?;
            }
            Jette => {
                self.depiler()?;
            }
            Affiche => {
                for v in self.retirer(index(s)?)? {
                    m.charge(v.pos);
                    m.afficher(&v.ty)?;
                }
                m.litteral(0x0d, "");
                m.appel("puts");
            }
            super::Op::Tableau | Repete => {
                let (n, items) = if *op == Repete {
                    let n = self
                        .depiler()?
                        .constante
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or("longueur littérale attendue")?;
                    (n, self.retirer(1)?)
                } else {
                    let n = index(s)?;
                    (n, self.retirer(n)?)
                };
                let mut ty = Vide;
                for x in &items {
                    if matches!(x.ty, Type::Tableau(..) | Vide) {
                        return Err("tableau simple attendu".into());
                    }
                    ty = if ty == Vide {
                        x.ty.clone()
                    } else {
                        ty.unifier(&x.ty)?
                    };
                }
                let base = self.reserver(n.saturating_add(1))?;
                m.imm(n as i64);
                m.stocke(base);
                for j in 0..n {
                    m.charge(items[j % items.len()].pos);
                    m.stocke(base + 8 + 8 * j as i32);
                }
                m.adresse(base);
                self.pousser(m, Type::Tableau(Box::new(ty), Some(n)))?;
                self.pile.last_mut().unwrap().neuf = true;
            }
            Indice | Change => {
                let nouveau = if *op == Change {
                    Some(self.depiler()?)
                } else {
                    None
                };
                let j = self.depiler()?;
                if !j.ty.entier() {
                    return Err("indice entier attendu".into());
                }
                let tab = if nouveau.is_some() {
                    self.local(index(s)?)?.clone()
                } else {
                    self.depiler()?
                };
                let Type::Tableau(elem, _) = tab.ty else {
                    return Err("tableau attendu".into());
                };
                m.charge(tab.pos);
                m.droite(j.pos);
                m.octets(&[0x48, 0x3b, 0x08]); // cmp rcx,[rax] (comparaison non signée)
                m.si_erreur(0x83, "indice hors limites", false);
                if let Some(x) = nouveau {
                    elem.unifier(&x.ty)?;
                    m.octets(&[0x48, 0x8d, 0x4c, 0xc8, 8]); // rcx = &tab[j]
                    m.charge(x.pos);
                    m.verifie_plage(&elem);
                    m.octets(&[0x48, 0x89, 0x01]);
                } else {
                    m.octets(&[0x48, 0x8b, 0x44, 0xc8, 8]);
                    self.pousser(m, *elem)?;
                }
            }
            super::Op::Fonction | Fin => return Err("instruction interne inattendue".into()),
        }
        Ok(())
    }

    fn integree(&mut self, m: &mut Image, nom: &str, args: &[Valeur]) -> R<Type> {
        if let Some(t) = nom.strip_prefix("lire_") {
            let ty = Type::lire(t)?;
            let pos = if let Some(p) = self.tampon {
                p
            } else {
                let p = self.reserver(34)?;
                self.tampon = Some(p);
                p
            };
            m.lire(&ty, pos)?;
            return Ok(ty);
        }
        let [v] = args else {
            return Err(format!("un argument attendu pour {nom}"));
        };
        m.charge(v.pos);
        if let Some(t) = nom.strip_prefix("vers_") {
            let ty = Type::lire(t)?;
            if !ty.nombre() || !v.ty.nombre() {
                return Err("conversion numérique attendue".into());
            }
            if v.ty.entier() && ty == Reel {
                m.octets(&[0xf2, 0x48, 0x0f, 0x2a, 0xc0]);
                m.depuis_xmm();
            }
            if v.ty == Reel && ty.entier() {
                m.vers_xmm();
                m.octets(&[0xf2, 0x48, 0x0f, 0x2c, 0xc0]);
            }
            m.tronquer(&ty);
            m.verifie_plage(&ty);
            return Ok(ty);
        }
        if nom == "longueur" {
            match v.ty {
                Type::Tableau(..) => m.octets(&[0x48, 0x8b, 0x00]),
                Texte => {
                    m.octets(&[0x48, 0x89, 0xc1]);
                    m.appel("strlen");
                }
                _ => return Err("texte ou tableau attendu".into()),
            }
            return Ok(Entier("usize"));
        }
        if v.ty != Reel {
            return Err("argument f64 attendu".into());
        }
        m.vers_xmm();
        m.appel(match nom {
            "abs" => "fabs",
            "racine" => "sqrt",
            "tanh" => "tanh",
            "exp" => "exp",
            "ln" => "log",
            _ => return Err(format!("appel inconnu « {nom} »")),
        });
        m.depuis_xmm();
        Ok(Reel)
    }
}
