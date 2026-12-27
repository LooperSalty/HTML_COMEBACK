// Format H2B v1. Chaque instruction a un opcode, une longueur u32 LE et un opérande UTF-8.
mod compilation;
mod execution;
pub mod natif;
use crate::{balises, Resultat};

const MAGIC: &[u8] = b"H2B\x01";
macro_rules! opcodes {
    ($($op:ident),*) => {
        #[derive(Clone,Copy,Debug,PartialEq)]
        #[repr(u8)]
        enum Op { $($op),* }
        const OPS:&[Op]=&[$(Op::$op),*];
    }
}
opcodes!(
    Fonction, Const, Charge, Range, Binaire, Unaire, Appel, Retour, Saute, SiFaux, Double, Jette,
    Affiche, Verifie, Tableau, Indice, Repete, Change, Fin
);
struct Instruction(Op, String);

pub fn compiler(source: &str) -> Resultat<Vec<u8>> {
    let instructions = compilation::generer(&balises::lire(source)?, false, false)?.code;
    let mut octets = MAGIC.to_vec();
    for Instruction(op, s) in instructions {
        octets.push(op as u8);
        octets.extend((s.len() as u32).to_le_bytes());
        octets.extend(s.as_bytes());
    }
    Ok(octets)
}

pub fn executer(octets: &[u8]) -> Result<i32, String> {
    let mut data = octets.strip_prefix(MAGIC).ok_or("signature H2B invalide")?;
    let mut code = Vec::new();
    while !data.is_empty() {
        let entete = data.get(..5).ok_or("instruction H2B tronquée")?;
        let op = *OPS.get(entete[0] as usize).ok_or("opcode H2B inconnu")?;
        let n = u32::from_le_bytes(entete[1..].try_into().unwrap()) as usize;
        data = &data[5..];
        let s = std::str::from_utf8(data.get(..n).ok_or("opérande H2B tronqué")?)
            .map_err(|_| "opérande UTF-8 invalide")?;
        code.push(Instruction(op, s.to_owned()));
        data = &data[n..];
    }
    if !matches!(code.last(), Some(Instruction(Op::Fin, _))) {
        return Err("programme H2B incomplet".into());
    }
    execution::executer(&code)
}
