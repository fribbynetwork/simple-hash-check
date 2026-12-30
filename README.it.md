# Simple Hash Check

**Simple Hash Check** è un programma libero e open source che controlla i file scaricati con SHA-256 e altre impronte.
Trascini i file nella finestra, incolli l'impronta pubblicata dal sito da cui li hai scaricati e un riquadro verde o
rosso ti dice subito se coincidono. Funziona su Windows, macOS e Linux; su Windows è un solo eseguibile portatile.

*[Read in English](README.md)*

- **Impronte**: SHA-256, SHA-1 e MD5 si calcolano da sole; SHA-512, BLAKE3 e CRC32 con un clic sotto ogni file. Quali
  calcolare da sole si sceglie nelle Impostazioni. Il file si legge una volta sola e ogni impronta ha il suo thread:
  più impronte insieme costano quasi come la più lenta (un file da 2 GB in pochi secondi da un SSD) e un file di molti
  GB non riempie la memoria.
- **Trascinamento**, **Scegli file…** (Ctrl+O) o file passati all'avvio (*Invia a* e *Apri con* di Windows, riga di
  comando). Anche più file insieme e cartelle intere (fino a 2000 file).
- **Impronta da confrontare**: incolli l'impronta presa da daticloud.it, da GitHub o da un altro sito. Il programma
  riconosce il tipo dalla lunghezza (8 CRC32, 32 MD5, 40 SHA-1, 64 SHA-256 o BLAKE3, 128 SHA-512), accetta maiuscole o
  minuscole, spazi e le forme `sha256:…` (GitHub), `SHA256 (file) = …` e `impronta  file`. Se quel tipo è spento nelle
  Impostazioni, lo calcola in quel momento. **Verde**: il file è identico. **Rosso**: il file è stato scaricato male, è
  stato modificato oppure l'impronta è di un altro file.
- **Due file**: con due file in elenco, un riquadro dice se sono uguali.
- **Elenchi di impronte**: trascini un `SHA256SUMS`, `checksums.txt`, `B3SUMS` o `file.iso.sha256` e si controllano tutti
  i file che elenca, nella stessa cartella: coincide, diverso o mancante. Formati GNU (`impronta  nome`) e BSD
  (`SHA256 (nome) = impronta`). L'elenco non può indicare file fuori dalla sua cartella.
- Pulsante **Copia** accanto a ogni impronta.
- **Programmi di daticloud.it**: riconosce i file originali dei programmi pubblicati su daticloud.it (vedi sotto).
- Interfaccia in **italiano, inglese, spagnolo, francese, tedesco e olandese**, tema chiaro e scuro.

## Il controllo su daticloud.it

daticloud.it pubblica un file di testo semplice, `https://www.daticloud.it/checksum/elenco.txt`, con lo SHA-256 dei
file dei suoi programmi (CmdRack, Simple Robocopy, Simple Hash Check…), uno per riga, anche delle versioni precedenti.
Il programma scarica l'elenco intero una volta per avvio e confronta sul computer: al sito non arrivano né i nomi né le
impronte dei tuoi file, solo la richiesta dell'elenco, come per ogni sito. L'esito:

- **File originale di daticloud.it** (verde): stessa impronta di un file pubblicato; si vedono programma, versione e nome
  del file.
- **Diverso dal file pubblicato su daticloud.it** (rosso): ha il nome di un file pubblicato ma un'altra impronta, quindi
  è stato modificato o è danneggiato.
- Altrimenti una breve nota: il file non è di quei programmi e conta solo il confronto con l'impronta incollata.

Con il controllo acceso lo SHA-256 si calcola sempre. Si spegne nelle Impostazioni: allora il programma non si collega a
niente (a parte il controllo degli aggiornamenti, che ha la sua casella).

## Controllo degli aggiornamenti

Una volta al giorno, all'avvio, il programma chiede a `https://www.daticloud.it/checklast/simple-hash-check` il numero
dell'ultima versione: un piccolo file di testo che contiene solo il numero. Non invia dati: il server vede l'indirizzo
IP e, nello User-Agent, nome e versione del programma, come per ogni richiesta a un sito. Se c'è una versione più nuova,
una finestra propone **Scarica** (apre la pagina del programma su daticloud.it, un indirizzo scritto nel programma e mai
preso dalla risposta), **Più tardi** o **Salta questa versione**. Il controllo si spegne nelle Impostazioni, dove c'è
anche **Controlla ora**.

## Linux: AppImage, .deb o Flatpak

Il Flatpak funziona su tutte le distribuzioni con `flatpak` (su Linux Mint c'è già) e si può installare in due modi.
In tutti e due i casi il runtime GNOME arriva da Flathub la prima volta.

- **Dall'archivio di daticloud.it**, firmato: le versioni nuove arrivano con gli aggiornamenti degli altri programmi o
  con `flatpak update`.

  ```bash
  flatpak install https://flatpak.daticloud.it/simple-hash-check.flatpakref
  ```

- **Dal file `.flatpak`** della pagina delle release: si apre con il gestore dei programmi oppure con il comando qui
  sotto. Non si aggiorna da solo: per una versione nuova si scarica e si apre il file nuovo.

  ```bash
  flatpak install ./SimpleHashCheck_0.1.0_x86_64.flatpak
  ```

Il pacchetto può **leggere** i tuoi file ma non modificarli: gli serve per le cartelle trascinate e per i file accanto a
un `SHA256SUMS`. I file in `/tmp` e nelle cartelle di sistema non li vede.

## Dove stanno le impostazioni

Su Windows il programma è sempre portatile: `simple-hash-check.json` ed `EBWebView\` (il motore web) stanno accanto
all'eseguibile. Su Linux e macOS vanno in `~/.local/share/simple-hash-check` e
`~/Library/Application Support/SimpleHashCheck`; con un file vuoto chiamato `portable` accanto al programma restano
accanto anche lì. Con il Flatpak stanno in
`~/.var/app/net.fribbynetwork.simplehashcheck/data/simple-hash-check`.

`finestra.json` ricorda com'era la finestra: misure, posizione e se era massimizzata. Cancellandolo, il programma si
riapre con le misure di partenza. Su Linux con Wayland la posizione la decide il sistema.

## Sistemi

Windows 10 e 11 (WebView2 fa già parte del sistema), macOS 11 o successivo, Linux con WebKitGTK 4.1 (Ubuntu 22.04 o
successiva e simili). Sviluppato e provato su Windows 10.

## Compilazione

Servono [Rust](https://rustup.rs) e Node.js; su Windows i Visual Studio Build Tools con il carico di lavoro C++, su Linux
i pacchetti di sviluppo di WebKitGTK (vedi `.github/workflows/build.yml`).

```bash
npm install
npm run build      # eseguibile portatile in src-tauri/target/release
npm run bundle     # installatori e pacchetti per il sistema in uso
cargo test --manifest-path src-tauri/Cargo.toml
```

Dopo aver modificato solo i file in `src/`, tocca `src-tauri/src/main.rs` perché vengano inclusi di nuovo.

## Licenza

© 2026 [fribbynetwork](https://www.fribbynetwork.net/). GPL-3.0-or-later: vedi [LICENSE](LICENSE). Le librerie Rust
usate (RustCrypto, BLAKE3, Tauri…) hanno ciascuna la propria licenza, soprattutto MIT e Apache-2.0.
