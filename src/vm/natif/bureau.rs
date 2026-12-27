//! Lanceur Windows autonome. Les chemins utilisent UTF-16, la page reste en UTF-8.
use super::{
    pe::{Cible, Image},
    x64::{DIFFERENT, EGAL},
    R,
};

// Tampons locaux en octets, puis 32 octets pour les arguments 5 à 8 de WideCharToMultiByte.
const PAGE: i32 = -832; // 400 WCHAR
const NAV: i32 = -1632; // 400 WCHAR
const PARAM: i32 = -3744; // préfixe et 1024 WCHAR pour l'URL
const OUVRIR: usize = 10;
const SUCCES: usize = 11;

impl Image {
    fn large(&mut self, reg: u8, s: &str) {
        self.donnees
            .resize(self.donnees.len().next_multiple_of(2), 0);
        let pos = self.donnees.len();
        for c in s.encode_utf16().chain([0]) {
            self.donnees.extend(c.to_le_bytes());
        }
        self.relatif(&[0x48, 0x8d, reg], Cible::Donnee(pos));
    }
    fn pointeur(&mut self, reg: u8, pos: i32) {
        self.octets(&[0x48, 0x8d, reg]);
        self.entier(pos);
    }
    fn dossier(&mut self, nom: &str, pos: i32) {
        self.large(0x0d, nom);
        self.pointeur(0x95, pos);
        self.octets(&[0x41, 0xb8]);
        self.entier(300);
        self.appel("GetEnvironmentVariableW");
        // eax - 1 < 299 (non signé) garantit 1 à 299 caractères.
        self.octets(&[0xff, 0xc8, 0x3d]);
        self.entier(299);
    }
    fn ajouter(&mut self, pos: i32, s: &str) {
        debug_assert!(s.encode_utf16().count() < 100);
        self.pointeur(0x8d, pos);
        self.large(0x15, s);
        self.appel("wcscat");
    }
    fn ouvrir(&mut self, app: bool) {
        self.octets(&[0x31, 0xc9, 0x31, 0xd2]); // hwnd et verbe par défaut
        self.octets(&[0x4c, 0x8d, 0x85]);
        self.entier(if app { NAV } else { PAGE });
        if app {
            self.octets(&[0x4c, 0x8d, 0x8d]);
            self.entier(PARAM);
        } else {
            self.octets(&[0x45, 0x31, 0xc9]);
        }
        self.octets(&[0x48, 0x89, 0x4c, 0x24, 32, 0xc7, 0x44, 0x24, 40, 1, 0, 0, 0]);
        self.appel("ShellExecuteW");
        self.octets(&[0x48, 0x83, 0xf8, 32]);
    }
}

pub(crate) fn bureau(id: &str, page: &str) -> R<Vec<u8>> {
    if id.len() > 48 || !id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
        return Err("identifiant invalide".into());
    }
    let mut m = Image {
        bureau: true,
        ..Default::default()
    };
    let debut = m.debut();
    m.dossier("LOCALAPPDATA", PAGE);
    m.si_erreur(0x83, "LOCALAPPDATA absent ou trop long", false);
    for suffixe in [r"\.html_comeback", &format!(r"\{id}")] {
        m.ajouter(PAGE, suffixe);
        m.pointeur(0x8d, PAGE);
        m.appel("_wmkdir"); // Le répertoire peut déjà exister.
    }
    m.ajouter(PAGE, r"\index.html");
    m.pointeur(0x8d, PAGE);
    m.large(0x15, "wb");
    m.appel("_wfopen");
    m.octets(&[0x48, 0x85, 0xc0]);
    m.si_erreur(EGAL, "ouverture de la page impossible", false);
    m.stocke(-8);
    m.octets(&[0x49, 0x89, 0xc1, 0x41, 0xb8]); // r9 = fichier, r8 = taille
    m.entier(page.len() as i32);
    m.octets(&[0xba, 1, 0, 0, 0]);
    m.litteral(0x0d, page);
    m.appel("fwrite");
    m.octets(&[0x3d]);
    m.entier(page.len() as i32);
    m.si_erreur(DIFFERENT, "écriture incomplète", false);
    m.droite(-8);
    m.appel("fclose");
    m.octets(&[0x85, 0xc0]);
    m.si_erreur(DIFFERENT, "fermeture de la page impossible", false);

    m.appel("GetCommandLineW");
    m.octets(&[0x48, 0x89, 0xc1]);
    m.large(0x15, " --chemin");
    m.appel("wcsstr");
    m.octets(&[0x48, 0x85, 0xc0]);
    m.relatif(&[0x0f, EGAL], Cible::Code(0));
    // WideCharToMultiByte(CP_UTF8, 0, page, -1, tampon, 2048, NULL, NULL)
    m.adresse(PARAM);
    m.octets(&[0x48, 0x89, 0x44, 0x24, 32, 0xc7, 0x44, 0x24, 40, 0, 8, 0, 0]);
    m.octets(&[
        0x31, 0xd2, 0x48, 0x89, 0x54, 0x24, 48, 0x48, 0x89, 0x54, 0x24, 56,
    ]);
    m.octets(&[0xb9, 0xe9, 0xfd, 0, 0, 0x4c, 0x8d, 0x85]);
    m.entier(PAGE);
    m.octets(&[0x41, 0xb9, 255, 255, 255, 255]);
    m.appel("WideCharToMultiByte");
    m.octets(&[0x85, 0xc0]);
    m.si_erreur(EGAL, "conversion du chemin impossible", false);
    m.pointeur(0x8d, PARAM);
    m.appel("puts");
    m.relatif(&[0xe9], Cible::Code(SUCCES));

    m.marquer(0);
    m.pointeur(0x8d, PARAM);
    m.large(0x15, "--app=");
    m.appel("wcscpy");
    m.imm(1024);
    m.stocke(-16);
    m.pointeur(0x8d, PAGE);
    m.pointeur(0x95, PARAM + 12);
    m.octets(&[0x4c, 0x8d, 0x45, 0xf0, 0x45, 0x31, 0xc9]);
    m.appel("UrlCreateFromPathW");
    m.octets(&[0x85, 0xc0]);
    m.relatif(&[0x0f, 0x88], Cible::Code(OUVRIR)); // HRESULT négatif

    let mut suivant = 1;
    for base in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        for exe in [
            r"\Microsoft\Edge\Application\msedge.exe",
            r"\Google\Chrome\Application\chrome.exe",
        ] {
            m.dossier(base, NAV);
            m.relatif(&[0x0f, 0x83], Cible::Code(suivant));
            m.ajouter(NAV, exe);
            m.pointeur(0x8d, NAV);
            m.appel("GetFileAttributesW");
            m.octets(&[0x83, 0xf8, 0xff]);
            m.relatif(&[0x0f, EGAL], Cible::Code(suivant));
            m.ouvrir(true);
            m.relatif(&[0x0f, 0x87], Cible::Code(SUCCES));
            m.marquer(suivant);
            suivant += 1;
        }
    }
    m.marquer(OUVRIR);
    m.ouvrir(false);
    m.si_erreur(0x86, "ouverture du navigateur impossible", false);
    m.marquer(SUCCES);
    m.octets(&[0x31, 0xc9]);
    m.appel("exit");
    m.finir(debut, 3776)?;
    m.lier()
}
