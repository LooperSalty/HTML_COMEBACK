use html_comeback::compiler;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

const CLI: &str = env!("CARGO_BIN_EXE_html_comeback");

#[test]
fn nouveau_programme_et_tests() {
    let d = Dossier::creer();
    let path = d.0.join("demo.html2");
    let action = |cmd| Command::new(CLI).arg(cmd).arg(&path).output().unwrap();
    sortie(action("new"));
    assert!(!action("new").status.success());
    sortie(action("test"));
    let source = fs::read_to_string(&path).unwrap().replace("x * 2", "x * 3");
    fs::write(&path, source).unwrap();
    let res = action("test");
    assert!(!res.status.success());
    assert!(String::from_utf8_lossy(&res.stdout).contains("double(21) == 42"));
    sortie(action("run"));
}

#[test]
fn exercices_et_regression() {
    for chemin in fs::read_dir("exercices/corriges")
        .unwrap()
        .map(|e| e.unwrap().path())
        .chain([PathBuf::from("exemples/regression.html2")])
    {
        sortie(Command::new(CLI).arg("test").arg(chemin).output().unwrap());
    }
}

struct Dossier(PathBuf);
impl Dossier {
    fn creer() -> Self {
        static ID: AtomicU32 = AtomicU32::new(0);
        let id = ID.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("test html_comeback {}-{id}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn source(&self, instructions: &str) -> PathBuf {
        let path = self.0.join("essai.html2");
        fs::write(&path, programme(instructions)).unwrap();
        path
    }
}
impl Drop for Dossier {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn programme(corps: &str) -> String {
    format!("<programme>\n<fonction nom=\"principal\">\n{corps}\n</fonction>\n</programme>")
}

fn sortie(res: Output) -> String {
    assert!(
        res.status.success(),
        "{}",
        String::from_utf8_lossy(&res.stderr)
    );
    String::from_utf8(res.stdout).unwrap().replace("\r\n", "\n")
}
fn executer(path: impl AsRef<Path>) -> String {
    sortie(
        Command::new(CLI)
            .arg("run")
            .arg(path.as_ref())
            .output()
            .unwrap(),
    )
}

#[test]
fn syntaxe_invalide() {
    for (corps, attendu) in [
        ("<si test='vrai'></pour>", "</si> attendu"),
        ("<si test='vrai' test='faux'></si>", "en double"),
        ("<si condition='vrai'></si>", "inconnu"),
        ("<si></si>", "manquant"),
        ("<si test='vrai' />", "fermeture"),
        ("<sinon></sinon>", "doit suivre"),
        ("<arreter />", "hors d’une boucle"),
        ("<afficher>1 + </afficher>", "incomplète"),
        ("<fixe nom='x' valeur='3; 4' />", "inattendu"),
        ("<afficher>lire(texte)</afficher>", "numérique"),
        ("<!-- oubli", "commentaire"),
    ] {
        let source = programme(corps);
        let e = compiler(&source).err().expect(corps);
        assert!(source.is_char_boundary(e.position));
        assert!(e.message.contains(attendu), "{corps} => {}", e.message);
    }
}

#[test]
fn structure_du_fichier() {
    for source in [
        "",
        "<programme></programme>",
        "<autre />",
        &programme("").repeat(2),
        "<programme><fonction nom='principal' params='x:i32'></fonction></programme>",
    ] {
        assert!(compiler(source).is_err(), "{source}");
    }
    let source = format!(
        "\u{feff}<!-- début -->{}<!-- fin -->",
        programme("<retour />")
    );
    let code = compiler(&source).unwrap();
    assert_eq!(code.rust.lines().count(), code.positions.len());
}

#[test]
fn imbrication_limitee() {
    let source = programme(&format!("<retour>{}1</retour>", "-".repeat(80)));
    assert!(compiler(&source)
        .err()
        .unwrap()
        .message
        .contains("imbriquée"));
    let source = programme(&"<si test='vrai'>".repeat(120));
    assert!(compiler(&source)
        .err()
        .unwrap()
        .message
        .contains("imbriquées"));
}

#[test]
fn exemples_natifs() {
    assert_eq!(executer("exemples/bonjour.html2"), "Majeur à 20 ans.\n");
    assert_eq!(executer("exemples/tri.html2"), "-3\n0\n4\n7\n9\n");
    assert!(executer("exemples/factorielle.html2").ends_with("10! = 3628800\n"));
    assert_eq!(
        executer("exemples/memoire.html2"),
        "Taille du pixel = 3 octets\nRGB = 16736288\n"
    );
}

#[test]
fn branchements_et_priorites() {
    let d = Dossier::creer();
    let fichier = d.source(
        r#"
        <fixe nom="préfixe" type="texte" valeur='"</afficher> "' />
        <pour nom="i" de="0" a="9">
            <si test="i < 2 && !faux"><continuer /></si>
            <sinonsi test="i == 4"><arreter /></sinonsi>
            <sinon><afficher>préfixe, i + 2 * 3, " ", i < 3</afficher></sinon>
        </pour>"#,
    );
    assert_eq!(
        executer(fichier),
        "</afficher> 8 true\n</afficher> 9 false\n"
    );
}

#[test]
fn pointeur_sur_tableau() {
    let d = Dossier::creer();
    let fichier = d.source(
        r#"
        <var nom="t" type="[u16; 3]" valeur="[9; 3]" />
        <fixe nom="p" type="*u16" valeur="adresse(t[0])" />
        <dangereux>
            <modifier cible="*decale(p, 1)" valeur="7" />
        </dangereux>
        <afficher>t[0], t[1], t[2], " ", p != nul(u16)</afficher>"#,
    );
    assert_eq!(executer(fichier), "979 true\n");
}

#[test]
fn diagnostics_sur_le_source() {
    let d = Dossier::creer();
    for (corps, attendu, ligne) in [
        ("<fixe nom='x' type='i32' valeur='vrai' />", "types incompatibles", 3),
        ("<afficher>inconnu</afficher>", "nom inconnu", 3),
        ("<fixe nom='x' valeur='0' />\n<modifier cible='x' valeur='4' />", "immuable", 4),
        ("<fixe nom='p' valeur='nul(i32)' />\n<afficher>*p</afficher>", "<dangereux>", 4),
        ("<fixe nom='p' valeur='allouer(7)' />\n<appel>liberer(p)</appel>", "<dangereux>", 4),
        ("<var nom='x' valeur='1' />\n<fixe nom='p' valeur='&mut x' />\n<fixe nom='q' valeur='&mut x' />\n<afficher>*p, *q</afficher>", "emprunts incompatibles", 5),
    ] {
        let res = Command::new(CLI).arg("check").arg(d.source(corps)).output().unwrap();
        let err = String::from_utf8_lossy(&res.stderr);
        assert!(!res.status.success(), "{corps}");
        assert!(err.contains(attendu) && err.contains(&format!("essai.html2:{ligne}:1")), "{err}");
    }
}

#[test]
fn compilation_optimisee_et_entree() {
    let d = Dossier::creer();
    let exe =
        d.0.join("mon programme")
            .with_extension(std::env::consts::EXE_EXTENSION);
    sortie(
        Command::new(CLI)
            .args(["build", "exemples/binaire.html2", "--release", "-o"])
            .arg(&exe)
            .output()
            .unwrap(),
    );
    for (ligne, ok) in [("42\n", true), ("256\n", false)] {
        let mut p = Command::new(&exe)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        p.stdin.take().unwrap().write_all(ligne.as_bytes()).unwrap();
        let res = p.wait_with_output().unwrap();
        if ok {
            assert!(sortie(res).ends_with("42 = 0b00101010\n"));
        } else {
            assert_eq!(res.status.code(), Some(1));
            assert!(String::from_utf8_lossy(&res.stderr).contains("u8"));
        }
    }
}

#[test]
fn sorties_et_protection_du_source() {
    let d = Dossier::creer();
    let source = d.source("<afficher>2</afficher>");
    for mode in ["rust", "asm"] {
        let dest = d.0.join(mode);
        sortie(
            Command::new(CLI)
                .arg(mode)
                .arg(&source)
                .arg("-o")
                .arg(&dest)
                .output()
                .unwrap(),
        );
        assert!(fs::metadata(dest).unwrap().len() > 0);
    }
    let res = Command::new(CLI)
        .arg("rust")
        .arg(&source)
        .arg("-o")
        .arg(&source)
        .output()
        .unwrap();
    assert!(!res.status.success());
    assert_eq!(
        fs::read_to_string(source).unwrap(),
        programme("<afficher>2</afficher>")
    );
}
