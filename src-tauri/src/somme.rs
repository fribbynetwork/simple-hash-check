// SPDX-License-Identifier: GPL-3.0-or-later
//! File con l'elenco delle impronte (SHA256SUMS, checksums.txt, file.iso.sha256…).
//!
//! Formati letti, una riga per file:
//! - `impronta  nome` oppure `impronta *nome` (sha256sum, md5sum e simili);
//! - `SHA256 (nome) = impronta` (BSD, macOS);
//! - una sola impronta senza nome, in `nome.iso.sha256`: vale per `nome.iso`.
//!
//! Si riconoscono dal nome del file e si leggono solo se piccoli: un file qualsiasi trascinato
//! nella finestra non viene mai interpretato come elenco.

use std::path::{Component, Path, PathBuf};

/// Un file dell'elenco.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct Voce {
    /// Il nome come scritto nell'elenco
    pub nome: String,
    /// Il percorso completo, nella cartella dell'elenco
    pub percorso: String,
    pub esiste: bool,
    pub algoritmo: String,
    pub impronta: String,
}

const MASSIMO: u64 = 4 * 1024 * 1024;

/// Estensioni di un file con un'impronta sola o con l'elenco: algoritmo che indicano.
fn algoritmo_estensione(nome: &str) -> Option<&'static str> {
    let n = nome.to_lowercase();
    let est = n.rsplit('.').next().unwrap_or("");
    match est {
        "sha256" | "sha256sum" | "sha256sums" => Some("sha256"),
        "sha1" | "sha1sum" | "sha1sums" => Some("sha1"),
        "md5" | "md5sum" | "md5sums" => Some("md5"),
        "sha512" | "sha512sum" | "sha512sums" => Some("sha512"),
        "b3" | "blake3" | "b3sum" | "b3sums" => Some("blake3"),
        "crc32" | "sfv" => Some("crc32"),
        _ => None,
    }
}

/// Il nome fa pensare a un elenco di impronte?
pub fn sembra_elenco(nome: &str) -> bool {
    let n = nome.to_lowercase();
    algoritmo_estensione(&n).is_some()
        || n.contains("sums")
        || n.starts_with("checksum")
        || n.ends_with(".digests")
        || n == "hashes.txt"
}

/// L'algoritmo di un'impronta dalla lunghezza; con 64 caratteri decide il nome dell'elenco
/// (B3SUMS = BLAKE3, altrimenti SHA-256).
fn algoritmo_lunghezza(lunghezza: usize, suggerito: Option<&str>) -> Option<String> {
    let a = match lunghezza {
        8 => "crc32",
        32 => "md5",
        40 => "sha1",
        64 => {
            if suggerito == Some("blake3") {
                "blake3"
            } else {
                "sha256"
            }
        }
        128 => "sha512",
        _ => return None,
    };
    Some(a.into())
}

fn algoritmo_bsd(nome: &str) -> Option<&'static str> {
    match nome.to_uppercase().replace('-', "").as_str() {
        "SHA256" => Some("sha256"),
        "SHA1" => Some("sha1"),
        "MD5" => Some("md5"),
        "SHA512" => Some("sha512"),
        "BLAKE3" => Some("blake3"),
        "CRC32" => Some("crc32"),
        _ => None,
    }
}

fn esadecimale(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Un nome relativo senza `..` né percorsi assoluti: l'elenco non può indicare file fuori dalla sua cartella.
fn nome_sicuro(nome: &str) -> Option<PathBuf> {
    let n = nome.trim().trim_start_matches("./").replace('\\', "/");
    // «C:» è un disco su Windows: fuori anche dove il sistema lo prenderebbe per un nome
    if n.is_empty() || n.contains(':') {
        return None;
    }
    let p = PathBuf::from(&n);
    if p.components().all(|c| matches!(c, Component::Normal(_))) {
        Some(p)
    } else {
        None
    }
}

/// Le voci di un testo. `None` se anche una sola riga non è nel formato: allora non è un elenco.
pub fn leggi_testo(testo: &str, nome_file: &str) -> Option<Vec<(String, String, String)>> {
    let suggerito = algoritmo_estensione(nome_file).or_else(|| {
        let n = nome_file.to_lowercase();
        if n.contains("b3") || n.contains("blake3") {
            Some("blake3")
        } else if n.contains("sha512") {
            Some("sha512")
        } else if n.contains("sha1") {
            Some("sha1")
        } else if n.contains("md5") {
            Some("md5")
        } else {
            None
        }
    });
    let mut voci = Vec::new();
    for riga in testo.lines() {
        let r = riga.trim_start_matches('\u{feff}').trim();
        if r.is_empty() || r.starts_with('#') || r.starts_with(';') {
            continue;
        }
        // BSD: SHA256 (nome) = impronta
        if let Some((sinistra, impronta)) = r.rsplit_once(") = ") {
            let (alg, nome) = sinistra.split_once(" (")?;
            let alg = algoritmo_bsd(alg)?;
            let impronta = impronta.trim();
            if !esadecimale(impronta) || algoritmo_lunghezza(impronta.len(), Some(alg)).as_deref() != Some(alg) {
                return None;
            }
            voci.push((nome.to_string(), alg.to_string(), impronta.to_lowercase()));
            continue;
        }
        // GNU: impronta  nome / impronta *nome; da sola se il file ha un'impronta sola
        let (impronta, resto) = match r.split_once(char::is_whitespace) {
            Some((i, n)) => (i, n.trim_start().trim_start_matches('*')),
            None => (r, ""),
        };
        if !esadecimale(impronta) {
            return None;
        }
        let alg = algoritmo_lunghezza(impronta.len(), suggerito)?;
        voci.push((resto.to_string(), alg, impronta.to_lowercase()));
    }
    if voci.is_empty() {
        return None;
    }
    // Un'impronta senza nome vale solo se è l'unica riga: è il file con lo stesso nome senza estensione
    if voci.iter().any(|v| v.0.is_empty()) {
        if voci.len() != 1 || algoritmo_estensione(nome_file).is_none() {
            return None;
        }
        let base = nome_file.rsplit_once('.').map(|(b, _)| b).unwrap_or(nome_file);
        voci[0].0 = base.to_string();
    }
    Some(voci)
}

/// Legge l'elenco: `None` se il file non sembra un elenco, è troppo grande o non è nel formato.
pub fn leggi(percorso: &Path) -> Option<Vec<Voce>> {
    let nome_file = percorso.file_name()?.to_string_lossy().to_string();
    if !sembra_elenco(&nome_file) {
        return None;
    }
    let meta = std::fs::metadata(percorso).ok()?;
    if !meta.is_file() || meta.len() > MASSIMO {
        return None;
    }
    let byte = std::fs::read(percorso).ok()?;
    let testo = String::from_utf8_lossy(&byte);
    let cartella = percorso.parent().unwrap_or(Path::new("."));
    let mut voci = Vec::new();
    for (nome, algoritmo, impronta) in leggi_testo(&testo, &nome_file)? {
        let p = nome_sicuro(&nome)?;
        let completo = cartella.join(p);
        voci.push(Voce {
            esiste: completo.is_file(),
            percorso: completo.to_string_lossy().to_string(),
            nome,
            algoritmo,
            impronta,
        });
    }
    Some(voci)
}

#[cfg(test)]
mod tests {
    use super::*;

    const H64: &str = "d2a880330263b8ffd67d9f055b88bf80e731e6862c4f2b51274bdf8166319efc";

    #[test]
    fn nomi() {
        assert!(sembra_elenco("SHA256SUMS"));
        assert!(sembra_elenco("checksums.txt"));
        assert!(sembra_elenco("ubuntu.iso.sha256"));
        assert!(sembra_elenco("B3SUMS"));
        assert!(!sembra_elenco("CmdRack_0.1.1_x64.exe"));
        assert!(!sembra_elenco("note.txt"));
    }

    #[test]
    fn formati() {
        let t = format!("{H64}  CmdRack.exe\n{} *altro file.zip\n\n# commento\n", "a".repeat(64));
        let v = leggi_testo(&t, "SHA256SUMS").unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0], ("CmdRack.exe".into(), "sha256".into(), H64.into()));
        assert_eq!(v[1].0, "altro file.zip");

        let bsd = format!("SHA256 (CmdRack.exe) = {}\nMD5 (a.txt) = {}\n", H64.to_uppercase(), "b".repeat(32));
        let v = leggi_testo(&bsd, "checksums.txt").unwrap();
        assert_eq!(v[0], ("CmdRack.exe".into(), "sha256".into(), H64.into()));
        assert_eq!(v[1].1, "md5");

        let b3 = leggi_testo(&format!("{H64}  a.bin\n"), "B3SUMS").unwrap();
        assert_eq!(b3[0].1, "blake3");

        let solo = leggi_testo(&format!("{H64}\n"), "ubuntu.iso.sha256").unwrap();
        assert_eq!(solo[0].0, "ubuntu.iso");
    }

    #[test]
    fn non_elenchi() {
        assert!(leggi_testo("ciao a tutti\n", "SHA256SUMS").is_none());
        assert!(leggi_testo(&format!("{H64}  a\nriga strana\n"), "SHA256SUMS").is_none());
        assert!(leggi_testo("", "SHA256SUMS").is_none());
        assert!(leggi_testo("abc123  file\n", "SHA256SUMS").is_none());
        // Due impronte senza nome: non si sa a chi vanno
        assert!(leggi_testo(&format!("{H64}\n{H64}\n"), "a.sha256").is_none());
    }

    #[test]
    fn percorsi() {
        assert!(nome_sicuro("../segreto").is_none());
        assert!(nome_sicuro("/etc/passwd").is_none());
        assert!(nome_sicuro("C:\\Windows\\x").is_none());
        assert_eq!(nome_sicuro("./sub/a.iso").unwrap(), PathBuf::from("sub/a.iso"));
    }
}
