"""Après compilation, python tests/interface.py vérifie web, bureau et PWA."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import subprocess
import tempfile
import threading
from playwright.sync_api import sync_playwright

root = Path(__file__).resolve().parents[1]
suffix = ".exe" if os.name == "nt" else ""
cli = root / "target" / "debug" / ("html_comeback" + suffix)
source = root / "exemples/match.html2"


def test_page(page, url):
    erreurs = []
    page.on("pageerror", lambda err: erreurs.append(str(err)))
    page.goto(url)
    assert page.evaluate("document.body.scrollWidth <= innerWidth")
    page.get_by_label("Joueur de gauche").fill("Camille")
    ajouter = page.get_by_label("Ajouter à gauche")
    for _ in range(11):
        ajouter.click()
    assert ajouter.is_disabled()
    assert page.get_by_text("Camille remporte la manche !").is_visible()
    page.reload()
    assert page.get_by_text("Camille remporte la manche !").is_visible()
    page.get_by_label("Retirer à gauche").click()
    assert ajouter.is_enabled()
    page.get_by_text("Nouvelle manche").click()
    assert page.locator(".score").all_text_contents() == ["0", "0"]
    assert not erreurs, erreurs


with tempfile.TemporaryDirectory() as dossier, sync_playwright() as pw:
    rep = Path(dossier)
    page_web = rep / "site.html"
    app = rep / ("match" + suffix)
    pwa = rep / "pwa"
    for cible, sortie in [("web", page_web), ("desktop", app), ("mobile", pwa)]:
        sans_outils = dict(os.environ, PATH="") if os.name == "nt" else None
        subprocess.run([cli, cible, source, "-o", sortie], check=True, env=sans_outils)
    env = dict(os.environ, LOCALAPPDATA=dossier, HOME=dossier)
    if os.name == "nt":
        env["PATH"] = ""
    chemin = subprocess.check_output([app, "--chemin"], env=env).decode("utf-8").strip()
    assert Path(chemin) == rep / ".html_comeback/match/index.html"
    assert (rep / ".html_comeback/match/index.html").read_bytes() == page_web.read_bytes()
    browser = pw.chromium.launch()
    test_page(browser.new_page(), page_web.as_uri())
    serveur = ThreadingHTTPServer(("127.0.0.1", 0), partial(SimpleHTTPRequestHandler, directory=str(pwa)))
    threading.Thread(target=serveur.serve_forever, daemon=True).start()
    try:
        page = browser.new_page(viewport={"width": 375, "height": 780}, is_mobile=True, has_touch=True)
        url = f"http://127.0.0.1:{serveur.server_port}/"
        page.goto(url)
        page.evaluate("navigator.serviceWorker.ready.then(() => true)")
        page.screenshot(path=str(root / "target/mobile.png"))
        page.context.set_offline(True)
        test_page(page, url)
    finally:
        serveur.shutdown()
        serveur.server_close()
        browser.close()
    print("Web, page embarquée et PWA hors ligne vérifiés.")
