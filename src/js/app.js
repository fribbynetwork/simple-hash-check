// SPDX-License-Identifier: GPL-3.0-or-later
// Simple Hash Check: impronte dei file, confronto con un'impronta incollata, fra due file,
// con gli elenchi SHA256SUMS e con i file dei programmi di daticloud.it.

const TAURI = window.__TAURI__;
const invoke = TAURI.core.invoke;
const listen = TAURI.event.listen;
const $ = (q) => document.querySelector(q);
const $$ = (q) => [...document.querySelectorAll(q)];

// La X in alto a destra fa come il pulsante indicato in data-come («Chiudi» o «Più tardi»)
document.addEventListener('click', (e) => {
  const x = e.target.closest('.x-chiudi');
  if (!x) return;
  const pulsante = document.getElementById(x.dataset.come);
  if (pulsante) pulsante.click(); else x.closest('dialog').close();
});

/** Gli algoritmi, nell'ordine in cui si mostrano */
const ALG = ['sha256', 'sha1', 'md5', 'sha512', 'blake3', 'crc32'];
const NOMI = { sha256: 'SHA-256', sha1: 'SHA-1', md5: 'MD5', sha512: 'SHA-512', blake3: 'BLAKE3', crc32: 'CRC32' };
/** Per il confronto fra due file: il più sicuro che hanno entrambi */
const PREFERITI = ['sha256', 'sha512', 'blake3', 'sha1', 'md5', 'crc32'];

const IMPOSTAZIONI = () => ({
  lingua: 'auto',
  tema: 'auto',
  algoritmi: { sha256: true, sha1: true, md5: true, sha512: false, blake3: false, crc32: false },
  daticloud: true,
  aggiornamenti: true,
  aggControllo: 0,
  aggSaltata: '',
});

let dati = { versione: 1, impostazioni: IMPOSTAZIONI() };
let sistema = {};
let timerSalva = null;
let contatore = 0;
const nuovoId = () => 'x' + (++contatore);

/** Le schede: file da controllare ed elenchi di impronte */
let schede = [];
/** I calcoli da fare, uno alla volta (il disco non va più veloce leggendo più file insieme) */
let coda = [];
let lavoro = null;
let troppi = false;

// ---------------------------------------------------------------- impostazioni

async function caricaImpostazioni() {
  try {
    const testo = await invoke('leggi_impostazioni');
    if (testo.trim()) {
      const d = JSON.parse(testo);
      const base = IMPOSTAZIONI();
      const imp = Object.assign(base, d.impostazioni || {});
      imp.algoritmi = Object.assign(IMPOSTAZIONI().algoritmi, (d.impostazioni || {}).algoritmi || {});
      dati = { versione: 1, impostazioni: imp };
    }
  } catch (e) { /* file nuovo o rovinato: impostazioni di partenza */ }
}

async function salvaSubito() {
  clearTimeout(timerSalva);
  timerSalva = null;
  try { await invoke('salva_impostazioni', { json: JSON.stringify(dati, null, 1) }); } catch (e) { mostraErrore(e); }
}

function salvaPresto() {
  clearTimeout(timerSalva);
  timerSalva = setTimeout(salvaSubito, 400);
}

/** Gli algoritmi da calcolare da soli per un file nuovo */
function algoritmiAutomatici() {
  const imp = dati.impostazioni;
  const a = ALG.filter((x) => imp.algoritmi[x]);
  if (imp.daticloud && !a.includes('sha256')) a.unshift('sha256');
  return a;
}

// ---------------------------------------------------------------- utilità

function esc(s) { return String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c])); }

function fmtByte(n) {
  if (!isFinite(n) || n < 0) n = 0;
  const u = lingua === 'fr' ? ['o', 'Ko', 'Mo', 'Go', 'To'] : ['B', 'KB', 'MB', 'GB', 'TB'];
  let i = 0;
  while (n >= 1024 && i < u.length - 1) { n /= 1024; i++; }
  const s = i === 0 ? String(Math.round(n)) : n.toFixed(n >= 100 ? 0 : 1);
  return (lingua === 'en' ? s : s.replace('.', ',')) + ' ' + u[i];
}

/** Un errore del programma («codice» o «codice|dettaglio») nella lingua scelta */
function errTesto(e) {
  const s = String(e);
  const [codice, ...resto] = s.split('|');
  if (codice === 'dc' || codice === 'agg') {
    return t('err.' + codice + '_' + (resto[0] || 'rete'), resto.slice(1).join('|'));
  }
  const k = 'err.' + codice;
  if (T.it[k]) return t(k, resto.join('|'));
  return t('err.generico', s);
}

function mostraErrore(e) {
  const d = $('#messaggio');
  $('#m-titolo').textContent = t('dlg.error');
  $('#m-testo').textContent = errTesto(e);
  $('#m-ok').onclick = () => d.close();
  if (!d.open) d.showModal();
}

const ICONA_OK = '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9.5"/><path d="M7.5 12.5l3 3 6-6.5"/></svg>';
const ICONA_KO = '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9.5"/><path d="M8.5 8.5l7 7M15.5 8.5l-7 7"/></svg>';
const ICONA_ATTESA = '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9.5"/><path d="M12 7v5l3 2"/></svg>';
const ICONA_MANCA = '<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9.5"/><path d="M12 7.5v5.5M12 16.5v.01"/></svg>';

// ---------------------------------------------------------------- tema e lingua

function applicaTema() {
  const tm = dati.impostazioni.tema;
  if (tm === 'light' || tm === 'dark') document.documentElement.dataset.tema = tm;
  else delete document.documentElement.dataset.tema;
}

function applicaLingua() {
  lingua = sceltaLingua(dati.impostazioni.lingua);
  traduciPagina();
  disegnaTutto();
}

// ---------------------------------------------------------------- impronta incollata

/**
 * L'impronta scritta nel campo: accetta spazi, maiuscole, «sha256:…» (GitHub), «SHA256 (file) = …»
 * e «impronta  nome». Restituisce null se il campo è vuoto, { valida: false } se non è un'impronta.
 */
function impronteIncollata() {
  let s = $('#incolla').value.trim();
  if (!s) return null;
  const bsd = s.match(/\)\s*=\s*([0-9a-f]+)\s*$/i);
  if (bsd) s = bsd[1];
  s = s.replace(/^(sha-?256|sha-?1|md5|sha-?512|blake3|b3|crc32)\s*[:=]\s*/i, '');
  // «impronta  nome-del-file»: conta la prima parte
  const parti = s.split(/\s+/);
  if (parti.length > 1 && /^[0-9a-f]{8,}$/i.test(parti[0]) && !/^[0-9a-f]+$/i.test(parti[1])) s = parti[0];
  s = s.replace(/[\s:-]/g, '').toLowerCase();
  if (!/^[0-9a-f]+$/.test(s)) return { valida: false };
  const candidati = { 8: ['crc32'], 32: ['md5'], 40: ['sha1'], 64: ['sha256', 'blake3'], 128: ['sha512'] }[s.length];
  if (!candidati) return { valida: false };
  return { valida: true, valore: s, candidati };
}

/** Il file corrisponde all'impronta incollata? 'ok', 'ko' (tutti i candidati calcolati), null (manca qualcosa) */
function confrontaScheda(s, inc) {
  for (const a of inc.candidati) if (s.impronte[a] === inc.valore) return { esito: 'ok', alg: a };
  if (inc.candidati.every((a) => s.impronte[a])) return { esito: 'ko', alg: inc.candidati[0] };
  return null;
}

/** Fa calcolare a una scheda l'algoritmo che manca per il confronto (una richiesta tua, incollando) */
function assicuraPerConfronto(s, inc) {
  if (s.stato === 'errore' || s.stato === 'fermato') return;
  // Con 64 caratteri prima SHA-256; BLAKE3 solo se SHA-256 non coincide
  const manca = inc.candidati.find((a) => !s.impronte[a]);
  if (!manca) return;
  if (manca === 'blake3' && !s.impronte.sha256) return;
  calcolaScheda(s, [manca]);
}

function valutaConfronto() {
  const box = $('#esito');
  const inc = impronteIncollata();
  disegnaEvidenze(inc);
  if (!inc) { box.hidden = true; return; }
  box.hidden = false;
  if (!inc.valida) { mostraEsito(box, 'neutro', t('cmp.invalid')); return; }
  const file = schede.filter((s) => s.tipo === 'file');
  if (!file.length) { mostraEsito(box, 'neutro', t('cmp.no_files')); return; }
  let attesa = false;
  const ko = [];
  for (const s of file) {
    const r = confrontaScheda(s, inc);
    if (r && r.esito === 'ok') {
      mostraEsito(box, 'ok', t('cmp.ok'), t('cmp.ok_d', s.nome, NOMI[r.alg]));
      return;
    }
    if (r) ko.push(s);
    else if (s.stato !== 'errore' && s.stato !== 'fermato') { attesa = true; assicuraPerConfronto(s, inc); }
  }
  if (attesa) { mostraEsito(box, 'neutro', t('cmp.waiting', inc.candidati.map((a) => NOMI[a]).join(' / '))); return; }
  if (!ko.length) { mostraEsito(box, 'neutro', t('cmp.no_files')); return; }
  const nome = inc.candidati.map((x) => NOMI[x]).join(' / ');
  if (ko.length === 1) mostraEsito(box, 'ko', t('cmp.ko'), t('cmp.ko_one', ko[0].nome, nome));
  else mostraEsito(box, 'ko', t('cmp.ko'), t('cmp.ko_many', ko.length, nome));
}

function mostraEsito(box, tipo, titolo, testo) {
  box.className = 'esito ' + tipo;
  const icona = tipo === 'ok' ? ICONA_OK : tipo === 'ko' ? ICONA_KO : '';
  box.innerHTML = icona + '<div>' + esc(titolo) + (testo ? '<small>' + esc(testo) + '</small>' : '') + '</div>';
}

/** Verde o rosso sulle righe delle impronte confrontate (di tutte le schede o di una sola) */
function disegnaEvidenze(inc, sola) {
  for (const s of sola ? [sola] : schede) {
    if (s.tipo !== 'file' || !s.el) continue;
    const r = inc && inc.valida ? confrontaScheda(s, inc) : null;
    s.el.classList.toggle('uguale-ok', !!r && r.esito === 'ok');
    s.el.classList.toggle('uguale-ko', !!r && r.esito === 'ko');
    s.el.querySelectorAll('.impronta').forEach((el) => {
      const a = el.dataset.alg;
      el.classList.remove('ok', 'ko');
      if (!r) return;
      if (r.esito === 'ok' && a === r.alg) el.classList.add('ok');
      if (r.esito === 'ko' && inc.candidati.includes(a)) el.classList.add('ko');
    });
  }
}

/** Con due file, se sono uguali */
function valutaDue() {
  const box = $('#esito-due');
  const file = schede.filter((s) => s.tipo === 'file');
  if (file.length !== 2 || file.some((s) => s.stato !== 'fatto')) { box.hidden = true; return; }
  const [a, b] = file;
  box.hidden = false;
  if (a.byte !== b.byte) { mostraEsito(box, 'ko', t('two.ko'), t('two.ko_size', fmtByte(a.byte), fmtByte(b.byte))); return; }
  const alg = PREFERITI.find((x) => a.impronte[x] && b.impronte[x]);
  if (!alg) { box.hidden = true; return; }
  if (a.impronte[alg] === b.impronte[alg]) mostraEsito(box, 'ok', t('two.ok'), t('two.ok_d', NOMI[alg]));
  else mostraEsito(box, 'ko', t('two.ko'), t('two.ko_d', NOMI[alg]));
}

// ---------------------------------------------------------------- coda dei calcoli

function accoda(lavoroNuovo) {
  coda.push(lavoroNuovo);
  prossimo();
}

async function prossimo() {
  if (lavoro || !coda.length) return;
  lavoro = coda.shift();
  const l = lavoro;
  l.inizio();
  try {
    const r = await invoke('calcola', { id: l.id, percorso: l.percorso, algoritmi: l.algoritmi });
    l.fine(r);
  } catch (e) {
    l.errore(e);
  }
  lavoro = null;
  prossimo();
}

listen('avanzamento', (ev) => {
  const p = ev.payload;
  if (lavoro && lavoro.id === p.id) lavoro.avanzamento(p.letti, p.totale);
});

/** Toglie dalla coda i calcoli di una scheda (come fermati) e ferma quello in corso */
function fermaScheda(s) {
  const tolti = coda.filter((l) => l.scheda === s);
  coda = coda.filter((l) => l.scheda !== s);
  tolti.forEach((l) => l.errore('annullato'));
  if (lavoro && lavoro.scheda === s) invoke('ferma', { id: lavoro.id }).catch(() => {});
}

// ---------------------------------------------------------------- schede dei file

/** Calcola su una scheda file gli algoritmi chiesti che non ha ancora (né in attesa) */
function calcolaScheda(s, algoritmi) {
  const nuovi = algoritmi.filter((a) => !s.impronte[a] && !s.inAttesa.has(a));
  if (!nuovi.length) return;
  nuovi.forEach((a) => s.inAttesa.add(a));
  if (s.stato !== 'calcolo') s.stato = 'attesa';
  s.errore = '';
  const id = nuovoId();
  accoda({
    id, scheda: s, percorso: s.percorso, algoritmi: nuovi,
    inizio: () => { s.stato = 'calcolo'; s.letti = 0; aggiornaAvanzamento(s); },
    avanzamento: (letti, totale) => { s.letti = letti; s.byte = totale; aggiornaAvanzamento(s); },
    fine: (r) => {
      nuovi.forEach((a) => s.inAttesa.delete(a));
      Object.assign(s.impronte, r.impronte);
      s.byte = r.byte;
      s.stato = s.inAttesa.size ? 'attesa' : 'fatto';
      if (r.impronte.sha256) controllaDaticloud(s);
      dopoCambio(s);
    },
    errore: (e) => {
      nuovi.forEach((a) => s.inAttesa.delete(a));
      if (String(e) === 'annullato') { s.stato = 'fermato'; } else { s.stato = 'errore'; s.errore = errTesto(e); }
      dopoCambio(s);
    },
  });
  disegnaScheda(s);
}

function dopoCambio(s) {
  if (!schede.includes(s)) return;
  disegnaScheda(s);
  valutaConfronto();
  valutaDue();
}

async function controllaDaticloud(s) {
  if (!dati.impostazioni.daticloud || !s.impronte.sha256) { s.dc = null; return; }
  s.dc = { stato: 'controllo' };
  disegnaScheda(s);
  try {
    const r = await invoke('daticloud_cerca', { sha256: s.impronte.sha256, nome: s.nome });
    s.dc = { stato: r.esito, ...r };
  } catch (e) {
    s.dc = { stato: 'errore', errore: errTesto(e) };
  }
  if (!dati.impostazioni.daticloud) s.dc = null;
  if (schede.includes(s)) disegnaScheda(s);
}

function aggiornaAvanzamento(s) {
  if (!s.el) return;
  const barra = s.el.querySelector('.barra');
  const stato = s.el.querySelector('.s-stato');
  if (!barra || !stato) { disegnaScheda(s); return; }
  barra.hidden = s.stato !== 'calcolo';
  const pct = s.byte ? Math.min(100, Math.floor((s.letti / s.byte) * 100)) : 0;
  barra.firstElementChild.style.width = pct + '%';
  if (s.stato === 'calcolo') stato.textContent = t('card.reading', pct, fmtByte(s.letti), fmtByte(s.byte));
}

function htmlScheda(s) {
  const cartella = s.percorso.slice(0, Math.max(0, s.percorso.length - s.nome.length)).replace(/[\\/]$/, '');
  let h = `<div class="s-testa"><div class="s-nomi"><div class="s-nome">${esc(s.nome)}</div>`
    + `<div class="s-dove">${esc(fmtByte(s.byte))} · ${esc(cartella)}</div></div>`;
  if (s.stato === 'calcolo' || s.stato === 'attesa') h += `<button class="piccolo" data-azione="ferma">${esc(t('card.stop'))}</button>`;
  h += `<button class="s-togli" data-azione="togli" title="${esc(t('card.remove'))}" aria-label="${esc(t('card.remove'))}">×</button></div>`;
  h += `<div class="barra"${s.stato === 'calcolo' ? '' : ' hidden'}><div></div></div>`;
  let stato = '';
  if (s.stato === 'attesa') stato = t('card.queued');
  if (s.stato === 'fermato') stato = t('card.stopped');
  if (s.stato === 'errore') stato = s.errore;
  h += `<div class="s-stato${s.stato === 'errore' ? ' errore' : ''}">${esc(stato)}</div>`;
  const fatti = ALG.filter((a) => s.impronte[a]);
  if (fatti.length) {
    h += '<div class="impronte">' + fatti.map((a) => `<span class="alg">${NOMI[a]}</span>`
      + `<span class="impronta" data-alg="${a}">${esc(s.impronte[a])}</span>`
      + `<button class="piccolo" data-azione="copia" data-alg="${a}">${esc(t('card.copy'))}</button>`).join('') + '</div>';
  }
  const altri = ALG.filter((a) => !s.impronte[a] && !s.inAttesa.has(a));
  if (altri.length && s.stato !== 'errore') {
    h += `<div class="altri"><span class="nota">${esc(t('card.more'))}</span>`
      + altri.map((a) => `<button class="piccolo" data-azione="calcola" data-alg="${a}">${NOMI[a]}</button>`).join('') + '</div>';
  }
  if (s.dc) h += htmlDaticloud(s.dc);
  return h;
}

function htmlDaticloud(dc) {
  if (dc.stato === 'controllo') return `<div class="pastiglia neutro">${ICONA_ATTESA}<span>${esc(t('dc.checking'))}</span></div>`;
  if (dc.stato === 'originale') {
    return `<div class="pastiglia ok">${ICONA_OK}<span>${esc(t('dc.ok'))}<br><small>${esc(t('dc.ok_d', dc.titolo || dc.programma, dc.versione, dc.file))}</small></span></div>`;
  }
  if (dc.stato === 'diverso') {
    return `<div class="pastiglia ko">${ICONA_KO}<span>${esc(t('dc.ko'))}<br><small>${esc(t('dc.ko_d', dc.file, dc.titolo || dc.programma, dc.versione))}</small></span></div>`;
  }
  if (dc.stato === 'errore') return `<div class="pastiglia neutro">${ICONA_MANCA}<span>${esc(t('dc.err', dc.errore))}</span></div>`;
  return `<div class="pastiglia neutro"><span>${esc(t('dc.none'))}</span></div>`;
}

// ---------------------------------------------------------------- schede degli elenchi (SHA256SUMS)

function calcolaVoce(s, v) {
  if (!v.esiste) { v.stato = 'manca'; return; }
  v.stato = 'attesa';
  accoda({
    id: nuovoId(), scheda: s, percorso: v.percorso, algoritmi: [v.algoritmo],
    inizio: () => { v.stato = 'calcolo'; v.pct = 0; disegnaScheda(s); },
    avanzamento: (letti, totale) => {
      v.pct = totale ? Math.floor((letti / totale) * 100) : 0;
      const el = s.el && s.el.querySelector(`[data-voce="${v.indice}"] .v-stato`);
      if (el) el.textContent = t('v.reading', v.pct);
    },
    fine: (r) => { v.calcolata = r.impronte[v.algoritmo]; v.stato = v.calcolata === v.impronta ? 'ok' : 'ko'; if (schede.includes(s)) disegnaScheda(s); },
    errore: (e) => { v.stato = String(e) === 'annullato' ? 'fermato' : 'errore'; v.errore = errTesto(e); if (schede.includes(s)) disegnaScheda(s); },
  });
}

function htmlElenco(s) {
  const n = { ok: 0, ko: 0, manca: 0 };
  s.voci.forEach((v) => { if (n[v.stato] !== undefined) n[v.stato]++; });
  const finito = s.voci.every((v) => ['ok', 'ko', 'manca', 'errore', 'fermato'].includes(v.stato));
  let h = `<div class="s-testa"><div class="s-nomi"><div class="s-nome">${esc(s.nome)}</div>`
    + `<div class="s-dove">${esc(t('list.title', s.voci.length))}</div></div>`;
  h += `<button class="s-togli" data-azione="togli" title="${esc(t('card.remove'))}" aria-label="${esc(t('card.remove'))}">×</button></div>`;
  if (finito && n.ok === s.voci.length) {
    h += `<div class="pastiglia ok">${ICONA_OK}<span>${esc(t('list.all_ok', n.ok))}</span></div>`;
  } else {
    h += `<div class="riassunto">${esc(t('list.summary', n.ok, n.ko, n.manca))}</div>`;
  }
  h += '<div class="voci">' + s.voci.map((v) => {
    const icona = { ok: ICONA_OK, ko: ICONA_KO, manca: ICONA_MANCA, errore: ICONA_MANCA }[v.stato] || ICONA_ATTESA;
    const testo = {
      ok: t('v.ok'), ko: t('v.ko'), manca: t('v.missing'), attesa: t('v.wait'),
      calcolo: t('v.reading', v.pct || 0), errore: v.errore || t('v.error'), fermato: t('card.stopped'),
    }[v.stato] || '';
    return `<div class="voce ${v.stato}" data-voce="${v.indice}">${icona}<span class="v-nome">${esc(v.nome)} <small>${NOMI[v.algoritmo]}</small></span><span class="v-stato">${esc(testo)}</span></div>`;
  }).join('') + '</div>';
  return h;
}

// ---------------------------------------------------------------- disegno

function disegnaScheda(s) {
  if (!s.el) return;
  s.el.innerHTML = s.tipo === 'elenco' ? htmlElenco(s) : htmlScheda(s);
  if (s.tipo === 'file') {
    aggiornaAvanzamento(s);
    disegnaEvidenze(impronteIncollata(), s);
  }
}

function disegnaTutto() {
  const box = $('#schede');
  box.textContent = '';
  for (const s of schede) {
    s.el = document.createElement('div');
    s.el.className = 'scheda';
    s.el.dataset.id = s.id;
    box.appendChild(s.el);
    disegnaScheda(s);
  }
  aggiornaPiede();
  valutaConfronto();
  valutaDue();
}

function aggiornaPiede() {
  $('#vuoto').hidden = schede.length > 0;
  $('#b-svuota').disabled = schede.length === 0;
  const n = schede.reduce((tot, s) => tot + (s.tipo === 'elenco' ? s.voci.length : 1), 0);
  $('#conteggio').textContent = schede.length ? t('foot.count', n) + (troppi ? ' · ' + t('foot.too_many') : '') : '';
}

// ---------------------------------------------------------------- aggiunta dei file

async function aggiungi(percorsi) {
  if (!percorsi || !percorsi.length) return;
  let r;
  try { r = await invoke('esamina', { percorsi }); } catch (e) { mostraErrore(e); return; }
  troppi = troppi || r.troppi;
  const auto = algoritmiAutomatici();
  const inc = impronteIncollata();
  const box = $('#schede');
  for (const f of r.file) {
    // Lo stesso file già in elenco non si ripete
    if (schede.some((s) => s.percorso === f.percorso)) continue;
    let s;
    if (f.elenco) {
      s = { id: nuovoId(), tipo: 'elenco', percorso: f.percorso, nome: f.nome, voci: f.elenco.map((v, i) => ({ ...v, indice: i, stato: 'attesa' })) };
    } else {
      s = { id: nuovoId(), tipo: 'file', percorso: f.percorso, nome: f.nome, byte: f.byte, impronte: {}, inAttesa: new Set(), stato: 'attesa', letti: 0, errore: '', dc: null };
    }
    schede.push(s);
    s.el = document.createElement('div');
    s.el.className = 'scheda';
    s.el.dataset.id = s.id;
    box.appendChild(s.el);
    if (s.tipo === 'elenco') {
      s.voci.forEach((v) => calcolaVoce(s, v));
      disegnaScheda(s);
    } else {
      const algoritmi = auto.slice();
      if (inc && inc.valida && !algoritmi.includes(inc.candidati[0])) algoritmi.push(inc.candidati[0]);
      if (algoritmi.length) calcolaScheda(s, algoritmi);
      else { s.stato = 'fatto'; disegnaScheda(s); }
    }
  }
  aggiornaPiede();
  valutaConfronto();
  valutaDue();
}

function togli(s) {
  fermaScheda(s);
  schede = schede.filter((x) => x !== s);
  if (s.el) s.el.remove();
  if (!schede.length) troppi = false;
  aggiornaPiede();
  valutaConfronto();
  valutaDue();
}

function svuota() {
  schede.forEach(fermaScheda);
  schede = [];
  troppi = false;
  disegnaTutto();
}

// ---------------------------------------------------------------- comandi dell'interfaccia

function collega() {
  $('#b-scegli').onclick = async () => {
    try { aggiungi(await invoke('scegli_file')); } catch (e) { mostraErrore(e); }
  };
  $('#b-svuota').onclick = svuota;
  $('#incolla').addEventListener('input', valutaConfronto);
  $('#b-incolla').onclick = async () => {
    try {
      $('#incolla').value = (await invoke('leggi_appunti')).trim();
      valutaConfronto();
    } catch (e) {
      $('#incolla').focus();
    }
  };
  $('#b-pulisci').onclick = () => { $('#incolla').value = ''; valutaConfronto(); $('#incolla').focus(); };

  $('#schede').addEventListener('click', async (ev) => {
    const b = ev.target.closest('[data-azione]');
    if (!b) return;
    const s = schede.find((x) => x.id === b.closest('.scheda').dataset.id);
    if (!s) return;
    const azione = b.dataset.azione;
    if (azione === 'togli') togli(s);
    else if (azione === 'ferma') fermaScheda(s);
    else if (azione === 'calcola') calcolaScheda(s, [b.dataset.alg]);
    else if (azione === 'copia') {
      try {
        await invoke('scrivi_appunti', { testo: s.impronte[b.dataset.alg] });
        b.textContent = t('card.copied');
        setTimeout(() => { b.textContent = t('card.copy'); }, 1200);
      } catch (e) { mostraErrore(e); }
    }
  });

  // Trascinamento dei file nella finestra (i percorsi arrivano dal sistema, non dalla pagina)
  TAURI.webview.getCurrentWebview().onDragDropEvent((ev) => {
    const p = ev.payload;
    if (p.type === 'enter' || p.type === 'over') $('#trascina').hidden = false;
    else if (p.type === 'leave') $('#trascina').hidden = true;
    else if (p.type === 'drop') { $('#trascina').hidden = true; aggiungi(p.paths); }
  });

  document.addEventListener('keydown', (ev) => {
    if ((ev.ctrlKey || ev.metaKey) && ev.key.toLowerCase() === 'o') { ev.preventDefault(); $('#b-scegli').click(); }
  });

  // Link delle Informazioni: al Rust va solo il nome dell'indirizzo, gli indirizzi sono scritti lì
  document.addEventListener('click', (ev) => {
    const a = ev.target.closest('[data-sito]');
    if (!a) return;
    ev.preventDefault();
    invoke('apri_sito', { chiave: a.dataset.sito, lingua }).catch(() => {});
  });

  collegaImpostazioni();
}

function collegaImpostazioni() {
  const box = $('#i-algoritmi');
  box.innerHTML = ALG.map((a) => `<label><input type="checkbox" data-alg="${a}"> ${NOMI[a]}</label>`).join('');
  $('#b-impostazioni').onclick = () => {
    const imp = dati.impostazioni;
    $('#i-lingua').value = imp.lingua;
    $('#i-tema').value = imp.tema;
    box.querySelectorAll('input').forEach((c) => { c.checked = !!imp.algoritmi[c.dataset.alg]; });
    $('#i-dc').checked = imp.daticloud !== false;
    $('#i-agg').checked = imp.aggiornamenti !== false;
    $('#i-agg-esito').textContent = '';
    $$('.versione-programma').forEach((e) => { e.textContent = sistema.versione || ''; });
    $('#i-cartella').textContent = sistema.cartella || '';
    $('#impostazioni').showModal();
  };
  $('#i-chiudi').onclick = () => $('#impostazioni').close();
  $('#i-lingua').onchange = () => { dati.impostazioni.lingua = $('#i-lingua').value; applicaLingua(); salvaPresto(); };
  $('#i-tema').onchange = () => { dati.impostazioni.tema = $('#i-tema').value; applicaTema(); salvaPresto(); };
  box.addEventListener('change', (ev) => {
    const c = ev.target.closest('input');
    if (!c) return;
    dati.impostazioni.algoritmi[c.dataset.alg] = c.checked;
    salvaPresto();
  });
  $('#i-dc').onchange = () => {
    dati.impostazioni.daticloud = $('#i-dc').checked;
    salvaPresto();
    // Spento: spariscono gli esiti; acceso: si controllano i file che hanno già lo SHA-256
    for (const s of schede) {
      if (s.tipo !== 'file') continue;
      if (dati.impostazioni.daticloud) { if (s.impronte.sha256) controllaDaticloud(s); }
      else { s.dc = null; disegnaScheda(s); }
    }
  };
  $('#i-agg').onchange = () => { dati.impostazioni.aggiornamenti = $('#i-agg').checked; salvaPresto(); };
  $('#i-agg-ora').onclick = () => controllaAggiornamenti(true);
}

// ---------------------------------------------------------------- aggiornamenti

const GIORNO_MS = 24 * 3600 * 1000;

/**
 * Chiede a daticloud.it il numero dell'ultima versione. Da solo: all'avvio, se acceso e se l'ultimo
 * controllo riuscito ha più di un giorno; la versione «saltata» non si ripropone. Con «Controlla ora»
 * sempre, con l'esito scritto nelle impostazioni.
 */
async function controllaAggiornamenti(manuale) {
  const imp = dati.impostazioni;
  if (!manuale && (imp.aggiornamenti === false || Date.now() - (Number(imp.aggControllo) || 0) < GIORNO_MS)) return;
  const esito = $('#i-agg-esito');
  if (manuale) { esito.textContent = t('upd.checking'); $('#i-agg-ora').disabled = true; }
  let r;
  try {
    r = await invoke('aggiornamento_controlla');
  } catch (e) {
    if (manuale) esito.textContent = errTesto(e);
    return;
  } finally {
    $('#i-agg-ora').disabled = false;
  }
  imp.aggControllo = Date.now();
  salvaPresto();
  if (manuale) esito.textContent = r.nuova ? t('upd.available', r.ultima) : t('upd.latest', r.attuale);
  if (r.nuova && (manuale || imp.aggSaltata !== r.ultima)) mostraAggiornamento(r);
}

function mostraAggiornamento(r) {
  const d = $('#aggiorna');
  if (d.open) return;
  $('#agg-testo').textContent = t(sistema.flatpak ? 'upd.text_flatpak' : 'upd.text', r.ultima, r.attuale);
  $('#agg-scarica').onclick = () => {
    d.close();
    invoke('apri_sito', { chiave: 'pagina', lingua }).catch(mostraErrore);
  };
  $('#agg-dopo').onclick = () => d.close();
  $('#agg-salta').onclick = () => {
    dati.impostazioni.aggSaltata = r.ultima;
    salvaPresto();
    d.close();
  };
  d.showModal();
}

// ---------------------------------------------------------------- avvio

async function avvia() {
  await caricaImpostazioni();
  applicaTema();
  try { sistema = await invoke('sistema'); } catch (e) { sistema = {}; }
  applicaLingua();
  collega();
  if (sistema.avvio && sistema.avvio.length) aggiungi(sistema.avvio);
  setTimeout(() => controllaAggiornamenti(false), 3000);
}

avvia();
