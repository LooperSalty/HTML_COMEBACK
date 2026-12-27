use html_comeback::{compiler, Code};
use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};

const AIDE: &str = "HTML_COMEBACK 0.5.0 — compilateur H2B et natif

  html_comeback gpu      (diagnostic CUDA, ROCm ou MPS)
  html_comeback web     app.html2 [-o page.html]
  html_comeback desktop app.html2 [-o executable]
  html_comeback mobile  app.html2 [-o dossier_pwa]
  html_comeback android app.html2 [-o projet_android]
  html_comeback apk     app.html2 [-o projet_android]
  html_comeback vm       fichier.html2 | fichier.h2b
  html_comeback bytecode fichier.html2 [-o sortie.h2b]
  html_comeback new     fichier.html2 [--app]
  html_comeback native  fichier.html2 [-o sortie.exe]
  html_comeback [build] fichier.html2 [-o sortie] [--native | --rust] [--release]
  html_comeback test    fichier.html2 [--native | --rust] [--release]
  html_comeback run     fichier.html2 [--native | --rust] [--release]
  html_comeback check   fichier.html2 [--native | --rust]
  html_comeback rust    fichier.html2 [-o sortie.rs]
  html_comeback asm     fichier.html2 [-o sortie.s] [--release]

native et --native produisent directement du code Windows x64, sans rustc.
Sous Windows x64, le mode automatique essaie ensuite rustc en cas d'échec.
--rust sélectionne le moteur étendu. --release optimise le moteur étendu.
vm exécute sans rustc. bytecode produit un fichier H2B autonome.
new crée un programme avec un test. test exécute les blocs <test>.
build produit un exécutable à côté du source. run compile et exécute.
check vérifie les types. rust écrit le code intermédiaire sur la sortie
standard ou dans un fichier. asm génère l’assembleur de la machine.";

fn diagnostic(path: &Path, source: &str, pos: usize, message: &str) -> String {
    if !source.is_char_boundary(pos) {
        return format!("{} — bibliothèque intégrée — {message}", path.display());
    }
    let avant = &source[..pos];
    let ligne = avant.bytes().filter(|c| *c == b'\n').count() + 1;
    let prefixe = avant.rsplit('\n').next().unwrap();
    let col = prefixe.chars().count() + 1;
    let espace: String = prefixe
        .chars()
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    let texte = source[pos - prefixe.len()..]
        .split('\n')
        .next()
        .unwrap()
        .trim_end();
    format!(
        "{}:{ligne}:{col} — {message}\n  | {texte}\n  | {espace}^",
        path.display()
    )
}

fn erreurs_rust(path: &Path, source: &str, code: &Code, sortie: &str) -> String {
    let mut messages = vec![];
    for ligne in sortie.lines() {
        let Some(info) = ligne.strip_prefix("<anon>:") else {
            continue;
        };
        let mut morceaux = info.splitn(3, ':');
        let Some(n) = morceaux.next().and_then(|s| s.parse::<usize>().ok()) else {
            continue;
        };
        let Some(&pos) = code.positions.get(n.saturating_sub(1)) else {
            continue;
        };
        let Some(msg) = morceaux.nth(1) else {
            continue;
        };
        let msg = msg.trim();
        let titre = if msg.starts_with("error[E0133]") {
            "opération réservée à <dangereux>"
        } else if msg.starts_with("error[E0308]") {
            "types incompatibles"
        } else if msg.starts_with("error[E0425]") {
            "nom inconnu"
        } else if msg.starts_with("error[E0384]") {
            "variable immuable, utilisez <var> pour la modifier"
        } else if msg.starts_with("error[E0499]") || msg.starts_with("error[E0502]") {
            "emprunts incompatibles"
        } else if msg.starts_with("error[E0382]") {
            "valeur déjà déplacée"
        } else if msg.starts_with("error[E0061]") {
            "nombre d’arguments incorrect"
        } else if msg.starts_with("error[E0277]") {
            "opération incompatible avec ce type"
        } else if msg.starts_with("error") {
            "erreur de compilation"
        } else {
            continue;
        };
        messages.push(diagnostic(path, source, pos, &format!("{titre}\n  {msg}")));
    }
    if messages.is_empty() {
        sortie.to_string()
    } else {
        messages.join("\n")
    }
}

// Dossier propre à cette invocation, y compris si plusieurs compilations sont lancées ensemble.
struct Temp(PathBuf);
impl Temp {
    fn creer() -> Result<Self, String> {
        let p = env::temp_dir().join(format!("html_comeback-{}", process::id()));
        fs::create_dir(&p).map_err(|e| format!("{} : {e}", p.display()))?;
        Ok(Self(p))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn lancer() -> Result<i32, String> {
    let mut args = env::args_os().skip(1).peekable();
    let commande = match args.peek().and_then(|s| s.to_str()) {
        None | Some("-h" | "--help" | "aide") => {
            println!("{AIDE}");
            return Ok(0);
        }
        Some("gpu") => return html_comeback::diagnostic_gpu(),
        Some("--version" | "-V") => {
            println!("html_comeback {}", env!("CARGO_PKG_VERSION"));
            return Ok(0);
        }
        Some(
            "new" | "test" | "run" | "build" | "check" | "rust" | "asm" | "vm" | "bytecode" | "web"
            | "desktop" | "mobile" | "android" | "apk" | "native",
        ) => args.next().unwrap().into_string().unwrap(),
        _ => "build".to_owned(),
    };
    let path = PathBuf::from(args.next().ok_or(AIDE)?);
    if matches!(
        commande.as_str(),
        "web" | "desktop" | "mobile" | "android" | "apk"
    ) {
        let dest = match args.next() {
            Some(s) if s == "-o" => PathBuf::from(args.next().ok_or("sortie attendue")?),
            None => path.with_extension(match commande.as_str() {
                "web" => "html",
                "mobile" => "pwa",
                "android" | "apk" => "android",
                _ => env::consts::EXE_EXTENSION,
            }),
            _ => return Err(AIDE.into()),
        };
        if args.next().is_some() {
            return Err(AIDE.into());
        }
        let source = fs::read_to_string(&path).map_err(|e| format!("{} — {e}", path.display()))?;
        if dest.exists() && fs::canonicalize(&dest).ok() == fs::canonicalize(&path).ok() {
            return Err("sortie identique au source".into());
        }
        let app = html_comeback::app::compiler(&source, commande == "mobile")
            .map_err(|e| diagnostic(&path, &source, e.position, &e.message))?;
        html_comeback::app::exporter(&app, &commande, &dest)
            .map_err(|e| format!("{} — {e}", dest.display()))?;
        let resultat = if commande == "apk" {
            dest.join("app-debug.apk")
        } else {
            dest
        };
        println!("Application créée — {}", resultat.display());
        return Ok(0);
    }
    if commande == "new" {
        let exemple: &[u8] = match args.next() {
            None => include_bytes!("../exemples/depart.html2"),
            Some(opt) if opt == "--app" && args.next().is_none() => {
                include_bytes!("../exemples/match.html2")
            }
            _ => return Err(AIDE.into()),
        };
        fs::File::create_new(&path)
            .and_then(|mut file| file.write_all(exemple))
            .map_err(|e| format!("{} : {e}", path.display()))?;
        println!("Programme créé — {}", path.display());
        return Ok(0);
    }
    if matches!(commande.as_str(), "vm" | "bytecode") {
        let vm = commande == "vm";
        let cible = match args.next() {
            None => path.with_extension("h2b"),
            Some(s) if !vm && s == "-o" => PathBuf::from(args.next().ok_or("sortie attendue")?),
            _ => return Err(AIDE.into()),
        };
        if args.next().is_some() {
            return Err(AIDE.into());
        }
        let contenu = fs::read(&path).map_err(|e| format!("{} : {e}", path.display()))?;
        if vm
            && (contenu.starts_with(b"H2B\x01") || path.extension().is_some_and(|ext| ext == "h2b"))
        {
            return html_comeback::vm::executer(&contenu);
        }
        let source = std::str::from_utf8(&contenu).map_err(|_| "source UTF-8 attendu")?;
        let octets = html_comeback::vm::compiler(source)
            .map_err(|e| diagnostic(&path, source, e.position, &e.message))?;
        if vm {
            return html_comeback::vm::executer(&octets);
        }
        if cible.exists() && fs::canonicalize(&cible).ok() == fs::canonicalize(&path).ok() {
            return Err("sortie identique au source".into());
        }
        fs::write(&cible, octets).map_err(|e| e.to_string())?;
        println!("Fichier créé — {}", cible.display());
        return Ok(0);
    }
    let mut sortie = None;
    let mut release = false;
    let mut direct = (commande == "native").then_some(true);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--native" | "--rust")
                if direct.is_none() && !matches!(commande.as_str(), "rust" | "asm") =>
            {
                direct = Some(arg == "--native");
            }
            Some("--release") if !matches!(commande.as_str(), "rust" | "check") => release = true,
            Some("-o")
                if sortie.is_none() && !matches!(commande.as_str(), "check" | "run" | "test") =>
            {
                sortie = Some(PathBuf::from(
                    args.next().ok_or("chemin manquant après -o")?,
                ));
            }
            _ => {
                return Err(format!(
                    "option invalide « {} »\n{AIDE}",
                    arg.to_string_lossy()
                ))
            }
        }
    }

    let source = fs::read_to_string(&path).map_err(|e| format!("{} : {e}", path.display()))?;
    if commande == "check" && html_comeback::app::est_application(&source) {
        html_comeback::app::compiler(&source, false)
            .map_err(|e| diagnostic(&path, &source, e.position, &e.message))?;
        println!("{} vérifié", path.display());
        return Ok(0);
    }
    let windows64 = cfg!(all(target_os = "windows", target_arch = "x86_64"));
    let automate = windows64 && !matches!(commande.as_str(), "rust" | "asm");
    let natif = direct.unwrap_or(automate);
    if natif && !windows64 && matches!(commande.as_str(), "run" | "test") {
        return Err("L’exécution directe requiert Windows x64. Utilisez native pour la compilation croisée.".into());
    }
    let exe = if natif {
        "exe"
    } else {
        env::consts::EXE_EXTENSION
    };
    let temp;
    let cible = match commande.as_str() {
        "run" | "check" | "test" => {
            temp = Temp::creer()?;
            temp.0
                .join("programme")
                .with_extension(if commande == "check" { "rmeta" } else { exe })
        }
        "asm" => sortie.unwrap_or_else(|| path.with_extension("s")),
        "rust" => sortie.unwrap_or_default(),
        _ => sortie.unwrap_or_else(|| path.with_extension(exe)),
    };
    if cible.exists() && fs::canonicalize(&cible).ok() == fs::canonicalize(&path).ok() {
        return Err("le fichier de sortie écraserait le source".into());
    }
    if natif {
        let resultat = if commande == "check" {
            html_comeback::vm::natif::verifier(&source).map(|_| Vec::new())
        } else {
            html_comeback::vm::natif::compiler(&source, commande == "test")
        };
        match resultat {
            Ok(octets) => {
                if commande != "check" {
                    fs::write(&cible, octets).map_err(|e| format!("{} — {e}", cible.display()))?;
                }
                return terminer(&commande, &path, &cible);
            }
            Err(e) if direct == Some(true) => {
                return Err(diagnostic(&path, &source, e.position, &e.message))
            }
            Err(e) => eprintln!(
                "{}\nNouvel essai avec le moteur étendu rustc.",
                diagnostic(&path, &source, e.position, &e.message)
            ),
        }
    }
    let code = compiler(&source).map_err(|e| diagnostic(&path, &source, e.position, &e.message))?;
    if commande == "test" && code.tests == 0 {
        return Err(format!("{} — aucun bloc <test> trouvé", path.display()));
    }
    if commande == "rust" && cible.as_os_str().is_empty() {
        print!("{}", code.rust);
        return Ok(0);
    }
    if commande == "rust" {
        fs::write(&cible, &code.rust).map_err(|e| e.to_string())?;
    } else {
        let mut rustc = Command::new("rustc");
        rustc.args([
            "--edition=2021",
            "--crate-name",
            "html_comeback",
            "--error-format=short",
            "-A",
            "warnings",
            "-C",
            "overflow-checks=yes",
        ]);
        if release {
            rustc.arg("-O");
        }
        if matches!(commande.as_str(), "test" | "check") && code.tests > 0 {
            rustc.arg("--test");
        }
        if commande == "check" {
            rustc.arg("--emit=metadata");
        }
        if commande == "asm" {
            rustc.arg("--emit=asm");
        }
        let mut compilation = rustc
            .arg("-o")
            .arg(&cible)
            .arg("-")
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                format!("impossible de lancer rustc. Vérifiez votre installation Rust ({e})")
            })?;
        let ecriture = compilation
            .stdin
            .take()
            .unwrap()
            .write_all(code.rust.as_bytes());
        let res = compilation.wait_with_output().map_err(|e| e.to_string())?;
        if !res.status.success() {
            return Err(erreurs_rust(
                &path,
                &source,
                &code,
                &String::from_utf8_lossy(&res.stderr),
            ));
        }
        ecriture.map_err(|e| e.to_string())?;
    }
    terminer(&commande, &path, &cible)
}

fn terminer(commande: &str, path: &Path, cible: &Path) -> Result<i32, String> {
    match commande {
        "run" | "test" => {
            return Command::new(cible)
                .status()
                .map(|s| s.code().unwrap_or(1))
                .map_err(|e| format!("exécution impossible ({e})"))
        }
        "check" => println!("{} vérifié", path.display()),
        _ => println!("Fichier créé — {}", cible.display()),
    }
    Ok(0)
}

fn main() {
    match lancer() {
        Ok(code) => process::exit(code),
        Err(e) => {
            eprintln!("{e}");
            process::exit(1);
        }
    }
}
