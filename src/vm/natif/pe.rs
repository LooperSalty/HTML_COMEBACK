// Édition de liens PE32+ pour Windows AMD64. Tous les accès au code et aux
// données sont relatifs à RIP. Les sections n'ont pas besoin d'être modifiables.
use std::collections::BTreeMap;

const TEXT: usize = 4096;
const FILE: usize = 512;
fn put16(b: &mut [u8], p: usize, v: usize) {
    b[p..p + 2].copy_from_slice(&(v as u16).to_le_bytes())
}
fn put32(b: &mut [u8], p: usize, v: usize) {
    b[p..p + 4].copy_from_slice(&(v as u32).to_le_bytes())
}

pub(super) enum Cible {
    Code(usize),
    Donnee(usize),
    Import(&'static str),
}
#[derive(Default)]
pub(super) struct Image {
    pub bureau: bool,
    pub texte: Vec<u8>,
    pub donnees: Vec<u8>,
    pub etiquettes: BTreeMap<usize, usize>,
    pub liens: Vec<(usize, Cible)>,
    // Début, fin et taille de pile des fonctions ayant un prologue standard.
    pub cadres: Vec<(usize, usize, usize)>,
}

impl Image {
    pub fn octets(&mut self, code: &[u8]) {
        self.texte.extend(code);
    }
    pub fn entier(&mut self, v: i32) {
        self.octets(&v.to_le_bytes());
    }
    pub fn relatif(&mut self, op: &[u8], cible: Cible) {
        self.octets(op);
        self.liens.push((self.texte.len(), cible));
        self.entier(0);
    }
    pub fn appel(&mut self, nom: &'static str) {
        self.relatif(&[0xff, 0x15], Cible::Import(nom));
    }
    pub fn chaine(&mut self, s: &str) -> usize {
        let adresse = self.donnees.len();
        self.donnees.extend(s.as_bytes());
        self.donnees.push(0);
        adresse
    }

    pub fn lier(mut self) -> Result<Vec<u8>, String> {
        if self.texte.len() + self.donnees.len() > 512 * 1024 * 1024 {
            return Err("programme trop volumineux".into());
        }
        let base = (TEXT + self.texte.len()).next_multiple_of(4096);
        let mut imports = BTreeMap::new();
        for (_, lien) in &self.liens {
            if let Cible::Import(nom) = lien {
                imports.insert(*nom, 0usize);
            }
        }
        let mut bibliotheques = BTreeMap::new();
        for &nom in imports.keys() {
            let dll = match nom {
                "ShellExecuteW" => "shell32.dll",
                "UrlCreateFromPathW" => "shlwapi.dll",
                "GetEnvironmentVariableW"
                | "GetCommandLineW"
                | "GetFileAttributesW"
                | "WideCharToMultiByte" => "kernel32.dll",
                _ => "msvcrt.dll",
            };
            bibliotheques.entry(dll).or_insert_with(Vec::new).push(nom);
        }
        let d = &mut self.donnees;
        d.resize(d.len().next_multiple_of(8), 0);
        let desc = d.len();
        let descripteurs = (bibliotheques.len() + 1) * 20;
        let noms = (desc + descripteurs).next_multiple_of(8);
        let taille = (imports.len() + bibliotheques.len()) * 8;
        let iat = noms + taille;
        d.resize(iat + taille, 0);
        let mut i = 0;
        for (j, (dll, fonctions)) in bibliotheques.into_iter().enumerate() {
            let pos = desc + 20 * j;
            let adresse = base + d.len();
            put32(d, pos, base + noms + i * 8);
            put32(d, pos + 12, adresse);
            put32(d, pos + 16, base + iat + i * 8);
            d.extend(dll.as_bytes());
            d.push(0);
            d.resize(d.len().next_multiple_of(2), 0);
            for nom in fonctions {
                let rva = base + d.len();
                put32(d, noms + i * 8, rva);
                put32(d, iat + i * 8, rva);
                imports.insert(nom, base + iat + i * 8);
                d.extend([0, 0]);
                d.extend(nom.as_bytes());
                d.push(0);
                d.resize(d.len().next_multiple_of(2), 0);
                i += 1;
            }
            i += 1; // Terminateur nul de chaque table d'importation.
        }
        for (p, lien) in self.liens {
            let cible = match lien {
                Cible::Code(i) => {
                    TEXT + *self
                        .etiquettes
                        .get(&i)
                        .ok_or("destination de saut absente")?
                }
                Cible::Donnee(i) => base + i,
                Cible::Import(nom) => imports[nom],
            };
            let delta = i32::try_from(cible as i64 - (TEXT + p + 4) as i64)
                .map_err(|_| "saut trop long")?;
            self.texte[p..p + 4].copy_from_slice(&delta.to_le_bytes());
        }

        // UNWIND_INFO : push rbp puis sub rsp, taille. Aucun changement de
        // RSP après le prologue, y compris lors des appels imbriqués.
        d.resize(d.len().next_multiple_of(4), 0);
        let pdata = d.len();
        let longueur = self.cadres.len() * 12;
        d.resize(pdata + longueur, 0);
        for (i, (a, b, taille)) in self.cadres.iter().enumerate() {
            let p = pdata + 12 * i;
            let info = base + d.len();
            put32(d, p, TEXT + a);
            put32(d, p + 4, TEXT + b);
            put32(d, p + 8, info);
            d.extend([1, 11, 3, 0, 11, 1]);
            d.extend(((*taille / 8) as u16).to_le_bytes());
            d.extend([1, 0x50, 0, 0]);
        }
        // Bloc vide de relocalisations (ABSOLUTE), image indépendante de sa base.
        let reloc = d.len();
        d.extend([0, 16, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0]);

        let mut f = vec![0; FILE];
        f[..2].copy_from_slice(b"MZ");
        put32(&mut f, 0x3c, 0x80);
        f[128..132].copy_from_slice(b"PE\0\0");
        put16(&mut f, 132, 0x8664);
        put16(&mut f, 134, 2);
        put16(&mut f, 148, 240);
        put16(&mut f, 150, 0x22);
        let opt = 152;
        let t = self.texte.len().next_multiple_of(FILE);
        let r = d.len().next_multiple_of(FILE);
        let o = &mut f[opt..opt + 240];
        put16(o, 0, 0x20b);
        put32(o, 4, t);
        put32(o, 8, r);
        put32(o, 16, TEXT);
        put32(o, 20, TEXT);
        o[24..32].copy_from_slice(&0x140000000u64.to_le_bytes());
        put32(o, 32, 4096);
        put32(o, 36, FILE);
        put16(o, 40, 6);
        put16(o, 48, 6);
        put32(o, 56, (base + d.len()).next_multiple_of(4096));
        put32(o, 60, FILE);
        put16(o, 68, if self.bureau { 2 } else { 3 });
        put16(o, 70, 0x160); // ASLR, DEP, haute entropie
        for (pos, val) in [
            (72, 0x400000),
            (80, 0x10000),
            (88, 0x100000),
            (96, 4096),
            (108, 16),
        ] {
            put32(o, pos, val);
        }
        for (index, debut, n) in [
            (1, desc, descripteurs),
            (3, pdata, longueur),
            (5, reloc, 12),
            (12, iat, taille),
        ] {
            put32(o, 112 + 8 * index, base + debut);
            put32(o, 116 + 8 * index, n);
        }
        for (off, nom, contenu, rva, brut, flags) in [
            (392, ".text", &self.texte, TEXT, t, 0x60000020),
            (432, ".rdata", &self.donnees, base, r, 0x40000040),
        ] {
            let pos = f.len();
            f[off..off + nom.len()].copy_from_slice(nom.as_bytes());
            put32(&mut f, off + 8, contenu.len());
            put32(&mut f, off + 12, rva);
            put32(&mut f, off + 16, brut);
            put32(&mut f, off + 20, pos);
            put32(&mut f, off + 36, flags);
            f.extend(contenu);
            f.resize(pos + brut, 0);
        }
        Ok(f)
    }
}
