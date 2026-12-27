use html_comeback::vm;
use std::process::Command;

const CLI: &str = env!("CARGO_BIN_EXE_html_comeback");

fn exemple(nom: &str, mode: &str) -> String {
    let mut cmd = Command::new(CLI);
    if mode == "vm" && !nom.ends_with("_gpu") {
        cmd.env("PATH", "");
    }
    let sortie = cmd
        .arg(mode)
        .arg(format!("exemples/{nom}.html2"))
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&sortie.stderr);
    assert!(sortie.status.success(), "{mode} {nom} — {err}");
    if nom.ends_with("_gpu") {
        assert!(
            ["CUDA |", "MPS |", "ROCm |"]
                .iter()
                .any(|label| err.contains(label)),
            "{err}"
        );
        eprintln!("{err}");
    }
    String::from_utf8(sortie.stdout).unwrap()
}

#[test]
fn equivalence_avec_le_natif() {
    for nom in ["depart", "bonjour", "factorielle", "calcul", "xor", "texte"] {
        assert_eq!(exemple(nom, "vm"), exemple(nom, "run"), "{nom}");
    }
    for nom in ["xor", "texte"] {
        exemple(nom, "test");
    }
}

#[test]
fn fichier_autonome() {
    let dir = std::env::temp_dir().join(format!("html2-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let chemin = dir.join("calcul.h2b");
    let sortie = Command::new(CLI)
        .env("PATH", "")
        .args(["bytecode", "exemples/calcul.html2", "-o"])
        .arg(&chemin)
        .output()
        .unwrap();
    assert!(sortie.status.success());
    let contenu = std::fs::read(&chemin).unwrap();
    assert!(contenu.starts_with(b"H2B\x01"));
    assert!(vm::executer(&contenu[..contenu.len() - 1]).is_err());
    let res = Command::new(CLI)
        .env("PATH", "")
        .current_dir(&dir)
        .args(["vm", "calcul.h2b"])
        .output()
        .unwrap();
    assert!(res.status.success());
    assert_eq!(
        String::from_utf8(res.stdout).unwrap().trim(),
        "Indice maximal = 2"
    );
    std::fs::remove_file(chemin).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn controle_et_portees() {
    let source = r#"<programme><fonction nom="principal" retour="i32">
      <var nom="total" valeur="0" />
      <pour nom="i" de="0" a="10">
        <si test="i == 1"><continuer /></si>
        <sinonsi test="i == 4"><arreter /></sinonsi>
        <sinon><modifier cible="total" op="+" valeur="i" /></sinon>
      </pour>
      <tantque test="total < 8"><modifier cible="total" op="+" valeur="1" /></tantque>
      <verifier test="vrai || 1 / 0 == 0" />
      <verifier test="!(faux && 1 / 0 == 0)" />
      <si test="vrai"><fixe nom="total" valeur="0" /></si>
      <var nom="t" valeur="[0; 2]" />
      <modifier cible="t[1]" valeur="total" />
      <retour>t[1]</retour>
    </fonction></programme>"#;
    assert_eq!(vm::executer(&vm::compiler(source).unwrap()).unwrap(), 8);
}

#[test]
fn erreurs_h2b() {
    for s in [
        "<afficher>inconnu</afficher>",
        "<appel>classe(0)</appel>",
        "<dangereux></dangereux>",
        "<fixe nom='x' valeur='3' /><modifier cible='x' valeur='2' />",
    ] {
        assert!(vm::compiler(&format!(
            "<programme><fonction nom='principal'>{s}</fonction></programme>"
        ))
        .is_err());
    }
    for s in ["1 / 0", "[4][2]", "9223372036854775807 + 1"] {
        let code = vm::compiler(&format!(
            "<programme><fonction nom='principal'><afficher>{s}</afficher></fonction></programme>"
        ))
        .unwrap();
        assert!(vm::executer(&code).is_err());
    }
}

#[test]
#[ignore = "Nécessite Python, NumPy et PyTorch avec CUDA, ROCm ou MPS"]
fn gpu_reel() {
    for nom in ["xor_gpu", "texte_gpu"] {
        assert_eq!(exemple(nom, "vm"), exemple(nom, "run"));
    }
}
