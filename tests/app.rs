use html_comeback::app;
use std::{fs, process::Command};

#[test]
fn diagnostics_interface() {
    for bloc in [
        "<etat nom='a' valeur='42'/><etat nom='a' valeur='1'/>",
        "<bouton texte='a'><modifier cible='absent' valeur='2'/></bouton>",
        "<champ nom='inconnu' label='Nom'/>",
        "<texte valeur='fonction_inconnue()'/>",
        "<panneau couleur='non'></panneau>",
    ] {
        let s = format!("<application titre='Essai' identifiant='test'>{bloc}</application>");
        assert!(app::compiler(&s, false).is_err(), "{s}");
    }
}

#[test]
fn exports_application() {
    let dir = std::env::temp_dir().join(format!("html2-app-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let source = dir.join("interface.html2");
    let cli = env!("CARGO_BIN_EXE_html_comeback");
    let cmd = |mode: &str| {
        Command::new(cli)
            .arg(mode)
            .arg(&source)
            .arg("--app")
            .output()
            .unwrap()
    };
    assert!(cmd("new").status.success());
    assert!(!cmd("new").status.success());
    for mode in ["check", "web", "mobile", "android"] {
        let res = Command::new(cli).arg(mode).arg(&source).output().unwrap();
        assert!(
            res.status.success(),
            "{}",
            String::from_utf8_lossy(&res.stderr)
        );
    }
    let html = fs::read_to_string(source.with_extension("html")).unwrap();
    assert!(!html.contains("serviceWorker"));
    let pwa = source.with_extension("pwa");
    assert!(fs::read_to_string(pwa.join("index.html"))
        .unwrap()
        .contains("serviceWorker"));
    for fichier in [
        "sw.js",
        "manifest.webmanifest",
        "icone-192.png",
        "icone-512.png",
    ] {
        assert!(pwa.join(fichier).is_file());
    }
    let android = source.with_extension("android");
    assert_eq!(
        fs::read_to_string(android.join("src/main/assets/index.html")).unwrap(),
        html
    );
    assert!(android.join("src/main/java/MainActivity.java").is_file());
    assert!(android.join("apk.py").is_file());
    let special = r#"<application titre="Score & test" identifiant="match"><texte valeur='"</script>"'/></application>"#;
    let page = app::compiler(special, false).unwrap();
    app::exporter(&page, "web", &dir.join("texte.html")).unwrap();
    let html = fs::read_to_string(dir.join("texte.html")).unwrap();
    assert_eq!(html.matches("</script>").count(), 1);
    assert!(html.contains("Score &amp; test"));
    fs::remove_dir_all(dir).unwrap();
}
