use crate::{erreur, Fragment, Resultat};
use std::collections::BTreeMap;

pub struct Balise<'a> {
    pub nom: &'a str,
    pub position: usize,
    pub enfants: Vec<Balise<'a>>,
    pub contenu: Option<Fragment<'a>>,
    attributs: BTreeMap<&'a str, Fragment<'a>>,
    fermee: bool,
}

impl<'a> Balise<'a> {
    pub fn option(&self, cle: &str) -> Option<Fragment<'a>> {
        self.attributs.get(cle).copied()
    }

    pub fn attr(&self, cle: &str) -> Resultat<Fragment<'a>> {
        self.option(cle).ok_or_else(|| {
            erreur(
                self.position,
                format!("attribut « {cle} » manquant dans <{}>", self.nom),
            )
        })
    }

    pub fn verifier(&self, ferme: bool, permis: &[&str]) -> Resultat<()> {
        if ferme != self.fermee {
            let forme = if ferme {
                "doit se terminer par />"
            } else {
                "demande une balise de fermeture"
            };
            return Err(erreur(self.position, format!("<{}> {forme}", self.nom)));
        }
        for (cle, val) in &self.attributs {
            if !permis.contains(cle) {
                return Err(erreur(
                    val.position,
                    format!("attribut « {cle} » inconnu dans <{}>", self.nom),
                ));
            }
        }
        Ok(())
    }
}

struct Lecteur<'a> {
    reste: &'a str,
    pos: usize,
}

impl<'a> Lecteur<'a> {
    fn prendre(&mut self, n: usize) -> &'a str {
        let (debut, fin) = self.reste.split_at(n);
        self.pos += n;
        self.reste = fin;
        debut
    }

    fn accepter(&mut self, s: &str) -> bool {
        if self.reste.starts_with(s) {
            self.prendre(s.len());
            true
        } else {
            false
        }
    }

    fn attendre(&mut self, s: &str) -> Resultat<()> {
        if !self.accepter(s) {
            return Err(erreur(self.pos, format!("« {s} » attendu")));
        }
        Ok(())
    }

    fn espaces(&mut self) {
        self.prendre(self.reste.len() - self.reste.trim_start().len());
    }

    fn separer(&mut self) -> Resultat<()> {
        loop {
            self.espaces();
            if !self.accepter("<!--") {
                return Ok(());
            }
            let n = self
                .reste
                .find("-->")
                .ok_or_else(|| erreur(self.pos, "commentaire non terminé"))?;
            self.prendre(n + 3);
        }
    }

    fn nom(&mut self) -> Resultat<&'a str> {
        let n = self
            .reste
            .bytes()
            .take_while(|c| c.is_ascii_alphabetic())
            .count();
        if n == 0 {
            return Err(erreur(self.pos, "nom de balise ou d’attribut attendu"));
        }
        Ok(self.prendre(n))
    }

    // Une fermeture écrite dans une chaîne appartient au texte à afficher.
    fn fin_expression(&self, fin: &str) -> Option<usize> {
        let mut chaine = false;
        let mut caracteres = self.reste.char_indices();
        while let Some((i, c)) = caracteres.next() {
            match c {
                '\\' if chaine => {
                    caracteres.next();
                }
                '"' => chaine = !chaine,
                '<' if !chaine && self.reste[i..].starts_with(fin) => return Some(i),
                _ => {}
            }
        }
        None
    }

    fn balise(&mut self, profondeur: usize) -> Resultat<Balise<'a>> {
        let position = self.pos;
        if profondeur > 100 {
            return Err(erreur(position, "trop de balises imbriquées"));
        }
        self.attendre("<")?;
        let nom = self.nom()?;
        let mut b = Balise {
            nom,
            position,
            attributs: BTreeMap::new(),
            enfants: Vec::new(),
            contenu: None,
            fermee: false,
        };
        loop {
            let avant = self.pos;
            self.espaces();
            if self.accepter("/>") {
                b.fermee = true;
                return Ok(b);
            }
            if self.accepter(">") {
                break;
            }
            if self.pos == avant {
                return Err(erreur(self.pos, "espace, > ou /> attendu"));
            }
            let cle = self.nom()?;
            self.espaces();
            self.attendre("=")?;
            self.espaces();
            let delim = match self.reste.chars().next() {
                Some(c @ ('"' | '\'')) => c,
                _ => return Err(erreur(self.pos, "valeur entre guillemets attendue")),
            };
            self.prendre(1);
            let n = self
                .reste
                .find(delim)
                .ok_or_else(|| erreur(self.pos, "guillemet manquant"))?;
            let value = Fragment {
                position: self.pos,
                texte: self.prendre(n),
            };
            self.prendre(1);
            if b.attributs.insert(cle, value).is_some() {
                return Err(erreur(
                    value.position,
                    format!("attribut « {cle} » en double"),
                ));
            }
        }

        // Ces trois balises contiennent des expressions, où < est un opérateur.
        if matches!(nom, "afficher" | "retour" | "appel") {
            let fin = format!("</{nom}>");
            let n = self
                .fin_expression(&fin)
                .ok_or_else(|| erreur(position, format!("{fin} manquant")))?;
            b.contenu = Some(Fragment {
                position: self.pos,
                texte: self.prendre(n),
            });
            self.prendre(fin.len());
            return Ok(b);
        }

        loop {
            self.separer()?;
            if self.reste.is_empty() {
                return Err(erreur(position, format!("</{nom}> manquant")));
            }
            if self.accepter("</") {
                let fin = self.nom()?;
                if fin != nom {
                    return Err(erreur(
                        self.pos - fin.len(),
                        format!("</{nom}> attendu, trouvé </{fin}>"),
                    ));
                }
                self.espaces();
                self.attendre(">")?;
                return Ok(b);
            }
            b.enfants.push(self.balise(profondeur + 1)?);
        }
    }
}

pub fn lire(source: &str) -> Resultat<Balise<'_>> {
    let mut l = Lecteur {
        reste: source,
        pos: 0,
    };
    l.accepter("\u{feff}");
    l.separer()?;
    let racine = l.balise(0)?;
    l.separer()?;
    if !l.reste.is_empty() {
        return Err(erreur(l.pos, "contenu après la racine"));
    }
    Ok(racine)
}
