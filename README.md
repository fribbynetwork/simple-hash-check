# Simple Hash Check

**Simple Hash Check** is a free, open-source tool that checks downloaded files with SHA-256 and other hashes. Drop the
files into the window, paste the hash published by the site you downloaded them from, and a green or red box tells you
at once whether they match. It runs on Windows, macOS and Linux and, on Windows, it is a single portable executable.

*[Leggi in italiano](README.it.md)*

- **Hashes**: SHA-256, SHA-1 and MD5 are computed automatically; SHA-512, BLAKE3 and CRC32 are available with one
  click under each file. Which ones are computed automatically is chosen in Settings. The file is read only once and
  every hash has its own thread, so several hashes together cost about as much as the slowest one (a 2 GB file in a
  few seconds from an SSD), and a file of many GB never fills the memory.
- **Drag and drop**, **Choose files…** (Ctrl+O) or files passed at startup (Windows *Send to*, *Open with*, command
  line). Several files at once and whole folders (up to 2000 files).
- **Hash to compare**: paste the hash from daticloud.it, GitHub or any other site. The program recognizes the type from
  the length (8 CRC32, 32 MD5, 40 SHA-1, 64 SHA-256 or BLAKE3, 128 SHA-512), accepts upper or lower case, spaces and
  the forms `sha256:…` (GitHub), `SHA256 (file) = …` and `hash  file`. If the type is turned off in Settings, it is
  computed right then. **Green**: identical file. **Red**: the download went wrong, the file was modified or the hash
  belongs to another file.
- **Two files**: with exactly two files in the list, a box tells whether they are identical.
- **Hash lists**: drop a `SHA256SUMS`, `checksums.txt`, `B3SUMS` or `file.iso.sha256` and every file it lists, from the
  same folder, is checked: matches, different or missing. GNU (`hash  name`) and BSD (`SHA256 (name) = hash`) formats.
  The list cannot point outside its folder.
- **Copy** button next to every hash.
- **daticloud.it programs**: recognizes the original files of the programs published on daticloud.it (see below).
- Interface in **Italian, English, Spanish, French, German and Dutch**, light and dark theme.

## The daticloud.it check

daticloud.it publishes a plain text file, `https://www.daticloud.it/checksum/elenco.txt`, with the SHA-256 of the files
of its programs (CmdRack, Simple Robocopy, Simple Hash Check…), one per line, older versions included. The program
downloads the whole list, once per start, and compares on the computer: the site receives neither the names nor the
hashes of your files, only the request for the list, like any website. The result:

- **Original daticloud.it file** (green): same hash as a published file; program, version and file name are shown.
- **Different from the file published on daticloud.it** (red): same name as a published file but another hash, so it
  was modified or it is damaged.
- Otherwise a short note: the file is not one of those programs, and only the comparison with a pasted hash counts.

When the check is on, SHA-256 is always computed. It can be turned off in Settings: then the program connects to
nothing (apart from the update check, which has its own switch).

## Update check

Once a day, at startup, the program asks `https://www.daticloud.it/checklast/simple-hash-check` for the number of the
latest version: a small text file that contains only the number. No data is sent: the server sees the IP address and,
in the User-Agent, the program's name and version, as with any request to a website. If there is a newer version a
window offers **Download** (it opens the program's page on daticloud.it, an address written in the program and never
taken from the answer), **Later** or **Skip this version**. The check can be turned off in Settings, where there is
also **Check now**.

## Linux: AppImage, .deb or Flatpak

The Flatpak works on every distribution that has `flatpak` (Linux Mint already does) and can be installed in two ways.
In both cases the GNOME runtime comes from Flathub the first time.

- **From the daticloud.it repository**, signed: new versions arrive with the updates of your other programs or with
  `flatpak update`.

  ```bash
  flatpak install https://flatpak.daticloud.it/simple-hash-check.flatpakref
  ```

- **From the `.flatpak` file** on the releases page: open it with your software manager or with the command below. It
  does not update by itself: for a new version, download and open the new file.

  ```bash
  flatpak install ./SimpleHashCheck_0.1.0_x86_64.flatpak
  ```

The package can **read** your files but not change them: it needs this for dragged folders and for the files next to a
`SHA256SUMS`. It does not see the files in `/tmp` and in the system folders.

## Where the settings are

On Windows the program is always portable: `simple-hash-check.json` and `EBWebView\` (the web engine) are next to the
executable. On Linux and macOS they go to `~/.local/share/simple-hash-check` and
`~/Library/Application Support/SimpleHashCheck`; with an empty file named `portable` next to the program they stay next
to it there too. With the Flatpak they are in
`~/.var/app/net.fribbynetwork.simplehashcheck/data/simple-hash-check`.

`finestra.json` remembers the window: size, position and whether it was maximized. Delete it and the program opens with
its initial size again. On Linux with Wayland the system decides the position.

## Platforms

Windows 10 and 11 (WebView2 is already part of the system), macOS 11 or later, Linux with WebKitGTK 4.1 (Ubuntu 22.04
or later and similar). Developed and tested on Windows 10.

## Build

You need [Rust](https://rustup.rs) and Node.js; on Windows the Visual Studio Build Tools with the C++ workload, on Linux
the WebKitGTK development packages (see `.github/workflows/build.yml`).

```bash
npm install
npm run build      # portable executable in src-tauri/target/release
npm run bundle     # installers and packages for the current system
cargo test --manifest-path src-tauri/Cargo.toml
```

After editing only files under `src/`, touch `src-tauri/src/main.rs` so they are embedded again.

## License

© 2026 [fribbynetwork](https://www.fribbynetwork.net/). GPL-3.0-or-later: see [LICENSE](LICENSE). The Rust libraries
used (RustCrypto, BLAKE3, Tauri…) each have their own license, mostly MIT and Apache-2.0.
