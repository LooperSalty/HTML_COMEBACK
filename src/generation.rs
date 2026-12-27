use crate::balises::Balise;
use crate::expressions::{expression, ident, liste, params, ty};
use crate::{erreur, Code, Resultat};

impl Code {
    fn ligne(&mut self, b: &Balise, niveau: usize, code: &str) {
        self.rust.push_str(&"    ".repeat(niveau));
        self.rust.push_str(code);
        self.rust.push('\n');
        self.positions.push(b.position);
    }

    fn instructions(&mut self, parent: &Balise, niveau: usize, boucle: bool) -> Resultat<()> {
        let mut suite_si = false;
        for b in &parent.enfants {
            let emit = |code: &mut Code, s: &str| code.ligne(b, niveau, s);
            match b.nom {
                "var" | "fixe" => {
                    b.verifier(true, &["nom", "type", "valeur"])?;
                    let mode = if b.nom == "var" { "mut " } else { "" };
                    let nom = ident(b.attr("nom")?)?;
                    let annotation = b
                        .option("type")
                        .map(ty)
                        .transpose()?
                        .map(|t| format!(": {t}"))
                        .unwrap_or_default();
                    let valeur = expression(b.attr("valeur")?)?;
                    emit(self, &format!("let {mode}{nom}{annotation} = {valeur};"));
                }
                "modifier" => {
                    b.verifier(true, &["cible", "valeur"])?;
                    let cible = expression(b.attr("cible")?)?;
                    let valeur = expression(b.attr("valeur")?)?;
                    emit(self, &format!("{cible} = {valeur};"));
                }
                "afficher" | "appel" | "retour" => {
                    if b.nom == "retour" && b.contenu.is_none() {
                        b.verifier(true, &[])?;
                        emit(self, "return;");
                    } else {
                        b.verifier(false, &[])?;
                        let f = b.contenu.expect("contenu de la balise");
                        match b.nom {
                            "afficher" => {
                                let args = liste(f)?;
                                let format = "{}".repeat(args.len());
                                emit(
                                    self,
                                    &format!("println!(\"{format}\", {});", args.join(", ")),
                                );
                            }
                            "appel" => emit(self, &format!("{};", expression(f)?)),
                            _ => emit(self, &format!("return {};", expression(f)?)),
                        }
                    }
                }
                "arreter" | "continuer" => {
                    b.verifier(true, &[])?;
                    if !boucle {
                        return Err(erreur(b.position, format!("<{}> hors d’une boucle", b.nom)));
                    }
                    emit(
                        self,
                        if b.nom == "arreter" {
                            "break;"
                        } else {
                            "continue;"
                        },
                    );
                }
                "si" | "sinonsi" | "sinon" | "tantque" | "pour" | "dangereux" => {
                    if matches!(b.nom, "sinonsi" | "sinon") && !suite_si {
                        return Err(erreur(
                            b.position,
                            format!("<{}> doit suivre </si> ou </sinonsi>", b.nom),
                        ));
                    }
                    let entete = match b.nom {
                        "si" | "sinonsi" | "tantque" => {
                            b.verifier(false, &["test"])?;
                            let mot = match b.nom {
                                "si" => "if",
                                "sinonsi" => "else if",
                                _ => "while",
                            };
                            format!("{mot} {} {{", expression(b.attr("test")?)?)
                        }
                        "pour" => {
                            b.verifier(false, &["nom", "de", "a"])?;
                            let nom = ident(b.attr("nom")?)?;
                            let debut = expression(b.attr("de")?)?;
                            let fin = expression(b.attr("a")?)?;
                            format!("for {nom} in {debut}..{fin} {{")
                        }
                        _ => {
                            b.verifier(false, &[])?;
                            if b.nom == "sinon" {
                                "else {".into()
                            } else {
                                "unsafe {".into()
                            }
                        }
                    };
                    emit(self, &entete);
                    self.instructions(
                        b,
                        niveau + 1,
                        boucle || matches!(b.nom, "pour" | "tantque"),
                    )?;
                    emit(self, "}");
                }
                _ => {
                    return Err(erreur(
                        b.position,
                        format!("instruction <{}> inconnue", b.nom),
                    ))
                }
            }
            suite_si = matches!(b.nom, "si" | "sinonsi");
        }
        Ok(())
    }

    fn structure(&mut self, b: &Balise) -> Resultat<()> {
        b.verifier(false, &["nom"])?;
        let nom = ident(b.attr("nom")?)?;
        self.ligne(b, 0, "#[repr(C)]");
        self.ligne(b, 0, &format!("struct {nom} {{"));
        for c in &b.enfants {
            if c.nom != "champ" {
                return Err(erreur(c.position, "<champ> attendu"));
            }
            c.verifier(true, &["nom", "type"])?;
            let id = ident(c.attr("nom")?)?;
            let ty = ty(c.attr("type")?)?;
            self.ligne(c, 1, &format!("{id}: {ty},"));
        }
        self.ligne(b, 0, "}");
        Ok(())
    }
}

pub fn generer(racine: &Balise) -> Resultat<Code> {
    if racine.nom != "programme" {
        return Err(erreur(racine.position, "racine <programme> attendue"));
    }
    racine.verifier(false, &[])?;
    let mut code = Code {
        rust: String::new(),
        positions: Vec::new(),
    };
    for ligne in include_str!("lecture.rs.txt").lines() {
        code.ligne(racine, 0, ligne);
    }
    let mut principal = false;
    for b in &racine.enfants {
        match b.nom {
            "structure" => code.structure(b)?,
            "fonction" => {
                b.verifier(false, &["nom", "params", "retour"])?;
                let nom = ident(b.attr("nom")?)?;
                let args = b
                    .option("params")
                    .map(params)
                    .transpose()?
                    .unwrap_or_default();
                let retour = b
                    .option("retour")
                    .map(ty)
                    .transpose()?
                    .unwrap_or_else(|| "()".into());
                if nom == "b_principal" {
                    if principal {
                        return Err(erreur(b.position, "fonction principal en double"));
                    }
                    if !args.is_empty() || !matches!(retour.as_str(), "()" | "i32") {
                        return Err(erreur(
                            b.position,
                            "principal doit être sans paramètres, sans retour ou avec retour i32",
                        ));
                    }
                    principal = true;
                    let main = if retour == "i32" {
                        "fn main() { std::process::exit(b_principal()); }"
                    } else {
                        "fn main() { b_principal(); }"
                    };
                    code.ligne(b, 0, main);
                }
                code.ligne(b, 0, &format!("fn {nom}({args}) -> {retour} {{"));
                code.instructions(b, 1, false)?;
                code.ligne(b, 0, "}");
            }
            _ => return Err(erreur(b.position, "<fonction> ou <structure> attendu")),
        }
    }
    if !principal {
        return Err(erreur(racine.position, "fonction « principal » manquante"));
    }
    Ok(code)
}
