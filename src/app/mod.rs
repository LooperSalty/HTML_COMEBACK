use crate::{
    balises::{self, Balise},
    erreur, expressions, Fragment, Resultat,
};
use std::collections::BTreeSet;

mod export;
pub use export::exporter;

pub fn est_application(source: &str) -> bool {
    balises::lire(source).is_ok_and(|racine| racine.nom == "application")
}

pub struct Application {
    titre: String,
    id: String,
    page: String,
}

fn html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn chaine(s: &str) -> String {
    let mut res = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => res.push_str("\\\""),
            '\\' => res.push_str("\\\\"),
            '<' | '\u{2028}' | '\u{2029}' | '\x00'..='\x1f' => {
                res.push_str(&format!("\\u{:04x}", c as u32))
            }
            _ => res.push(c),
        }
    }
    res.push('"');
    res
}

#[derive(Default)]
struct Interface {
    etats: BTreeSet<String>,
    corps: String,
    init: String,
    rendu: String,
    compteur: usize,
}

impl Interface {
    fn ident(&self, f: Fragment) -> Resultat<String> {
        let id = expressions::ident(f)?;
        if !self.etats.contains(&id) {
            return Err(erreur(f.position, format!("état « {} » inconnu", f.texte)));
        }
        Ok(format!("s.{id}"))
    }

    fn expr(&self, f: Fragment) -> Resultat<String> {
        // Valider la grammaire commune puis traduire uniquement les opérations
        // prises en charge dans les interfaces, sans évaluer de code utilisateur.
        expressions::expression(f)?;
        let mut res = String::new();
        for t in expressions::decouper(f)? {
            let code = match t.texte {
                "" => break,
                "vrai" => "true".into(),
                "faux" => "false".into(),
                "==" => "===".into(),
                "!=" => "!==".into(),
                "(" | ")" | "+" | "-" | "!" | "*" | "/" | "%" | "<" | ">" | ">=" | "<=" | "&&"
                | "||" => t.texte.into(),
                "abs" => "Math.abs".into(),
                "racine" => "Math.sqrt".into(),
                s if s.starts_with('"') => s.replace('<', "\\u003c"),
                s if s.parse::<f64>().is_ok() && s.starts_with(|c: char| c.is_ascii_digit()) => {
                    s.into()
                }
                _ => self.ident(t)?,
            };
            res.push_str(&code);
            res.push(' ');
        }
        Ok(res)
    }

    fn actions(&self, parent: &Balise) -> Resultat<String> {
        let mut js = String::new();
        for t in &parent.enfants {
            match t.nom {
                "modifier" => {
                    t.verifier(true, &["cible", "valeur", "op"])?;
                    let cible = self.ident(t.attr("cible")?)?;
                    let op = t.option("op").map_or("", |f| f.texte);
                    if !matches!(op, "" | "+" | "-" | "*" | "/" | "%") {
                        return Err(erreur(t.position, "opérateur non géré"));
                    }
                    let valeur = self.expr(t.attr("valeur")?)?;
                    js.push_str(&format!("{cible} {op}= {valeur};\n"));
                }
                "si" => {
                    t.verifier(false, &["test"])?;
                    js.push_str(&format!(
                        "if ({}) {{ {} }}\n",
                        self.expr(t.attr("test")?)?,
                        self.actions(t)?
                    ));
                }
                _ => return Err(erreur(t.position, "action <modifier> ou <si> attendue")),
            }
        }
        Ok(js)
    }
    fn vues(&mut self, parent: &Balise) -> Resultat<()> {
        for b in &parent.enfants {
            self.compteur += 1;
            let id = format!("v{}", self.compteur);
            let vue = format!("document.getElementById('{id}')");
            match b.nom {
                "etat" if parent.nom == "application" => continue,
                "ligne" | "panneau" | "si" => {
                    let classe = match b.nom {
                        "ligne" => {
                            b.verifier(false, &[])?;
                            "ligne"
                        }
                        "si" => {
                            b.verifier(false, &["test"])?;
                            self.rendu.push_str(&format!(
                                "{vue}.hidden = !({});\n",
                                self.expr(b.attr("test")?)?
                            ));
                            ""
                        }
                        _ => {
                            b.verifier(false, &["couleur"])?;
                            match b.option("couleur").map(|v| v.texte) {
                                Some("bleu") => "panneau bleu",
                                Some("orange") => "panneau orange",
                                None | Some("blanc") => "panneau",
                                _ => {
                                    return Err(erreur(
                                        b.position,
                                        "couleur attendue parmi bleu, orange, blanc",
                                    ))
                                }
                            }
                        }
                    };
                    self.corps
                        .push_str(&format!("<div id='{id}' class='{classe}'>"));
                    self.vues(b)?;
                    self.corps.push_str("</div>");
                }
                "texte" => {
                    b.verifier(true, &["role", "valeur"])?;
                    let role = b.option("role").map_or("", |r| r.texte);
                    if !matches!(role, "" | "titre" | "note" | "score") {
                        return Err(erreur(b.position, "rôle de texte invalide"));
                    }
                    self.corps.push_str(&format!(
                        "<p id='{id}' class='{role}' aria-live='polite'></p>"
                    ));
                    self.rendu.push_str(&format!(
                        "{vue}.textContent = {};\n",
                        self.expr(b.attr("valeur")?)?
                    ));
                }
                "champ" => {
                    b.verifier(true, &["nom", "label"])?;
                    let cible = self.ident(b.attr("nom")?)?;
                    let label = html(b.attr("label")?.texte);
                    self.corps.push_str(&format!(
                        "<input id='{id}' aria-label=\"{label}\" placeholder=\"{label}\">"
                    ));
                    self.init.push_str(&format!(
                        r#"
if (typeof {cible} === 'number') {vue}.type='number';
{vue}.oninput = e => {{
 if (e.target.type === 'number' && !Number.isFinite(e.target.valueAsNumber)) return;
 {cible} = e.target.type === 'number' ? e.target.valueAsNumber : e.target.value;
 rendu();
}};
{vue}.onblur = rendu;
"#
                    ));
                    self.rendu.push_str(&format!(
                        "if (document.activeElement !== {vue}) {vue}.value = {cible};\n"
                    ));
                }
                "bouton" => {
                    b.verifier(false, &["texte", "label", "actif"])?;
                    let texte = b.attr("texte")?;
                    let label = html(b.option("label").unwrap_or(texte).texte);
                    self.corps.push_str(&format!(
                        "<button id='{id}' aria-label=\"{label}\">{}</button>",
                        html(texte.texte)
                    ));
                    if let Some(test) = b.option("actif") {
                        self.rendu
                            .push_str(&format!("{vue}.disabled = !({});\n", self.expr(test)?));
                    }
                    self.init.push_str(&format!(
                        "{vue}.onclick=()=>{{ {} rendu(); }};\n",
                        self.actions(b)?
                    ));
                }
                _ => {
                    return Err(erreur(
                        b.position,
                        format!("élément d’interface inconnu <{}>", b.nom),
                    ))
                }
            }
        }
        Ok(())
    }
}

pub fn compiler(source: &str, mobile: bool) -> Resultat<Application> {
    let racine = balises::lire(source)?;
    if racine.nom != "application" {
        return Err(erreur(racine.position, "racine <application> attendue"));
    }
    racine.verifier(false, &["titre", "identifiant", "memoire"])?;
    let titre = racine.attr("titre")?.texte;
    let id = racine.attr("identifiant")?.texte;
    if id.is_empty()
        || id.len() > 48
        || !id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
    {
        return Err(erreur(
            racine.position,
            "identifiant de 1 à 48 caractères parmi a-z, 0-9 et _",
        ));
    }
    let memoire = match racine.option("memoire").map(|f| f.texte) {
        Some("vrai") => true,
        None | Some("faux") => false,
        _ => return Err(erreur(racine.position, "memoire attend vrai ou faux")),
    };
    let mut interface = Interface::default();
    let mut etats = String::new();
    for b in racine.enfants.iter().filter(|b| b.nom == "etat") {
        b.verifier(true, &["nom", "valeur"])?;
        let nom = expressions::ident(b.attr("nom")?)?;
        let valeur = interface.expr(b.attr("valeur")?)?;
        if !interface.etats.insert(nom.clone()) {
            return Err(erreur(b.position, "état en double"));
        }
        etats.push_str(&format!("s.{nom} = {valeur};\n"));
    }
    interface.vues(&racine)?;
    let (meta, sw) = if mobile {
        (r#"<link rel="manifest" href="./manifest.webmanifest"><link rel="apple-touch-icon" href="./icone-192.png">"#,
        "if ('serviceWorker' in navigator && location.protocol !== 'file:') navigator.serviceWorker.register('./sw.js');")
    } else {
        ("", "")
    };
    let page = format!(
        r##"<!doctype html>
<html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{titre}</title><meta name="theme-color" content="#f6f5ee">{meta}<style>{css}</style></head>
<body><main><h1>{titre}</h1>{corps}</main><script>
"use strict";
const s=Object.create(null), cle="html2.{id}", persister={memoire};
{etats}
if (persister) try {{
 const sauvegarde=JSON.parse(localStorage.getItem(cle)) || {{}};
 for (const k of Object.keys(s)) if (typeof s[k]===typeof sauvegarde[k]) s[k]=sauvegarde[k];
}} catch (err) {{ console.warn(err); }}
function rendu() {{
 {rendu}
 if (persister) try {{ localStorage.setItem(cle, JSON.stringify(s)); }} catch (err) {{ console.warn(err); }}
}}
{init}
rendu();
{sw}
</script></body></html>"##,
        titre = html(titre),
        css = include_str!("theme.css"),
        corps = interface.corps,
        init = interface.init,
        rendu = interface.rendu
    );
    Ok(Application {
        titre: titre.into(),
        id: id.into(),
        page,
    })
}
