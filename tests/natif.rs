use html_comeback::vm::natif::{compiler, verifier};

#[test]
fn pe_x64_reproductible() {
    let source = include_str!("../exemples/factorielle.html2");
    let exe = compiler(source, false).unwrap();
    assert_eq!(exe, compiler(source, false).unwrap());
    assert_eq!(&exe[0..2], b"MZ");
    let pe = u32::from_le_bytes(exe[60..64].try_into().unwrap()) as usize;
    assert_eq!(&exe[pe..pe + 6], b"PE\0\0\x64\x86");
    assert_eq!(&exe[pe + 24..pe + 26], b"\x0b\x02");
    assert!(exe.windows(11).any(|s| s == b"msvcrt.dll\0"));
    assert!(!exe.windows(11).any(|s| s == b"<programme>"));
    assert!(!exe.windows(5).any(|s| s == b"rustc"));
}

#[test]
fn diagnostics_directs() {
    let source = r#"<programme><fonction nom="principal">
    <fixe nom="x" type="bool" valeur="21" />
    </fonction></programme>"#;
    let err = compiler(source, false).unwrap_err();
    assert_eq!(err.position, source.find("<fixe").unwrap());
    assert!(err.message.contains("incompatibles"));
    let mauvais_test = r#"<programme><fonction nom="principal"></fonction>
        <test nom="invalide"><verifier test="42" /></test></programme>"#;
    assert!(verifier(mauvais_test)
        .unwrap_err()
        .message
        .contains("booléenne"));
    let import = include_str!("../exemples/xor.html2");
    assert!(compiler(import, false)
        .unwrap_err()
        .message
        .contains("--rust"));
}

#[cfg(all(windows, target_arch = "x86_64"))]
mod windows {
    use std::{
        fs,
        io::Write,
        path::{Path, PathBuf},
        process::{Command, Output, Stdio},
    };
    struct Dossier(PathBuf);
    impl Dossier {
        fn creer(nom: &str) -> Self {
            let p = std::env::temp_dir().join(format!("html2-é {} {nom}", std::process::id()));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Dossier {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn lancer(exe: &Path, args: &[&str], entree: &str) -> Output {
        let mut enfant = Command::new(exe)
            .current_dir(exe.parent().unwrap())
            .env("PATH", "")
            .env_remove("RUSTUP_HOME")
            .env_remove("CARGO_HOME")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        enfant
            .stdin
            .take()
            .unwrap()
            .write_all(entree.as_bytes())
            .unwrap();
        enfant.wait_with_output().unwrap()
    }
    fn succes(r: Output) -> String {
        assert!(r.status.success(), "{r:?}");
        assert!(r.stderr.is_empty(), "{r:?}");
        String::from_utf8(r.stdout).unwrap()
    }

    #[test]
    fn cli_isole_et_executable_seul() {
        let cible = Dossier::creer("sortie");
        let exe = cible.0.join("pgcd.exe");
        {
            let rep = Dossier::creer("source");
            let cli = rep.0.join("html_comeback.exe");
            fs::copy(env!("CARGO_BIN_EXE_html_comeback"), &cli).unwrap();
            let src = "entree.html2";
            fs::write(rep.0.join(src), include_str!("../exemples/natif.html2")).unwrap();
            for commande in ["native", "build"] {
                succes(lancer(
                    &cli,
                    &[commande, src, "-o", exe.to_str().unwrap()],
                    "",
                ));
            }
            succes(lancer(&cli, &["check", src, "--native"], ""));
            assert!(succes(lancer(&cli, &["test", src, "--native"], "")).contains("... ok"));
            assert!(
                succes(lancer(&cli, &["run", src, "--native"], "84\n30\n")).ends_with("PGCD = 6\n")
            );
            fs::write(rep.0.join(src), include_str!("../exemples/xor.html2")).unwrap();
            let r = lancer(&cli, &["native", src], "");
            assert!(!r.status.success());
            let err = String::from_utf8(r.stderr).unwrap();
            assert!(
                err.contains("--rust") && !err.contains("lancer rustc"),
                "{err}"
            );
        }
        assert_eq!(fs::read_dir(&cible.0).unwrap().count(), 1);
        assert!(succes(lancer(&exe, &[], "270\n192\n")).ends_with("PGCD = 6\n"));
        for entree in ["-3\n2\n", "abc\n", "", &"8".repeat(300)] {
            let r = lancer(&exe, &[], entree);
            assert_eq!(r.status.code(), Some(1), "{r:?}");
            assert!(r.stderr.starts_with(b"HTML_COMEBACK"));
        }
    }

    fn executer(rep: &Dossier, source: &str) -> Output {
        let exe = rep.0.join("calcul.exe");
        fs::write(&exe, super::compiler(source, false).unwrap()).unwrap();
        lancer(&exe, &[], "")
    }

    #[test]
    fn calcul_et_tableaux() {
        let rep = Dossier::creer("calcul");
        let calcul = executer(&rep, include_str!("../exemples/calcul.html2"));
        assert_eq!(succes(calcul), "Indice maximal = 2\n");
        let reseau = executer(&rep, include_str!("../exemples/perceptron.html2"));
        assert!(succes(reseau).ends_with("1 ET 1 = 1\n"));
        let exe = rep.0.join("entrainement.exe");
        fs::write(
            &exe,
            super::compiler(include_str!("../exemples/perceptron.html2"), true).unwrap(),
        )
        .unwrap();
        assert_eq!(succes(lancer(&exe, &[], "")), "table_et ... ok\n");
        let tri = executer(&rep, include_str!("../exemples/tri.html2"));
        assert_eq!(succes(tri), "-3\n0\n4\n7\n9\n");
        let r = executer(
            &rep,
            r#"<programme>
            <fonction nom="principal" retour="i32">
                <fixe nom="x" valeur="racine(9.0) + 1.5" />
                <afficher>"é100% ", longueur("é"), " ", x, " ", x >= 4.0 && x < 5.0</afficher>
                <verifier test="vrai || 1 / 0 == 0" />
                <retour>37</retour>
            </fonction></programme>"#,
        );
        assert_eq!(r.status.code(), Some(37), "{r:?}");
        assert_eq!(String::from_utf8(r.stdout).unwrap(), "é100% 2 4.5 true\n");
    }
    #[test]
    fn arret_controle() {
        let rep = Dossier::creer("erreurs");
        for (instruction, diagnostic) in [
            ("<afficher>1 / 0</afficher>", "division par zéro"),
            ("<afficher>[1,2][-1]</afficher>", "indice hors limites"),
            (
                r#"<fixe nom="x" type="i8" valeur="127" /><afficher>x + 1</afficher>"#,
                "hors limites pour i8",
            ),
            (
                "<afficher>9223372036854775807 + 1</afficher>",
                "débordement entier",
            ),
            ("<afficher>1 << 64</afficher>", "décalage hors limites"),
        ] {
            let r = executer(
                &rep,
                &format!(
                    r#"<programme><fonction nom="principal">{instruction}</fonction></programme>"#
                ),
            );
            assert_eq!(r.status.code(), Some(1), "{r:?}");
            assert!(
                String::from_utf8_lossy(&r.stderr).contains(diagnostic),
                "{r:?}"
            );
        }
    }
}
