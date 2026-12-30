// SPDX-License-Identifier: GPL-3.0-or-later
// In release niente finestra della console accanto all'app
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod aggiorna;
mod daticloud;
mod finestra;
mod impronte;
mod somme;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_dialog::DialogExt;

const PROGRAMMA: aggiorna::Programma = aggiorna::Programma {
    nome: "simple-hash-check",
    agente: "SimpleHashCheck",
    variabile: "SIMPLE_HASH_CHECK_CHECKLAST",
    repo: "fribbynetwork/simple-hash-check",
};

/// File aggiunti in una volta sola, anche aprendo cartelle con molti file dentro
const FILE_MASSIMI: usize = 2000;

#[derive(Default)]
struct Stato {
    /// Calcoli in corso, per poterli fermare
    in_corso: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// L'elenco di daticloud.it, scaricato una volta per avvio
    elenco: Mutex<Option<Arc<Vec<daticloud::Voce>>>>,
}

// ---------------------------------------------------------------- dove stanno i dati

/// La cartella del programma (su macOS quella che contiene il pacchetto .app)
fn cartella_eseguibile() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    for avo in exe.ancestors() {
        if avo.extension().map(|e| e == "app").unwrap_or(false) {
            if let Some(d) = avo.parent() {
                return d.to_path_buf();
            }
        }
    }
    exe.parent().map(|d| d.to_path_buf()).unwrap_or_else(|| PathBuf::from("."))
}

/// Su Windows il programma è sempre portatile (tutto accanto all'eseguibile). Su Linux e macOS lo è se
/// accanto al programma c'è un file vuoto chiamato «portable»; altrimenti i dati vanno nelle cartelle standard.
fn modo_portatile() -> bool {
    cfg!(windows) || cartella_eseguibile().join("portable").exists()
}

/// Cartella dei dati; per le prove si può indicare con SIMPLE_HASH_CHECK_DATA_DIR
fn cartella_dati() -> PathBuf {
    if let Ok(p) = std::env::var("SIMPLE_HASH_CHECK_DATA_DIR") {
        return PathBuf::from(p);
    }
    if modo_portatile() {
        return cartella_eseguibile();
    }
    let casa = std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("."));
    if cfg!(target_os = "macos") {
        casa.join("Library").join("Application Support").join("SimpleHashCheck")
    } else {
        std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| casa.join(".local").join("share"))
            .join("simple-hash-check")
    }
}

fn file_impostazioni() -> PathBuf {
    cartella_dati().join("simple-hash-check.json")
}

/// Vero dentro un pacchetto Flatpak (il file c'è solo lì): gli aggiornamenti si installano in un altro modo
fn in_flatpak() -> bool {
    cfg!(target_os = "linux") && Path::new("/.flatpak-info").exists()
}

// ---------------------------------------------------------------- comandi

/// Versione, cartella dei dati e i file passati all'avvio («Invia a», «Apri con», riga di comando)
#[tauri::command]
fn sistema(app: AppHandle) -> serde_json::Value {
    let avvio: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("--") && Path::new(a).exists()).collect();
    serde_json::json!({
        "versione": app.package_info().version.to_string(),
        "cartella": cartella_dati().to_string_lossy(),
        "avvio": avvio,
        "flatpak": in_flatpak(),
    })
}

#[tauri::command]
fn leggi_impostazioni() -> String {
    std::fs::read_to_string(file_impostazioni()).unwrap_or_default()
}

/// Scrive in un file provvisorio e poi lo rinomina: un file a metà non esiste mai
#[tauri::command]
fn salva_impostazioni(json: String) -> Result<(), String> {
    serde_json::from_str::<serde_json::Value>(&json).map_err(|_| "json".to_string())?;
    let f = file_impostazioni();
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("io|{e}"))?;
    }
    let tmp = f.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| format!("io|{e}"))?;
    std::fs::rename(&tmp, &f).map_err(|e| format!("io|{e}"))
}

/// Un file da controllare o un elenco di impronte (con le sue voci)
#[derive(serde::Serialize)]
struct Elemento {
    percorso: String,
    nome: String,
    byte: u64,
    /// Le voci, se il file è un elenco di impronte (SHA256SUMS…)
    elenco: Option<Vec<somme::Voce>>,
}

fn aggiungi_cartella(dir: &Path, fuori: &mut Vec<Elemento>, troppi: &mut bool) {
    let Ok(lettura) = std::fs::read_dir(dir) else { return };
    let mut voci: Vec<PathBuf> = lettura.filter_map(|e| e.ok().map(|e| e.path())).collect();
    voci.sort();
    for p in voci {
        if fuori.len() >= FILE_MASSIMI {
            *troppi = true;
            return;
        }
        // I collegamenti simbolici alle cartelle non si seguono: si eviterebbero giri infiniti
        let Ok(meta) = std::fs::symlink_metadata(&p) else { continue };
        if meta.is_dir() {
            aggiungi_cartella(&p, fuori, troppi);
        } else if let Some(e) = elemento(&p) {
            fuori.push(e);
        }
    }
}

fn elemento(p: &Path) -> Option<Elemento> {
    let meta = std::fs::metadata(p).ok()?;
    if !meta.is_file() {
        return None;
    }
    Some(Elemento {
        percorso: p.to_string_lossy().to_string(),
        nome: p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        byte: meta.len(),
        elenco: somme::leggi(p),
    })
}

/// I file da controllare: quelli scelti o trascinati, anche dentro le cartelle (fino a 2000)
#[tauri::command(async)]
fn esamina(percorsi: Vec<String>) -> serde_json::Value {
    let mut fuori = Vec::new();
    let mut troppi = false;
    for s in percorsi {
        let p = PathBuf::from(&s);
        if p.is_dir() {
            aggiungi_cartella(&p, &mut fuori, &mut troppi);
        } else if fuori.len() >= FILE_MASSIMI {
            troppi = true;
        } else if let Some(e) = elemento(&p) {
            fuori.push(e);
        }
    }
    serde_json::json!({ "file": fuori, "troppi": troppi })
}

/// Calcola le impronte di un file, con l'avanzamento nell'evento «avanzamento»
#[tauri::command(async)]
fn calcola(app: AppHandle, stato: State<Stato>, id: String, percorso: String, algoritmi: Vec<String>) -> Result<impronte::Risultato, String> {
    let annulla = Arc::new(AtomicBool::new(false));
    stato.in_corso.lock().unwrap().insert(id.clone(), annulla.clone());
    let avanzamento = |letti: u64, totale: u64| {
        let _ = app.emit("avanzamento", serde_json::json!({ "id": id, "letti": letti, "totale": totale }));
    };
    let r = impronte::calcola(Path::new(&percorso), &algoritmi, &annulla, &avanzamento);
    stato.in_corso.lock().unwrap().remove(&id);
    r
}

#[tauri::command]
fn ferma(stato: State<Stato>, id: String) {
    if let Some(a) = stato.in_corso.lock().unwrap().get(&id) {
        a.store(true, Ordering::SeqCst);
    }
}

/// Cerca il file nell'elenco di daticloud.it (scaricato alla prima richiesta, poi tenuto in memoria)
#[tauri::command(async)]
fn daticloud_cerca(app: AppHandle, stato: State<Stato>, sha256: String, nome: String) -> Result<daticloud::Esito, String> {
    let gia = stato.elenco.lock().unwrap().clone();
    let elenco = match gia {
        Some(e) => e,
        None => {
            let e = Arc::new(daticloud::scarica(PROGRAMMA.agente, &app.package_info().version.to_string())?);
            *stato.elenco.lock().unwrap() = Some(e.clone());
            e
        }
    };
    Ok(daticloud::cerca(&elenco, &sha256, &nome))
}

/// Il testo negli appunti (per «Incolla»)
#[tauri::command(async)]
fn leggi_appunti() -> Result<String, String> {
    arboard::Clipboard::new().and_then(|mut a| a.get_text()).map_err(|e| format!("appunti|{e}"))
}

/// Copia un'impronta negli appunti
#[tauri::command(async)]
fn scrivi_appunti(testo: String) -> Result<(), String> {
    arboard::Clipboard::new().and_then(|mut a| a.set_text(testo)).map_err(|e| format!("appunti|{e}"))
}

/// La finestra di scelta dei file (più file insieme)
#[tauri::command(async)]
fn scegli_file(app: AppHandle) -> Vec<String> {
    app.dialog()
        .file()
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.to_string())
        .collect()
}

/// Controllo degli aggiornamenti: l'ultima versione su daticloud.it e se è più nuova di questa
#[tauri::command(async)]
fn aggiornamento_controlla(app: AppHandle) -> Result<serde_json::Value, String> {
    let attuale = app.package_info().version.to_string();
    let ultima = aggiorna::ultima_versione(&PROGRAMMA, &attuale)?;
    Ok(serde_json::json!({
        "attuale": attuale,
        "nuova": aggiorna::piu_nuova(&ultima, &attuale),
        "ultima": ultima,
    }))
}

/// Apre uno degli indirizzi del programma (pagina su daticloud.it, licenza, codice, fribbynetwork.net)
#[tauri::command]
fn apri_sito(chiave: String, lingua: String) -> Result<(), String> {
    let indirizzo = aggiorna::sito(&PROGRAMMA, &chiave, &lingua).ok_or_else(|| "sito".to_string())?;
    aggiorna::apri_pagina(&indirizzo)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Stato::default())
        .setup(|app| {
            #[allow(unused_mut)]
            let mut finestra = tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::default())
                .title("Simple Hash Check")
                .inner_size(1100.0, 780.0)
                .min_inner_size(720.0, 520.0)
                .center()
                .focused(true);
            // Portatile: anche i file del motore web stanno accanto al programma
            #[cfg(any(windows, target_os = "linux"))]
            if modo_portatile() {
                finestra = finestra.data_directory(cartella_dati().join(if cfg!(windows) { "" } else { "webview" }));
            }
            finestra::apri(finestra, cartella_dati())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            sistema,
            leggi_impostazioni,
            salva_impostazioni,
            esamina,
            calcola,
            ferma,
            daticloud_cerca,
            scegli_file,
            leggi_appunti,
            scrivi_appunti,
            aggiornamento_controlla,
            apri_sito
        ])
        .run(tauri::generate_context!())
        .expect("errore nell'avvio di Simple Hash Check");
}
