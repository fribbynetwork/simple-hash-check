// SPDX-License-Identifier: GPL-3.0-or-later
//! Confronto con i file pubblicati su daticloud.it.
//!
//! Il sito pubblica un file di testo fisso, `https://www.daticloud.it/checksum/elenco.txt`, con lo
//! SHA-256 dei file dei suoi programmi, uno per riga:
//!
//! ```text
//! impronta<TAB>programma<TAB>versione<TAB>nome del file<TAB>titolo
//! ```
//!
//! Il programma scarica l'elenco intero e confronta sul computer: al sito non arrivano né i nomi
//! dei file né le impronte. Si scarica solo se il controllo è acceso nelle impostazioni.

use std::time::Duration;

/// Una riga dell'elenco.
#[derive(Clone, Debug, PartialEq)]
pub struct Voce {
    pub impronta: String,
    pub programma: String,
    pub versione: String,
    pub file: String,
    pub titolo: String,
}

/// L'esito per un file.
#[derive(serde::Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Esito {
    /// `originale` (stessa impronta), `diverso` (stesso nome, impronta diversa), `sconosciuto`
    pub esito: &'static str,
    pub programma: String,
    pub versione: String,
    pub file: String,
    pub titolo: String,
}

const LIMITE: u64 = 4 * 1024 * 1024;

/// Indirizzo dell'elenco; per le prove si può cambiare con SIMPLE_HASH_CHECK_ELENCO.
fn indirizzo() -> String {
    std::env::var("SIMPLE_HASH_CHECK_ELENCO")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "https://www.daticloud.it/checksum/elenco.txt".into())
}

/// Scarica l'elenco. Errori: `dc|rete|<dettaglio>`, `dc|http|<codice>`, `dc|formato`.
pub fn scarica(agente_nome: &str, versione: &str) -> Result<Vec<Voce>, String> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let agente: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent(format!("{agente_nome}/{versione}"))
        .build()
        .into();
    let mut risposta = agente.get(&indirizzo()).call().map_err(|e| match e {
        ureq::Error::StatusCode(codice) => format!("dc|http|{codice}"),
        altro => format!("dc|rete|{altro}"),
    })?;
    let testo = risposta
        .body_mut()
        .with_config()
        .limit(LIMITE)
        .read_to_string()
        .map_err(|_| "dc|formato".to_string())?;
    leggi(&testo).ok_or_else(|| "dc|formato".into())
}

/// Le righe dell'elenco; `None` se non sembra l'elenco (una pagina HTML, un errore del server).
/// Le righe con un'impronta non valida si saltano.
pub fn leggi(testo: &str) -> Option<Vec<Voce>> {
    let t = testo.trim_start_matches('\u{feff}');
    if t.trim_start().starts_with('<') {
        return None;
    }
    let mut voci = Vec::new();
    for riga in t.lines() {
        if riga.trim().is_empty() || riga.starts_with('#') {
            continue;
        }
        let c: Vec<&str> = riga.split('\t').collect();
        if c.len() < 4 {
            continue;
        }
        let impronta = c[0].trim().to_lowercase();
        if impronta.len() != 64 || !impronta.bytes().all(|b| b.is_ascii_hexdigit()) || c[3].trim().is_empty() {
            continue;
        }
        voci.push(Voce {
            impronta,
            programma: c[1].trim().into(),
            versione: c[2].trim().into(),
            file: c[3].trim().into(),
            titolo: c.get(4).map(|s| s.trim()).unwrap_or("").into(),
        });
    }
    Some(voci)
}

/// Il nome senza il « (1)» che i browser aggiungono a un file scaricato due volte.
fn nome_normale(nome: &str) -> String {
    let n = nome.trim().to_lowercase();
    let (base, est) = match n.rsplit_once('.') {
        Some((b, e)) if !b.is_empty() => (b.to_string(), format!(".{e}")),
        _ => (n.clone(), String::new()),
    };
    let base = match base.rsplit_once(" (") {
        Some((b, r)) if r.ends_with(')') && r[..r.len() - 1].bytes().all(|x| x.is_ascii_digit()) && r.len() > 1 => b.to_string(),
        _ => base,
    };
    format!("{base}{est}")
}

/// Cerca il file: prima per impronta, poi per nome.
pub fn cerca(elenco: &[Voce], sha256: &str, nome: &str) -> Esito {
    let sha = sha256.trim().to_lowercase();
    let esito = |e: &'static str, v: Option<&Voce>| Esito {
        esito: e,
        programma: v.map(|v| v.programma.clone()).unwrap_or_default(),
        versione: v.map(|v| v.versione.clone()).unwrap_or_default(),
        file: v.map(|v| v.file.clone()).unwrap_or_default(),
        titolo: v.map(|v| v.titolo.clone()).unwrap_or_default(),
    };
    if let Some(v) = elenco.iter().find(|v| v.impronta == sha) {
        return esito("originale", Some(v));
    }
    let n = nome_normale(nome);
    if let Some(v) = elenco.iter().find(|v| nome_normale(&v.file) == n) {
        return esito("diverso", Some(v));
    }
    esito("sconosciuto", None)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "d2a880330263b8ffd67d9f055b88bf80e731e6862c4f2b51274bdf8166319efc";

    fn elenco() -> Vec<Voce> {
        leggi(&format!(
            "# Simple Hash Check\n{A}\tcmdrack\t0.1.1\tCmdRack_0.1.1_x64.exe\tCmdRack\nzzz\tx\t1\ty\n{}\tcmdrack\t0.1.0\tCmdRack.exe\n",
            "b".repeat(64)
        ))
        .unwrap()
    }

    #[test]
    fn lettura() {
        let e = elenco();
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].titolo, "CmdRack");
        assert_eq!(e[1].titolo, "");
        assert!(leggi("<!DOCTYPE html><html>").is_none());
        assert_eq!(leggi("").unwrap().len(), 0);
    }

    #[test]
    fn ricerca() {
        let e = elenco();
        let r = cerca(&e, &A.to_uppercase(), "qualsiasi.exe");
        assert_eq!((r.esito, r.versione.as_str()), ("originale", "0.1.1"));
        assert_eq!(cerca(&e, &"c".repeat(64), "CmdRack_0.1.1_x64 (2).exe").esito, "diverso");
        assert_eq!(cerca(&e, &"c".repeat(64), "cmdrack_0.1.1_x64.EXE").esito, "diverso");
        assert_eq!(cerca(&e, &"c".repeat(64), "altro.exe").esito, "sconosciuto");
    }

    #[test]
    fn nomi_normali() {
        assert_eq!(nome_normale("File (1).zip"), "file.zip");
        assert_eq!(nome_normale("File (abc).zip"), "file (abc).zip");
        assert_eq!(nome_normale("SHA256SUMS"), "sha256sums");
        assert_eq!(nome_normale("a ().zip"), "a ().zip");
    }
}
