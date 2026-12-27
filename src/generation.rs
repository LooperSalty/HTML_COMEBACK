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

    fn instructions(
        &mut self,
        parent: &Balise,
        niveau: usize,
        boucle: bool,
        source: &str,
    ) -> Resultat<()> {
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
                    b.verifier(true, &["cible", "valeur", "op"])?;
                    let cible = expression(b.attr("cible")?)?;
                    let valeur = expression(b.attr("valeur")?)?;
                    let op = match b.option("op") {
                        None => "",
                        Some(f)
                            if matches!(
                                f.texte,
                                "+" | "-" | "*" | "/" | "%" | "&" | "|" | "^" | "<<" | ">>"
                            ) =>
                        {
                            f.texte
                        }
                        Some(f) => {
                            return Err(erreur(f.position, "opérateur d’affectation inconnu"))
                        }
                    };
                    emit(self, &format!("{cible} {op}= {valeur};"));
                }
                "verifier" => {
                    b.verifier(true, &["test", "message"])?;
                    let test = b.attr("test")?;
                    let condition = expression(test)?;
                    let ligne = source[..b.position].bytes().filter(|&x| x == b'\n').count() + 1;
                    let message = b.option("message").unwrap_or(test).texte;
                    let detail = format!("Échec ligne {ligne} — {message}");
                    emit(
                        self,
                        &format!(r#"assert!({condition}, "{{}}", {detail:?});"#),
                    );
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
                        source,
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

pub fn generer(racine: &Balise, source: &str) -> Resultat<Code> {
    if racine.nom != "programme" {
        return Err(erreur(racine.position, "racine <programme> attendue"));
    }
    racine.verifier(false, &[])?;
    let mut code = Code {
        rust: String::new(),
        tests: 0,
        positions: Vec::new(),
    };
    for ligne in include_str!("lecture.rs.txt").lines() {
        code.ligne(racine, 0, ligne);
    }
    let mut principal = false;
    let mut imports = std::collections::BTreeSet::new();
    for b in racine.enfants.iter().filter(|b| b.nom == "importer") {
        b.verifier(true, &["nom"])?;
        let nom = b.attr("nom")?.texte;
        if !crate::biblio::MODULES.iter().any(|m| m.0 == nom) {
            return Err(erreur(
                b.position,
                format!("bibliothèque « {nom} » inconnue"),
            ));
        }
        imports.insert(nom);
    }
    for &(module, contenu, noms) in crate::biblio::MODULES {
        if imports.contains(module) || (module == "calcul" && !imports.is_empty()) {
            code.ligne(racine, 0, &format!("mod {module} {{"));
            for ligne in contenu.lines() {
                if ligne.starts_with("const CUDA:") {
                    code.ligne(
                        racine,
                        1,
                        &format!("const CUDA: &str = {:?};", include_str!("biblio/cuda.py")),
                    );
                } else {
                    code.ligne(racine, 1, ligne);
                }
            }
            code.ligne(racine, 0, "}");
            if imports.contains(module) {
                for nom in noms {
                    code.ligne(racine, 0, &format!("use {module}::{nom} as b_{nom};"));
                }
            }
        }
    }
    for b in &racine.enfants {
        match b.nom {
            "importer" => continue,
            "structure" => code.structure(b)?,
            "test" => {
                b.verifier(false, &["nom"])?;
                let id = ident(b.attr("nom")?)?;
                code.tests += 1;
                code.ligne(b, 0, &format!("#[test] fn test_{id}() {{"));
                code.instructions(b, 1, false, source)?;
                code.ligne(b, 0, "}");
            }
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
                code.instructions(b, 1, false, source)?;
                code.ligne(b, 0, "}");
            }
            _ => {
                return Err(erreur(
                    b.position,
                    "<fonction>, <test> ou <structure> attendu",
                ))
            }
        }
    }
    if !principal {
        return Err(erreur(racine.position, "fonction « principal » manquante"));
    }
    Ok(code)
}
