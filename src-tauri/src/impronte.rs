// SPDX-License-Identifier: GPL-3.0-or-later
//! Calcolo delle impronte di un file.
//!
//! Il file si legge una volta sola, a pezzi da 1 MB: ogni algoritmo ha il suo thread e riceve gli
//! stessi pezzi, così più algoritmi insieme costano quasi come il più lento da solo e un file di
//! molti GB non riempie la memoria.

use sha2::Digest;
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// Gli algoritmi, con il nome usato fra interfaccia e Rust.
pub const ALGORITMI: [&str; 6] = ["sha256", "sha1", "md5", "sha512", "blake3", "crc32"];

const PEZZO: usize = 1024 * 1024;

enum Calcolatore {
    Sha256(sha2::Sha256),
    Sha1(sha1::Sha1),
    Md5(md5::Md5),
    Sha512(sha2::Sha512),
    Blake3(Box<blake3::Hasher>),
    Crc32(crc32fast::Hasher),
}

impl Calcolatore {
    fn nuovo(nome: &str) -> Option<Self> {
        Some(match nome {
            "sha256" => Self::Sha256(sha2::Sha256::new()),
            "sha1" => Self::Sha1(sha1::Sha1::new()),
            "md5" => Self::Md5(md5::Md5::new()),
            "sha512" => Self::Sha512(sha2::Sha512::new()),
            "blake3" => Self::Blake3(Box::new(blake3::Hasher::new())),
            "crc32" => Self::Crc32(crc32fast::Hasher::new()),
            _ => return None,
        })
    }

    fn aggiungi(&mut self, dati: &[u8]) {
        match self {
            Self::Sha256(h) => h.update(dati),
            Self::Sha1(h) => h.update(dati),
            Self::Md5(h) => h.update(dati),
            Self::Sha512(h) => h.update(dati),
            Self::Blake3(h) => {
                h.update(dati);
            }
            Self::Crc32(h) => h.update(dati),
        }
    }

    /// L'impronta in esadecimale minuscolo.
    fn fine(self) -> String {
        match self {
            Self::Sha256(h) => esadecimale(&h.finalize()),
            Self::Sha1(h) => esadecimale(&h.finalize()),
            Self::Md5(h) => esadecimale(&h.finalize()),
            Self::Sha512(h) => esadecimale(&h.finalize()),
            Self::Blake3(h) => h.finalize().to_hex().to_string(),
            Self::Crc32(h) => format!("{:08x}", h.finalize()),
        }
    }
}

fn esadecimale(byte: &[u8]) -> String {
    byte.iter().map(|b| format!("{b:02x}")).collect()
}

/// Il risultato: dimensione letta e, per ogni algoritmo chiesto, l'impronta.
#[derive(serde::Serialize)]
pub struct Risultato {
    pub byte: u64,
    pub impronte: std::collections::BTreeMap<String, String>,
}

/// Errore di apertura o lettura in un codice per l'interfaccia.
fn errore(e: &std::io::Error) -> String {
    match e.kind() {
        ErrorKind::NotFound => "non_trovato".into(),
        ErrorKind::PermissionDenied => "accesso".into(),
        _ => format!("lettura|{e}"),
    }
}

/// Calcola le impronte chieste. `avanzamento(letti, totale)` viene chiamato al massimo dieci volte
/// al secondo; con `annulla` acceso si ferma e restituisce `annullato`.
pub fn calcola(
    percorso: &Path,
    algoritmi: &[String],
    annulla: &AtomicBool,
    avanzamento: &dyn Fn(u64, u64),
) -> Result<Risultato, String> {
    let mut nomi: Vec<&str> = ALGORITMI.iter().copied().filter(|a| algoritmi.iter().any(|x| x == a)).collect();
    nomi.dedup();
    if nomi.is_empty() {
        return Err("algoritmo".into());
    }
    let mut file = File::open(percorso).map_err(|e| errore(&e))?;
    let meta = file.metadata().map_err(|e| errore(&e))?;
    if meta.is_dir() {
        return Err("cartella".into());
    }
    let totale = meta.len();

    std::thread::scope(|s| {
        // Un thread per algoritmo; la coda corta tiene ferma la lettura se un algoritmo resta indietro
        let mut code = Vec::new();
        let mut lavori = Vec::new();
        for nome in &nomi {
            let (tx, rx) = mpsc::sync_channel::<Arc<Vec<u8>>>(4);
            let mut c = Calcolatore::nuovo(nome).expect("algoritmo conosciuto");
            code.push(tx);
            lavori.push((
                nome.to_string(),
                s.spawn(move || {
                    for pezzo in rx {
                        c.aggiungi(&pezzo);
                    }
                    c.fine()
                }),
            ));
        }

        let mut letti: u64 = 0;
        let mut ultimo = Instant::now() - Duration::from_secs(1);
        let esito: Result<(), String> = loop {
            if annulla.load(Ordering::SeqCst) {
                break Err("annullato".into());
            }
            let mut buf = vec![0u8; PEZZO];
            let mut pieno = 0;
            // Riempie il pezzo (da rete o da USB una lettura può restituire meno byte)
            while pieno < PEZZO {
                match file.read(&mut buf[pieno..]) {
                    Ok(0) => break,
                    Ok(n) => pieno += n,
                    Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                    Err(e) => return Err(errore(&e)),
                }
            }
            if pieno == 0 {
                break Ok(());
            }
            buf.truncate(pieno);
            letti += pieno as u64;
            let pezzo = Arc::new(buf);
            for tx in &code {
                let _ = tx.send(pezzo.clone());
            }
            if ultimo.elapsed() >= Duration::from_millis(100) {
                avanzamento(letti, totale);
                ultimo = Instant::now();
            }
        };
        drop(code);
        let mut impronte = std::collections::BTreeMap::new();
        for (nome, lavoro) in lavori {
            impronte.insert(nome, lavoro.join().map_err(|_| "lettura|thread".to_string())?);
        }
        esito?;
        avanzamento(letti, totale);
        Ok(Risultato { byte: letti, impronte })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prova(contenuto: &[u8]) -> Risultato {
        // Una cartella per ogni chiamata: le prove girano insieme e ognuna cancella la sua
        let dir = std::env::temp_dir().join(format!("shc-prova-{}-{}", std::process::id(), contenuto.len()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join(format!("f{}", contenuto.len()));
        std::fs::write(&f, contenuto).unwrap();
        let tutti: Vec<String> = ALGORITMI.iter().map(|s| s.to_string()).collect();
        let r = calcola(&f, &tutti, &AtomicBool::new(false), &|_, _| {}).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        r
    }

    #[test]
    fn impronte_note() {
        let r = prova(b"abc");
        assert_eq!(r.byte, 3);
        let i = &r.impronte;
        assert_eq!(i["sha256"], "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(i["sha1"], "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(i["md5"], "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(&i["sha512"][..16], "ddaf35a193617aba");
        assert_eq!(i["blake3"], "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85");
        assert_eq!(i["crc32"], "352441c2");
    }

    #[test]
    fn file_vuoto_e_grande() {
        let r = prova(b"");
        assert_eq!(r.impronte["sha256"], "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        // Più pezzi da 1 MB: lo stesso risultato del calcolo in un colpo solo
        let dati: Vec<u8> = (0..(PEZZO * 3 + 12345)).map(|i| (i % 251) as u8).collect();
        let r = prova(&dati);
        assert_eq!(r.byte, dati.len() as u64);
        assert_eq!(r.impronte["sha256"], esadecimale(&sha2::Sha256::digest(&dati)));
        assert_eq!(r.impronte["blake3"], blake3::hash(&dati).to_hex().to_string());
    }
}
