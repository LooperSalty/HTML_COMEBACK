// Convention interne : chaque temporaire et chaque paramètre tient sur 8 octets.
// RAX transporte le résultat, RCX l'opérande droite. Les appels à la CRT
// réservent les 32 octets de la convention Microsoft x64 en bas de pile.
use super::pe::{Cible, Image};
use super::ty::Type;
use super::R;
pub(super) const EGAL: u8 = 0x84;
pub(super) const DIFFERENT: u8 = 0x85;
pub(super) const OVERFLOW: u8 = 0x80;

impl Image {
    pub fn marquer(&mut self, i: usize) {
        self.etiquettes.insert(i, self.texte.len());
    }
    pub fn debut(&mut self) -> usize {
        let p = self.texte.len();
        self.octets(&[0x55, 0x48, 0x89, 0xe5, 0x48, 0x81, 0xec]);
        self.entier(0);
        p
    }
    pub fn finir(&mut self, debut: usize, octets: usize) -> R<()> {
        let taille = (octets + 32).next_multiple_of(16);
        // Une seule page de garde, sans appel à __chkstk.
        if taille > 4000 {
            return Err(
                "pile locale supérieure à 4 Ko, réduisez les tableaux ou scindez la fonction"
                    .into(),
            );
        }
        self.texte[debut + 7..debut + 11].copy_from_slice(&(taille as u32).to_le_bytes());
        self.cadres.push((debut, self.texte.len(), taille));
        Ok(())
    }
    pub fn retour(&mut self) {
        self.octets(&[0x48, 0x8d, 0x65, 0, 0x5d, 0xc3]);
    }
    pub fn imm(&mut self, n: i64) {
        self.octets(&[0x48, 0xb8]);
        self.octets(&n.to_le_bytes());
    }
    pub fn charge(&mut self, position: i32) {
        self.octets(&[0x48, 0x8b, 0x85]);
        self.entier(position);
    }
    pub fn stocke(&mut self, position: i32) {
        self.octets(&[0x48, 0x89, 0x85]);
        self.entier(position);
    }
    pub fn droite(&mut self, position: i32) {
        self.octets(&[0x48, 0x8b, 0x8d]);
        self.entier(position);
    }
    pub fn adresse(&mut self, position: i32) {
        self.octets(&[0x48, 0x8d, 0x85]);
        self.entier(position);
    }
    pub fn litteral(&mut self, op: u8, texte: &str) {
        let offset = self.chaine(texte);
        self.relatif(&[0x48, 0x8d, op], Cible::Donnee(offset));
    }
    pub fn stop(&mut self, msg: &str, stdout: bool) {
        if stdout {
            self.litteral(0x0d, msg);
            self.appel("puts");
        } else {
            let s = format!("HTML_COMEBACK : {msg}\n");
            self.octets(&[0xb9, 2, 0, 0, 0]); // descripteur stderr
            self.litteral(0x15, &s);
            self.octets(&[0x41, 0xb8]);
            self.entier(s.len() as i32);
            self.appel("_write");
        }
        self.octets(&[0xb9, 1, 0, 0, 0]);
        self.appel("exit");
    }
    pub fn si_erreur(&mut self, condition: u8, msg: &str, stdout: bool) {
        // Condition inversée : en cas de succès, sauter le diagnostic.
        self.octets(&[0x0f, condition ^ 1]);
        let p = self.texte.len();
        self.entier(0);
        self.stop(msg, stdout);
        let distance = (self.texte.len() - p - 4) as i32;
        self.texte[p..p + 4].copy_from_slice(&distance.to_le_bytes());
    }
    pub fn verifie_plage(&mut self, ty: &Type) {
        if let Some((min, max)) = ty.bornes() {
            // mov rdx, imm64 ; cmp rax, rdx
            let message = format!("valeur hors limites pour {}", ty.nom());
            for (limite, condition) in [(min, 0x8c), (max, 0x8f)] {
                if limite == i64::MIN || limite == i64::MAX {
                    continue;
                }
                self.octets(&[0x48, 0xba]);
                self.octets(&limite.to_le_bytes());
                self.octets(&[0x48, 0x39, 0xd0]);
                self.si_erreur(condition, &message, false);
            }
        }
    }
    pub fn afficher(&mut self, ty: &Type) -> R<()> {
        let format = match ty {
            Type::Entier(_) => "%I64d",
            Type::Reel => "%.15g",
            Type::Texte => "%s",
            Type::Bool => {
                self.octets(&[0x48, 0x85, 0xc0]);
                self.litteral(5, "false");
                self.litteral(0x15, "true");
                self.octets(&[0x48, 0x0f, 0x45, 0xc2]); // cmovne rax,rdx
                "%s"
            }
            _ => return Err("valeur non affichable".into()),
        };
        self.octets(&[0x48, 0x89, 0xc2]); // rdx = rax
        if *ty == Type::Reel {
            self.octets(&[0x66, 0x48, 0x0f, 0x6e, 0xc8]);
        }
        self.litteral(0x0d, format);
        self.appel("printf");
        Ok(())
    }
    pub fn lire(&mut self, ty: &Type, tampon: i32) -> R<()> {
        if !ty.nombre() {
            return Err("type numérique attendu par lire".into());
        }
        let msg = format!("entrée invalide pour {}", ty.nom());
        self.octets(&[0x31, 0xc9]);
        self.appel("fflush");
        self.appel("__iob_func"); // entrée standard, premier élément de la table
        self.octets(&[0x49, 0x89, 0xc0, 0xba, 0, 1, 0, 0]);
        self.octets(&[0x48, 0x8d, 0x8d]);
        self.entier(tampon);
        self.appel("fgets");
        self.octets(&[0x48, 0x85, 0xc0]);
        self.si_erreur(EGAL, &msg, false);
        self.octets(&[0x48, 0x89, 0xc1]);
        self.appel("strlen");
        self.octets(&[0x3d, 255, 0, 0, 0]);
        self.si_erreur(EGAL, "ligne trop longue pour lire", false);
        self.appel("_errno");
        self.octets(&[0xc7, 0, 0, 0, 0, 0]);
        self.octets(&[0x48, 0x8d, 0x8d]);
        self.entier(tampon); // rcx = texte
        self.octets(&[0x48, 0x8d, 0x95]);
        self.entier(tampon + 256); // rdx = &fin
        self.octets(&[0x41, 0xb8, 10, 0, 0, 0]);
        if *ty == Type::Reel {
            self.appel("strtod");
            self.depuis_xmm();
        } else {
            self.appel("_strtoi64");
        }
        self.stocke(tampon + 264);
        self.appel("_errno");
        self.octets(&[0x83, 0x38, 0]);
        self.si_erreur(DIFFERENT, &msg, false);
        self.adresse(tampon);
        self.droite(tampon + 256);
        self.octets(&[0x48, 0x39, 0xc8]);
        self.si_erreur(EGAL, &msg, false);
        self.litteral(0x15, " \r\n\t");
        self.appel("strspn");
        self.droite(tampon + 256);
        self.octets(&[0x80, 0x3c, 0x01, 0]); // cmp byte ptr [rcx+rax],0
        self.si_erreur(DIFFERENT, &msg, false);
        self.charge(tampon + 264);
        self.verifie_plage(ty);
        Ok(())
    }

    pub fn vers_xmm(&mut self) {
        self.octets(&[0x66, 0x48, 0x0f, 0x6e, 0xc0]);
    }
    pub fn depuis_xmm(&mut self) {
        self.octets(&[0x66, 0x48, 0x0f, 0x7e, 0xc0]);
    }
    pub fn calcul(&mut self, op: &str, ty: &Type) -> R<Type> {
        let reel = *ty == Type::Reel;
        if reel {
            self.vers_xmm();
            self.octets(&[0x66, 0x48, 0x0f, 0x6e, 0xc9]); // movq xmm1,rcx
        }
        if matches!(op, "==" | "!=" | "<" | ">" | "<=" | ">=") {
            if reel {
                self.octets(&[0x66, 0x0f, 0x2e, 0xc1]); // ucomisd
            } else if *ty == Type::Texte {
                self.octets(&[0x48, 0x89, 0xca, 0x48, 0x89, 0xc1]);
                self.appel("strcmp");
                self.octets(&[0x85, 0xc0]);
            } else if ty.entier() || *ty == Type::Bool {
                self.octets(&[0x48, 0x39, 0xc8]);
            } else {
                return Err("comparaison non gérée".into());
            }
            let cc = match op {
                "==" => 0x94,
                "!=" => 0x95,
                "<" if reel => 0x92,
                "<=" if reel => 0x96,
                ">" if reel => 0x97,
                ">=" if reel => 0x93,
                "<" => 0x9c,
                "<=" => 0x9e,
                ">" => 0x9f,
                _ => 0x9d,
            };
            self.octets(&[0x0f, cc, 0xc0]);
            if reel {
                // Si un opérande est NaN, seule l'inégalité est vraie.
                if op == "!=" {
                    self.octets(&[0x0f, 0x9a, 0xc2, 0x08, 0xd0]);
                } else {
                    self.octets(&[0x0f, 0x9b, 0xc2, 0x20, 0xd0]);
                }
            }
            self.octets(&[0x0f, 0xb6, 0xc0]);
            return Ok(Type::Bool);
        }
        if reel {
            let ins = match op {
                "+" => 0x58,
                "-" => 0x5c,
                "*" => 0x59,
                "/" => 0x5e,
                _ => return Err("opération réelle non gérée".into()),
            };
            self.octets(&[0xf2, 0x0f, ins, 0xc1]);
            self.depuis_xmm();
            return Ok(Type::Reel);
        }
        if !ty.entier() {
            return Err("deux nombres attendus".into());
        }
        match op {
            "+" => self.octets(&[0x48, 1, 0xc8]),
            "-" => self.octets(&[0x48, 0x29, 0xc8]),
            "*" => self.octets(&[0x48, 0x0f, 0xaf, 0xc1]),
            "/" | "%" => {
                self.octets(&[0x48, 0x85, 0xc9]);
                self.si_erreur(EGAL, "division par zéro", false);
                // i64::MIN / -1 provoquerait une exception matérielle.
                self.octets(&[0x48, 0x89, 0xc2, 0x48, 0xf7, 0xda, 0x0f, 0x90, 0xc2]); // seto dl
                self.octets(&[0x48, 0x83, 0xf9, 0xff, 0x0f, 0x94, 0xc6, 0x84, 0xf2]); // sete dh ; test dl,dh
                self.si_erreur(DIFFERENT, "débordement lors de la division", false);
                self.octets(&[0x48, 0x99, 0x48, 0xf7, 0xf9]); // cqo ; idiv rcx
                if op == "%" {
                    self.octets(&[0x48, 0x89, 0xd0]);
                }
            }
            "&" => self.octets(&[0x48, 0x21, 0xc8]),
            "|" => self.octets(&[0x48, 0x09, 0xc8]),
            "^" => self.octets(&[0x48, 0x31, 0xc8]),
            "<<" | ">>" => {
                self.octets(&[0x48, 0x83, 0xf9, ty.largeur()]);
                self.si_erreur(0x83, "décalage hors limites", false);
                self.octets(&[0x48, 0xd3, if op == "<<" { 0xe0 } else { 0xf8 }]);
                self.tronquer(ty);
            }
            _ => return Err(format!("opérateur non géré {op}")),
        }
        if matches!(op, "+" | "-" | "*") {
            self.si_erreur(OVERFLOW, "débordement entier", false);
        }
        self.verifie_plage(ty);
        Ok(ty.clone())
    }
    pub fn tronquer(&mut self, t: &Type) {
        match t.nom() {
            "i8" => self.octets(&[0x48, 0x0f, 0xbe, 0xc0]),
            "u8" => self.octets(&[0x0f, 0xb6, 0xc0]),
            "i16" => self.octets(&[0x48, 0x0f, 0xbf, 0xc0]),
            "u16" => self.octets(&[0x0f, 0xb7, 0xc0]),
            "i32" => self.octets(&[0x48, 0x63, 0xc0]),
            "u32" => self.octets(&[0x89, 0xc0]),
            _ => (),
        }
    }
}
