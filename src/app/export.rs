use super::{chaine, html, Application};
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};

fn mobile(app: &Application, sortie: &Path) -> io::Result<()> {
    let titre = chaine(&app.titre);
    let manifeste = format!(
        r##"{{
      "name":{titre},"short_name":{titre},"start_url":"./","scope":"./",
      "display":"standalone","background_color":"#f6f5ee","theme_color":"#f6f5ee",
      "icons":[
        {{"src":"icone-192.png","sizes":"192x192","type":"image/png"}},
        {{"src":"icone-512.png","sizes":"512x512","type":"image/png"}}
      ]
    }}"##
    );
    let version = app
        .page
        .bytes()
        .chain(manifeste.bytes())
        .fold(0u64, |v, b| v.wrapping_mul(31).wrapping_add(b.into()));
    fs::create_dir_all(sortie)?;
    fs::write(sortie.join("index.html"), &app.page)?;
    fs::write(sortie.join("manifest.webmanifest"), manifeste)?;
    fs::write(
        sortie.join("icone-192.png"),
        include_bytes!("icone-192.png"),
    )?;
    fs::write(
        sortie.join("icone-512.png"),
        include_bytes!("icone-512.png"),
    )?;
    fs::write(
        sortie.join("sw.js"),
        include_str!("sw.js").replace("VERSION", &version.to_string()),
    )
}

fn desktop(app: &Application, sortie: &Path) -> io::Result<()> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        let exe = crate::vm::natif::bureau(&app.id, &app.page).map_err(io::Error::other)?;
        return fs::write(sortie, exe);
    }
    let source = format!(
        "{}\nconst ID:&str={:?};\nconst PAGE:&str={:?};",
        include_str!("bureau.rs.txt"),
        app.id,
        app.page
    );
    let mut enfant = Command::new("rustc")
        .args(["--edition=2021", "-O", "--crate-name", "html2_app", "-o"])
        .arg(sortie)
        .arg("-")
        .stdin(Stdio::piped())
        .spawn()?;
    let ecriture = enfant.stdin.take().unwrap().write_all(source.as_bytes());
    if !enfant.wait()?.success() {
        return Err(io::Error::other("Compilation du lanceur impossible"));
    }
    ecriture
}

fn android(app: &Application, sortie: &Path) -> io::Result<()> {
    let paquet = format!("dev.htmlcomeback.app_{}", app.id);
    let src = sortie.join("src/main");
    fs::create_dir_all(sortie)?;
    fs::write(sortie.join("apk.py"), include_str!("apk.py"))?;
    fs::write(
        sortie.join(".gitignore"),
        "debug.keystore\n*.apk\n*.idsig\n.gradle/\nbuild/\nlocal.properties\n",
    )?;
    for rep in ["assets", "java", "res/drawable"] {
        fs::create_dir_all(src.join(rep))?;
    }
    fs::write(sortie.join("settings.gradle"),"pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }\nrootProject.name = 'HTML2'\n")?;
    fs::write(
        sortie.join("build.gradle"),
        format!(
            r#"plugins {{ id 'com.android.application' version '9.2.1' }}
android {{
    namespace '{paquet}'
    compileSdk 36
    defaultConfig {{
        applicationId '{paquet}'
        minSdk 26
        targetSdk 36
        versionCode 1
        versionName '1.0'
    }}
}}
"#
        ),
    )?;
    fs::write(src.join("assets/index.html"), &app.page)?;
    fs::write(
        src.join("res/drawable/icone.png"),
        include_bytes!("icone-192.png"),
    )?;
    fs::write(
        src.join("java/MainActivity.java"),
        include_str!("MainActivity.java").replace("PACKAGE_ID", &paquet),
    )?;
    fs::write(
        src.join("AndroidManifest.xml"),
        format!(
            r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application android:label="{}" android:icon="@drawable/icone" android:theme="@android:style/Theme.Material.Light.NoActionBar">
        <activity android:name="{paquet}.MainActivity" android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN"/>
                <category android:name="android.intent.category.LAUNCHER"/>
            </intent-filter>
        </activity>
    </application>
</manifest>"#,
            html(&app.titre)
        ),
    )?;
    Ok(())
}

pub fn exporter(app: &Application, cible: &str, sortie: &Path) -> io::Result<()> {
    match cible {
        "web" => fs::write(sortie, &app.page),
        "mobile" => mobile(app, sortie),
        "desktop" => desktop(app, sortie),
        "android" => android(app, sortie),
        "apk" => {
            android(app, sortie)?;
            let python = std::env::var_os("HTML2_PYTHON").unwrap_or_else(|| {
                if cfg!(windows) {
                    "python".into()
                } else {
                    "python3".into()
                }
            });
            let resultat = Command::new(python)
                .arg("-P")
                .arg(sortie.join("apk.py"))
                .status()?;
            if !resultat.success() {
                return Err(io::Error::other("Échec du SDK Android"));
            }
            Ok(())
        }
        _ => Err(io::Error::other("export inconnu")),
    }
}
