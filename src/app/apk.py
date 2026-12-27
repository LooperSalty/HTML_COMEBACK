"""Construit un APK de test local avec le SDK Android 36 et le JDK 17."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

base = Path(__file__).resolve().parent
src = base / "src/main"
defaut = Path.home() / ("Library/Android/sdk" if sys.platform == "darwin" else "Android/Sdk")
if os.name == "nt":
    defaut = Path(os.environ["LOCALAPPDATA"]) / "Android/Sdk"
sdk = Path(os.getenv("ANDROID_HOME") or os.getenv("ANDROID_SDK_ROOT") or defaut)
jar = sdk / "platforms/android-36/android.jar"
outils = sdk / "build-tools/36.0.0"
if not jar.is_file() or not outils.is_dir():
    sys.exit("Indiquez ANDROID_HOME et installez platforms;android-36 et build-tools;36.0.0.")
extension = ".exe" if os.name == "nt" else ""
aapt = outils / ("aapt2" + extension)
align = outils / ("zipalign" + extension)
sign = outils / "lib/apksigner.jar"
java = src / "java/MainActivity.java"
paquet = java.read_text(encoding="utf-8").split(";")[0].split()[1]
sortie = base / "app-debug.apk"
cle = base / "debug.keystore"


def lancer(*commande):
    subprocess.run(commande, check=True)


with tempfile.TemporaryDirectory() as tmp:
    rep = Path(tmp)
    manifest = (src / "AndroidManifest.xml").read_text(encoding="utf-8")
    (rep / "AndroidManifest.xml").write_text(
        manifest.replace("<manifest ", f'<manifest package="{paquet}" ', 1), encoding="utf-8")
    lancer(aapt, "compile", "--dir", src / "res", "-o", rep / "res.zip")
    lancer(aapt, "link", "-o", rep / "base.apk", "--manifest", rep / "AndroidManifest.xml",
           "-I", jar, "--min-sdk-version", "26", "--target-sdk-version", "36",
           "--version-code", "1", "--version-name", "1.0", "-A", src / "assets", rep / "res.zip")
    lancer("javac", "-encoding", "UTF-8", "--release", "8", "-classpath", jar, "-d", rep, java)
    lancer("java", "-cp", outils / "lib/d8.jar", "com.android.tools.r8.D8",
           "--lib", jar, "--min-api", "26", "--output", rep, *rep.rglob("*.class"))
    with zipfile.ZipFile(rep / "base.apk", "a") as apk:
        apk.write(rep / "classes.dex", "classes.dex")
    lancer(align, "-f", "4", rep / "base.apk", rep / "aligned.apk")
    # Identité locale de développement uniquement. Ne pas publier cette clé.
    if not cle.exists():
        lancer("keytool", "-genkeypair", "-keystore", cle, "-alias", "androiddebugkey",
               "-dname", "CN=Android Debug,O=Android,C=US", "-storepass", "android",
               "-keypass", "android", "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000")
    lancer("java", "-jar", sign, "sign", "--ks", cle, "--ks-pass", "pass:android",
           "--out", sortie, rep / "aligned.apk")
    lancer("java", "-jar", sign, "verify", "--verbose", sortie)
print(sortie)
