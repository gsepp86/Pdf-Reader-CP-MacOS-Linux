// PDF Reader CP 3.18.4 - Programma opensource progettato da Peppe CP con l'aiuto della IA.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui::{self, Button, Color32, RichText, Vec2};
use pdfium_render::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf, time::{Duration, Instant}};
use std::io::{BufRead as _, BufReader, Write as _};
use std::sync::atomic::{AtomicBool, Ordering};
mod pdfprotect; // spunta «Proteggi con password» al salvataggio PDF (AES-256)
mod lang; // lingua dell'interfaccia (italiano / inglese), scelta in Impostazioni
mod pdfsave; // salva in PDF i fogli composti per la stampa
use lang::{t, Lang};
#[cfg(target_os = "macos")]
mod mac_open; // PDF aperti dal Finder (Apple Event), vedi il modulo
#[cfg(target_os = "macos")]
mod mac_menu; // menu dell'applicazione (accanto alla mela) in italiano

const ACCENT: Color32 = Color32::from_rgb(198, 47, 47);
const BAR: Color32 = Color32::from_rgb(229, 231, 235);
const BAR_LIT: Color32 = Color32::from_rgb(252, 240, 214); // barra "illuminata" per 2 s dopo un clic
const A4: (f32, f32) = (595.0, 842.0); // punti (1/72")
const ICON: &[u8] = include_bytes!("../assets/icon.png");
const DONATE_URL: &str = "https://paypal.me/PeppeCP";
const GITHUB_URL: &str = "https://github.com/gsepp86/Pdf-Reader-CP";
const NUPS: [u32; 6] = [1, 2, 4, 6, 9, 16]; // pagine per foglio
// nome della libreria PDFium attesa accanto all'eseguibile (usato nel messaggio d'errore)
#[cfg(windows)]
const PDFIUM_LIB: &str = "pdfium.dll";
#[cfg(target_os = "macos")]
const PDFIUM_LIB: &str = "libpdfium.dylib";
#[cfg(all(unix, not(target_os = "macos")))]
const PDFIUM_LIB: &str = "libpdfium.so";

// ---------- impostazioni di stampa (salvate: servono a "Stampa subito") ----------
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
enum PageSel {
    All,
    Current,
    Custom,
    /// Tutte le pagine tranne quelle indicate (es. "3-4": stampa tutto fuorche' le pagine 3 e 4).
    Except,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
enum ScaleMode { Fit, Actual, Custom }

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
enum ColorMode {
    Color, // colori come nel PDF
    Auto,  // decide la stampante / il driver (nessuna conversione)
    /// Bianco e nero: in pratica una stampa in scala di grigi (molti driver non offrono
    /// la voce "scala di grigi", quindi la conversione la fa il programma).
    #[serde(alias = "Bw")] // impostazioni salvate dalle versioni precedenti
    Gray,
}

/// Fronte/retro (duplex) scelto nella finestra di stampa: le opzioni della coda
/// CUPS lo chiamano `sides` (stampanti IPP Everywhere) oppure `Duplex` (driver PPD).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Default)]
#[cfg_attr(windows, allow(dead_code))] // su Windows il fronte/retro sta nel DEVMODE del driver
enum Duplex {
    #[default]
    Queue, // come e' impostata la stampante: il programma non cambia nulla
    Off,   // solo fronte
    Long,  // rilegatura sul lato lungo: verticale, come un libro
    Short, // rilegatura sul lato corto: orizzontale, come un calendario
}

/// Impostazioni di stampa all'avvio: ultime usate oppure quelle scelte dall'utente.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq)]
enum StartMode { Last, Mine }

/// "Le mie impostazioni predefinite" di stampa (stampante, copie, colore e funzioni del driver, es. fronte/retro).
#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
struct PrintPrefs { printer: String, copies: u32, color: ColorMode, bright: i32, contrast: i32, satur: i32, invert: bool, drv_printer: String, drv_mode: String, duplex: Duplex }
impl Default for PrintPrefs {
    fn default() -> Self { Self { printer: String::new(), copies: 1, color: ColorMode::Color, bright: 0, contrast: 0, satur: 0, invert: false, drv_printer: String::new(), drv_mode: String::new(), duplex: Duplex::Queue } }
}
impl PrintPrefs {
    fn from_settings(st: &Settings) -> Self {
        Self { printer: st.printer.clone(), copies: st.copies, color: st.color, bright: st.bright, contrast: st.contrast, satur: st.satur, invert: st.invert, drv_printer: st.drv_printer.clone(), drv_mode: st.drv_mode.clone(), duplex: st.duplex }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
struct Settings { lang: Lang, printer: String, copies: u32, collate: bool, sel: PageSel, custom: String, except: String, scale: ScaleMode, pct: u32, shift_x: f32, shift_y: f32, rotate: bool, center: bool, nup: u32, border: bool, color: ColorMode, bright: i32, contrast: i32, satur: i32, invert: bool, drv_printer: String, drv_mode: String, duplex: Duplex, background: bool, start_max: bool, start_pan: bool, fit_page: bool, ask_copies: bool, quick_ask: bool, start_mode: StartMode, reset_std: bool, use_driver_defaults: bool, pdf_text: bool, poster: bool, poster_cols: u32, poster_rows: u32, poster_ov: f32, mine: PrintPrefs, tabs_pin: bool, thumbs: bool, facing: bool }
impl Default for Settings {
    fn default() -> Self {
        Self { lang: Lang::It, printer: String::new(), copies: 1, collate: true, sel: PageSel::All, custom: "1-".into(), except: String::new(), scale: ScaleMode::Actual, pct: 100, shift_x: 0.0, shift_y: 0.0, rotate: true, center: true, nup: 1, border: true, color: ColorMode::Color, bright: 0, contrast: 0, satur: 0, invert: false, drv_printer: String::new(), drv_mode: String::new(), duplex: Duplex::Queue, background: false, start_max: true, start_pan: false, fit_page: false, ask_copies: true, quick_ask: true, start_mode: StartMode::Last, reset_std: true, use_driver_defaults: true, pdf_text: true, poster: false, poster_cols: 2, poster_rows: 2, poster_ov: 5.0, mine: PrintPrefs::default(), tabs_pin: false, thumbs: false, facing: false }
    }
}
impl Settings {
    /// Politica di avvio per la stampa: ultime impostazioni o "le mie predefinite"; poi ripristino della stampa standard
    /// (1 su 1, tutte le pagine, scala adatta) e delle impostazioni predefinite del driver (es. fronte/retro).
    fn apply_startup(&mut self, printers: &[String]) {
        if self.start_mode == StartMode::Mine {
            let m = self.mine.clone();
            if !m.printer.is_empty() && printers.contains(&m.printer) { self.printer = m.printer; }
            self.copies = m.copies.max(1);
            self.color = m.color;
            self.bright = m.bright;
            self.contrast = m.contrast;
            self.satur = m.satur;
            self.invert = m.invert;
            self.drv_printer = m.drv_printer;
            self.drv_mode = m.drv_mode;
            self.duplex = m.duplex;
        } else {
            if self.reset_std { self.copies = 1; }
            if self.use_driver_defaults { self.drv_printer.clear(); self.drv_mode.clear(); } // si usano le impostazioni predefinite del driver
        }
        if self.reset_std {
            self.nup = 1; self.sel = PageSel::All; self.custom = "1-".into(); self.except.clear();
            // «Dimensioni reali (100%)»: la stampa non deve alterare la formattazione delle pagine
            self.scale = ScaleMode::Actual; self.pct = 100; self.collate = true;
            self.shift_x = 0.0; self.shift_y = 0.0;
            // il fronte/retro segue la stampante: lo allinea sync_duplex_from_printer()
        }
    }

    /// Griglia della stampa poster (colonne x righe di fogli in cui si divide la pagina).
    fn poster_grid(&self) -> (usize, usize) {
        (self.poster_cols.clamp(1, 6) as usize, self.poster_rows.clamp(1, 6) as usize)
    }

    /// Fogli in cui viene divisa ogni pagina (1 se la stampa poster e' spenta).
    fn poster_tiles(&self) -> usize {
        if self.poster { let (c, r) = self.poster_grid(); c * r } else { 1 }
    }

    fn path() -> Option<PathBuf> { dirs::config_dir().map(|d| d.join("PDFReaderCP").join("settings.json")) }
    fn load() -> Self {
        Self::path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    fn save(&self) {
        if let Some(p) = Self::path() {
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            let _ = std::fs::write(p, serde_json::to_string_pretty(self).unwrap());
        }
    }
}

fn pages_for(st: &Settings, cur: usize, n: usize) -> Vec<usize> {
    match st.sel {
        PageSel::All => (0..n).collect(),
        PageSel::Current => vec![cur],
        PageSel::Custom => pages_in_spec(&st.custom, n),
        PageSel::Except => {
            // tutte le pagine tranne quelle indicate: "3-4" esclude la 3 e la 4
            let mut skip = vec![false; n];
            for p in pages_in_spec(&st.except, n) { if p < n { skip[p] = true; } }
            (0..n).filter(|p| !skip[*p]).collect()
        }
    }
}

/// Pagine indicate da un testo tipo "1-3, 5": indici da 0.
/// Valgono anche "1,1" (pagina 1 due volte) e "2x3" (pagina 2 tre volte).
fn pages_in_spec(spec: &str, n: usize) -> Vec<usize> {
    let mut v = vec![];
    for part in spec.split(',') {
        let part = part.trim().to_lowercase();
        let (spec, rep) = match part.split_once('x') {
            Some((a, k)) => (a.trim().to_string(), k.trim().parse::<usize>().unwrap_or(1).clamp(1, 99)),
            None => (part.clone(), 1),
        };
        let (a, b) = match spec.split_once('-') {
            Some((a, b)) => (a.trim().parse::<usize>().unwrap_or(1), if b.trim().is_empty() { n } else { b.trim().parse::<usize>().unwrap_or(n) }),
            None => { let x = spec.trim().parse::<usize>().unwrap_or(0); (x, x) }
        };
        for p in a.max(1)..=b.min(n) { for _ in 0..rep { v.push(p - 1); } }
    }
    v
}

/// Fogli prodotti da `pages` pagine, senza contare le copie.
fn sheet_count(st: &Settings, pages: usize) -> usize {
    let nup = st.nup.max(1) as usize;
    ((pages + nup - 1) / nup) * st.poster_tiles()
}

/// Pagine di un file secondo il testo della sezione «Pagine da unire tra schede»
/// della finestra Stampa (vuoto = nessuna pagina, come nelle altre varianti).
fn spec_pages(spec: &str, n: usize, cur: usize) -> Vec<usize> {
    if spec.trim().is_empty() { return Vec::new(); }
    let mut st = Settings::default();
    st.sel = PageSel::Custom;
    st.custom = spec.to_string();
    pages_for(&st, cur, n)
}

fn short(s: &str, n: usize) -> String {
    if s.chars().count() > n { format!("{}…", s.chars().take(n - 1).collect::<String>()) } else { s.to_string() }
}

// ---------- rendering ----------
fn rot90(w: usize, h: usize, d: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut o = vec![0u8; d.len()];
    for y in 0..h { for x in 0..w {
        let (s, t) = ((y * w + x) * 4, (x * h + (h - 1 - y)) * 4);
        o[t..t + 4].copy_from_slice(&d[s..s + 4]);
    } }
    (h, w, o)
}


/// Rotazione inversa di `rot90` (per mostrare dritto il foglio composto orizzontale).
fn rot90_inv(w: usize, h: usize, d: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut o = vec![0u8; d.len()];
    for y in 0..h { for x in 0..w {
        let (s, t) = ((y * w + x) * 4, ((w - 1 - x) * h + y) * 4);
        o[t..t + 4].copy_from_slice(&d[s..s + 4]);
    } }
    (h, w, o)
}

/// true se il foglio composto e' orizzontale (stessa regola di `compose`):
/// 2/6 su 1 con pagine verticali, pagina orizzontale 1 su 1/poster, 4/9/16 su 1
/// con pagine orizzontali. Con «Ruota» spento il foglio resta verticale.
fn sheet_landscape(page: (f32, f32), nup: usize, poster: bool, rotate: bool) -> bool {
    let n = if poster { 1 } else { nup.max(1) };
    let land = page.0 > page.1;
    let pg = match n { 2 => (1, 2), 4 => (2, 2), 6 => (2, 3), 9 => (3, 3), 16 => (4, 4), _ => (1, 1) };
    rotate && if n == 1 { land } else if pg.0 != pg.1 { !land } else { land }
}

/// Come mostrare l'anteprima (correzione Jos 24 dic 19:00): (orizzontale?,
/// rotazione da applicare all'immagine di `compose`: +1 = 90° orario,
/// -1 = 90° antiorario, 0 = nessuna).
/// - Foglio composto orizzontale: anteprima orizzontale e dritta (pagine
///   affiancate leggibili); se la carta fisica e' verticale `compose` ha
///   ruotato il foglio per la stampante e qui si ruota indietro. La stampa
///   non cambia: sul foglio fisico le pagine escono affiancate e dritte
///   girando il foglio in orizzontale, come ci si aspetta.
/// - Carta orizzontale (driver): anteprima orizzontale come la carta.
/// - Solo fronte/retro orizzontale (lato corto): anteprima ruotata come prima.
/// - Altrimenti verticale, come prima.
fn preview_transform(sheet_land: bool, paper: (f32, f32), duplex_h: bool) -> (bool, i8) {
    let paper_land = paper.0 > paper.1;
    if sheet_land {
        (true, if paper_land { 0 } else { -1 })
    } else if paper_land {
        (true, 0)
    } else if duplex_h {
        (true, 1)
    } else {
        (false, 0)
    }
}

/// true se trascinando l'anteprima gli assi X/Y dello spostamento vanno
/// scambiati: succede quando l'anteprima mostra il foglio ruotato di 90°
/// in senso orario rispetto alle coordinate logiche del foglio composto.
/// Con l'anteprima orizzontale dritta (2 su 1) il trascinamento e' diretto:
/// destra = X positivo, basso = Y positivo, come si vede.
fn preview_drag_swapped(sheet_land: bool, paper: (f32, f32), duplex_h: bool) -> bool {
    match preview_transform(sheet_land, paper, duplex_h).1 {
        1 => true,
        -1 => false,
        _ => !sheet_land && paper.0 > paper.1,
    }
}

/// true se i byte grezzi restituiti da PDFium sono BGRA (da scambiare in RGBA). Impostato all'avvio da detect_byte_order().
static BGRA_RAW: AtomicBool = AtomicBool::new(false);

/// Rileva l'ordine dei byte di PDFium disegnando un minuscolo PDF tutto rosso: cosi' i colori sono giusti con qualsiasi versione della libreria.
fn detect_byte_order(pdfium: &Pdfium) {
    const PROBE: &[u8] = b"%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 20 20]/Contents 4 0 R>>endobj\n4 0 obj<</Length 24>>stream\n1 0 0 rg 0 0 20 20 re f\nendstream\nendobj\ntrailer<</Root 1 0 R>>\n";
    let Ok(doc) = pdfium.load_pdf_from_byte_vec(PROBE.to_vec(), None) else { return };
    let Ok(page) = doc.pages().get(0) else { return };
    let Ok(bmp) = page.render_with_config(&PdfRenderConfig::new().set_target_width(20)) else { return };
    let raw = bmp.as_raw_bytes();
    let (w, h) = (bmp.width() as usize, bmp.height() as usize);
    let i = ((h / 2) * w + w / 2) * 4;
    if raw.len() < i + 4 { return; }
    // rosso puro: in RGBA e' [255,0,0], in BGRA e' [0,0,255]
    BGRA_RAW.store(raw[i] < 128 && raw[i + 2] > 128, Ordering::Relaxed);
}

/// Rende una pagina in RGBA con la larghezza indicata (px).
fn render(doc: &PdfDocument, page: usize, width: i32) -> Option<(usize, usize, Vec<u8>)> {
    let p = doc.pages().get(page as u16).ok()?;
    let bmp = p.render_with_config(&PdfRenderConfig::new().set_target_width(width)).ok()?;
    let (w, h) = (bmp.width() as usize, bmp.height() as usize);
    let mut d = bmp.as_raw_bytes().to_vec();
    let bgra = BGRA_RAW.load(Ordering::Relaxed);
    for c in d.chunks_exact_mut(4) { if bgra { c.swap(0, 2); } c[3] = 255; }
    Some((w, h, d))
}

fn blit(dst: &mut [u8], dw: usize, dh: usize, src: &[u8], sw: usize, sh: usize, x: i32, y: i32) {
    for r in 0..sh {
        let ty = y + r as i32;
        if ty < 0 || ty >= dh as i32 { continue; }
        let x0 = x.max(0) as usize;
        let x1 = (x + sw as i32).min(dw as i32).max(0) as usize;
        if x1 <= x0 { continue; }
        let (sx, len) = ((x0 as i32 - x) as usize, x1 - x0);
        let (d, s) = ((ty as usize * dw + x0) * 4, (r * sw + sx) * 4);
        dst[d..d + len * 4].copy_from_slice(&src[s..s + len * 4]);
    }
}

/// Come `blit`, ma l'immagine sorgente puo' essere resa a risoluzione ridotta (tetto di
/// memoria con ingrandimenti forti) e viene stirata sul rettangolo di destinazione.
/// Il ritaglio ai bordi del foglio e' voluto: la parte fuori foglio non viene disegnata.
fn blit_scaled(dst: &mut [u8], dw: usize, dh: usize, src: &[u8], sw: usize, sh: usize, x: i32, y: i32, w: i32, h: i32) {
    if w <= 0 || h <= 0 || sw == 0 || sh == 0 { return; }
    let x0 = x.max(0); let x1 = (x + w).min(dw as i32);
    let y0 = y.max(0); let y1 = (y + h).min(dh as i32);
    if x1 <= x0 || y1 <= y0 { return; }
    let cols: Vec<usize> = (x0..x1).map(|dx| (((dx - x) as i64 * sw as i64) / w as i64).clamp(0, sw as i64 - 1) as usize).collect();
    for dy in y0..y1 {
        let sy = (((dy - y) as i64 * sh as i64) / h as i64).clamp(0, sh as i64 - 1) as usize;
        let (drow, srow) = (dy as usize * dw, sy * sw);
        for (k, &sx) in cols.iter().enumerate() {
            let d = (drow + (x0 as usize + k)) * 4;
            let q = (srow + sx) * 4;
            dst[d..d + 4].copy_from_slice(&src[q..q + 4]);
        }
    }
}

fn outline(dst: &mut [u8], dw: usize, dh: usize, x: i32, y: i32, w: usize, h: usize) {
    let mut px = |xx: i32, yy: i32| {
        if xx >= 0 && yy >= 0 && (xx as usize) < dw && (yy as usize) < dh {
            let i = (yy as usize * dw + xx as usize) * 4;
            dst[i..i + 3].copy_from_slice(&[140, 140, 140]);
        }
    };
    for i in 0..w as i32 { px(x + i, y); px(x + i, y + h as i32 - 1); }
    for j in 0..h as i32 { px(x, y + j); px(x + w as i32 - 1, y + j); }
}

/// Dove finisce ogni pagina sul foglio (punti, origine in alto a sinistra, prima della
/// rotazione del foglio): serve al livello di testo del PDF salvato.
#[derive(Default)]
struct Layout { rot: bool, sw: f32, sh: f32, places: Vec<Place> }
struct Place { di: usize, page: usize, s: f32, x: f32, y: f32 }

/// Compone UN foglio (1, 2, 4, 6, 9 o 16 pagine) pescando le pagine anche da file diversi:
/// `items` = (indice del documento in `docs`, pagina). Serve alla stampa a gruppo, dove la
/// pagina 1 di un file e la pagina 3 di un altro finiscono sullo stesso foglio (es. 2 su 1).
/// Con `lay` si ottengono anche le posizioni delle pagine sul foglio (per il testo del PDF).
fn compose_group(docs: &[Doc], items: &[(usize, usize)], pap: (f32, f32), st: &Settings, ppp: f32, apply_tone: bool, mut lay: Option<&mut Layout>) -> Option<(usize, usize, Vec<u8>)> {
    let n = st.nup.max(1) as usize;
    let (fd, fp) = *items.first()?;
    let (pw0, ph0) = *docs.get(fd)?.sizes.get(fp)?;
    let land = pw0 > ph0;
    let pg = match n { 2 => (1, 2), 4 => (2, 2), 6 => (2, 3), 9 => (3, 3), 16 => (4, 4), _ => (1, 1) }; // colonne x righe su foglio verticale
    // 2 su 1 / 6 su 1 con pagine verticali: foglio orizzontale (pagine affiancate)
    let sheet_land = st.rotate && if n == 1 { land } else if pg.0 != pg.1 { !land } else { land };
    let (cols, rows) = if sheet_land { (pg.1, pg.0) } else { pg };
    let (mx, mn) = (pap.0.max(pap.1), pap.0.min(pap.1));
    let (sw, sh) = if sheet_land { (mx, mn) } else { (mn, mx) };
    let rot = sheet_land != (pap.0 > pap.1);
    if let Some(l) = lay.as_deref_mut() { l.rot = rot; l.sw = sw; l.sh = sh; }
    let (bw, bh) = (((sw * ppp) as usize).max(1), ((sh * ppp) as usize).max(1));
    let mut buf = vec![255u8; bw * bh * 4];
    let (cw, ch) = (sw / cols as f32, sh / rows as f32);
    let m = if n > 1 { 6.0 } else { 0.0 };
    for (i, &(di, p)) in items.iter().enumerate() {
        let d = docs.get(di)?;
        let (pw, ph) = *d.sizes.get(p)?;
        let (aw, ah) = (cw - 2.0 * m, ch - 2.0 * m);
        let fit = (aw / pw).min(ah / ph);
        // Proporzione personalizzata 10-400%: con 1 su 1 la percentuale e' la dimensione
        // reale; con N su 1 e' rispetto all'adattamento nella cella (100% = come sempre).
        // Oltre il 100% la pagina esce dai margini e viene ritagliata ai bordi del foglio:
        // e' voluto, per ingrandire una parte della pagina.
        let custom = st.scale == ScaleMode::Custom;
        let pct = st.pct.clamp(10, 400) as f32 / 100.0;
        let s = if custom { if n > 1 { fit * pct } else { pct } }
            else if n > 1 { fit }
            else { match st.scale { ScaleMode::Fit => fit, _ => 1.0 } };
        let (w, h) = (pw * s, ph * s);
        let (cx, cy) = ((i % cols) as f32 * cw + m, (i / cols) as f32 * ch + m);
        let (mut x, mut y) = if st.center || n > 1 { (cx + (aw - w) / 2.0, cy + (ah - h) / 2.0) } else { (cx, cy) };
        // Spostamento personalizzato (mm): vale anche con N su 1 (sposta tutto il foglio
        // composto); la parte che esce dal foglio viene ritagliata.
        if custom {
            x += st.shift_x / 25.4 * 72.0;
            y += st.shift_y / 25.4 * 72.0;
        }
        if let Some(l) = lay.as_deref_mut() { l.places.push(Place { di, page: p, s, x, y }); }
        // tetto di memoria: la pagina resa non supera ~24 milioni di pixel anche al 400%
        // a 300 dpi; la parte visibile sul foglio resta nitida, il resto e' ritagliato.
        let cap = (24_000_000.0f32 / (w * ppp * h * ppp).max(1.0)).sqrt().min(1.0);
        let (iw, ih, data) = render(&d.pdf, p, ((w * ppp * cap) as i32).max(8))?;
        let (xi, yi) = ((x * ppp) as i32, (y * ppp) as i32);
        let (wi, hi) = (((w * ppp) as i32).max(1), ((h * ppp) as i32).max(1));
                blit_scaled(&mut buf, bw, bh, &data, iw, ih, xi, yi, wi, hi);
        for fld in d.form.iter().filter(|f| f.page == p && f.checked && matches!(f.kind, FormKind::Check | FormKind::Radio)) {
            let fx = xi as f32 + fld.rect[0] / pw * wi as f32;
            let fy = yi as f32 + (ph - fld.rect[3]) / ph * hi as f32;
            let fw = (fld.rect[2] - fld.rect[0]) / pw * wi as f32;
            let fh = (fld.rect[3] - fld.rect[1]) / ph * hi as f32;
            for t in 0..=20 {
                let u = t as f32 / 20.0;
                for (px, py) in [(fx + fw * u, fy + fh * u), (fx + fw * u, fy + fh * (1.0 - u))] {
                    for dy in 0..2 { for dx in 0..2 {
                        let (px, py) = (px as i32 + dx, py as i32 + dy);
                        if px >= 0 && py >= 0 && (px as usize) < bw && (py as usize) < bh {
                            let o = (py as usize * bw + px as usize) * 4;
                            buf[o] = 0; buf[o + 1] = 0; buf[o + 2] = 0; buf[o + 3] = 255;
                        }
                    } }
                }
            }
        }
        if n > 1 && st.border {
            for t in 0..((ppp / 2.0).max(1.0) as i32) {
                outline(&mut buf, bw, bh, xi + t, yi + t, (wi - 2 * t).max(1) as usize, (hi - 2 * t).max(1) as usize);
            }
        }
    }
    if apply_tone { tone(&mut buf, st); }
    Some(if rot { rot90(bw, bh, &buf) } else { (bw, bh, buf) })
}

/// Compone UN foglio da un solo documento (stampa normale e anteprima).
fn compose(_pdfium: &Pdfium, d: &Doc, pages: &[usize], pap: (f32, f32), st: &Settings, ppp: f32, apply_tone: bool) -> Option<(usize, usize, Vec<u8>)> {
    let items: Vec<(usize, usize)> = pages.iter().map(|&p| (0usize, p)).collect();
    compose_group(std::slice::from_ref(d), &items, pap, st, ppp, apply_tone, None)
}

/// Livello di testo invisibile di un foglio: i caratteri della pagina nella posizione in cui
/// si vedono nell'immagine stampata (stessa scala, stesso centraggio, stessa rotazione del
/// foglio), cosi' nel PDF salvato il testo si seleziona e si cerca.
fn sheet_glyphs(docs: &[Doc], lay: &Layout) -> Vec<pdfsave::Glyph> {
    let mut v = Vec::new();
    for pl in &lay.places {
        let Some(d) = docs.get(pl.di) else { continue };
        let Some(&(pw, ph)) = d.sizes.get(pl.page) else { continue };
        if pw <= 0.0 || ph <= 0.0 { continue; }
        for c in load_chars(&d.pdf, pl.page) {
            let (l, b, r, t) = (c.r[0], c.r[1], c.r[2], c.r[3]);
            if r - l <= 0.01 || t - b <= 0.01 { continue; }
            let Some(ch) = pdfsave::winansi(c.c) else { continue };
            let bx = pl.x + l * pl.s;              // punti dal bordo sinistro del foglio
            let by = pl.y + (ph - b) * pl.s;       // punti dall'alto, come nell'immagine
            let size = (t - b) * pl.s;
            let (x, y) = if lay.rot { (lay.sh - by, lay.sw - bx) } else { (bx, lay.sh - by) };
            v.push(pdfsave::Glyph { x, y, size, rot: lay.rot, ch });
        }
    }
    v
}

/// Rettangolo pieno: segni di taglio e numerazione dei fogli del poster.
fn mark_rect(dst: &mut [u8], dw: usize, dh: usize, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
    for yy in y..y + h {
        for xx in x..x + w {
            if xx >= 0 && yy >= 0 && (xx as usize) < dw && (yy as usize) < dh {
                let i = (yy as usize * dw + xx as usize) * 4;
                dst[i..i + 3].copy_from_slice(&c);
            }
        }
    }
}

/// Glifo 3x5 per la numerazione dei fogli (solo i caratteri usati: R, C e cifre).
fn mark_glyph(ch: char) -> [u8; 5] {
    match ch {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b001, 0b001],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        _ => [0; 5],
    }
}

/// Testo minuscolo (glifi 3x5) per la numerazione dei fogli del poster.
fn mark_text(dst: &mut [u8], dw: usize, dh: usize, x: i32, y: i32, s: &str, px: i32, c: [u8; 3]) {
    let mut cx = x;
    for ch in s.chars() {
        let g = mark_glyph(ch);
        for (r, bits) in g.iter().enumerate() {
            for b in 0..3 {
                if bits & (1 << (2 - b)) != 0 {
                    mark_rect(dst, dw, dh, cx + b * px, y + r as i32 * px, px, px, c);
                }
            }
        }
        cx += 4 * px;
    }
}

/// Segni di taglio e numero del foglio (R<riga>C<colonna>) nella striscia di sovrapposizione:
/// cadono nella parte che viene tagliata o coperta dal foglio vicino, quindi non nascondono il disegno.
fn poster_marks(buf: &mut [u8], bw: usize, bh: usize, eff: f32, ov_pt: f32, cols: usize, rows: usize, col: usize, row: usize) {
    if ov_pt <= 0.3 { return; }
    let band = (ov_pt * eff) as i32;
    if band < 2 { return; }
    let c = [90u8, 90, 90];
    let w = ((1.5 * eff) as i32).max(1);
    let tick = ((4.0 * 72.0 / 25.4 * eff) as i32).min(band).max(2);
    let (bwi, bhi) = (bw as i32, bh as i32);
    // tacche perpendicolari alla linea di taglio, dentro la striscia che viene tolta
    if col > 0 { // linea di taglio verticale sinistra
        mark_rect(buf, bw, bh, band - tick, 0, tick, w, c);
        mark_rect(buf, bw, bh, band - tick, bhi - w, tick, w, c);
    }
    if col + 1 < cols { // linea di taglio verticale destra
        mark_rect(buf, bw, bh, bwi - band, 0, tick, w, c);
        mark_rect(buf, bw, bh, bwi - band, bhi - w, tick, w, c);
    }
    if row > 0 { // linea di taglio orizzontale superiore
        mark_rect(buf, bw, bh, 0, band - tick, w, tick, c);
        mark_rect(buf, bw, bh, bwi - w, band - tick, w, tick, c);
    }
    if row + 1 < rows { // linea di taglio orizzontale inferiore
        mark_rect(buf, bw, bh, 0, bhi - band, w, tick, c);
        mark_rect(buf, bw, bh, bwi - w, bhi - band, w, tick, c);
    }
    let s = band / 8; // altezza del testo: circa il 60% della striscia
    if s < 1 { return; }
    let label = format!("R{}C{}", row + 1, col + 1);
    let tw = label.chars().count() as i32 * 4 * s - s;
    let th = 5 * s;
    let pad = (2.0 * 72.0 / 25.4 * eff) as i32 + 2;
    let (tx, ty) = if row + 1 < rows { (pad, bhi - band + (band - th) / 2) }
        else if row > 0 { (pad, (band - th) / 2) }
        else if col + 1 < cols { (bwi - band + (band - tw).max(0) / 2, (band - th) / 2) }
        else if col > 0 { ((band - tw).max(0) / 2, (band - th) / 2) }
        else { return };
    mark_text(buf, bw, bh, tx, ty, &label, s, c);
}

/// Compone UN foglio della stampa poster: la pagina viene ingrandita sull'intero poster
/// (cols x rows fogli) e ogni foglio ne stampa la porzione `(col, row)`. La sovrapposizione
/// `poster_ov` (mm) viene ripetuta sui lati interni, per unire i fogli senza tagliare il disegno.
fn compose_poster(d: &Doc, page: usize, pap: (f32, f32), st: &Settings, ppp: f32, apply_tone: bool, col: usize, row: usize) -> Option<(usize, usize, Vec<u8>)> {
    let (pw, ph) = d.sizes[page];
    if pw <= 0.0 || ph <= 0.0 { return None; }
    let (cols, rows) = st.poster_grid();
    if col >= cols || row >= rows { return None; }
    let sheet_land = st.rotate && pw > ph;
    let (mx, mn) = (pap.0.max(pap.1), pap.0.min(pap.1));
    let (sw, sh) = if sheet_land { (mx, mn) } else { (mn, mx) };
    let rot = sheet_land != (pap.0 > pap.1);
    let (cw, ch) = (sw * cols as f32, sh * rows as f32); // tela del poster intero (punti)
    let fit = (cw / pw).min(ch / ph);
    let (iwp, ihp) = (pw * fit, ph * fit);
    let (ox, oy) = ((cw - iwp) / 2.0, (ch - ihp) / 2.0); // pagina centrata sulla tela
    let ov = st.poster_ov.clamp(0.0, 30.0) * 72.0 / 25.4; // mm -> punti
    let x0 = (col as f32 * sw - ov).max(0.0);
    let x1 = ((col as f32 + 1.0) * sw + ov).min(cw);
    let y0 = (row as f32 * sh - ov).max(0.0);
    let y1 = ((row as f32 + 1.0) * sh + ov).min(ch);
    if x1 <= x0 || y1 <= y0 { return None; }
    // la pagina intera si rende a `ppp` con un tetto di pixel: i poster grandi restano
    // stampabili senza occupare memoria sproporzionata (i fogli vengono ritagliati da qui)
    let cap = (24_000_000.0f32 / (iwp * ppp * ihp * ppp).max(1.0)).sqrt().min(1.0);
    let (rw, rh, data) = render(&d.pdf, page, ((iwp * ppp * cap) as i32).max(8))?;
    let eff = rw as f32 / pw; // pixel per punto effettivi
    let bw = (((x1 - x0) * eff) as usize).max(1);
    let bh = (((y1 - y0) * eff) as usize).max(1);
    let mut buf = vec![255u8; bw * bh * 4];
    blit(&mut buf, bw, bh, &data, rw, rh, ((ox - x0) * eff).round() as i32, ((oy - y0) * eff).round() as i32);
    if apply_tone { tone(&mut buf, st); }
    poster_marks(&mut buf, bw, bh, eff, ov, cols, rows, col, row);
    Some(if rot { rot90(bw, bh, &buf) } else { (bw, bh, buf) })
}

/// Legge i caratteri (con posizione) di una pagina dal livello di testo del PDF.
fn load_chars(doc: &PdfDocument, page: usize) -> Vec<TCh> {
    let mut v = vec![];
    let Ok(p) = doc.pages().get(page as u16) else { return v };
    let Ok(t) = p.text() else { return v };
    for ch in t.chars().iter() {
        let c = ch.unicode_char().unwrap_or('\0');
        let r = ch.loose_bounds().map(|b| [b.left().value, b.bottom().value, b.right().value, b.top().value]).unwrap_or([0.0; 4]);
        v.push(TCh { c, r });
    }
    v
}

/// Carattere piu' vicino al punto (x, y) in coordinate pagina PDF.
fn hit(chars: &[TCh], x: f32, y: f32) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (i, c) in chars.iter().enumerate() {
        let [l, b, r, t] = c.r;
        if r - l < 0.01 || t - b < 0.01 { continue; }
        let dx = if x < l { l - x } else if x > r { x - r } else { 0.0 };
        let dy = if y < b { b - y } else if y > t { y - t } else { 0.0 };
        let d = dx * dx + dy * dy * 4.0; // privilegia la stessa riga
        if best.map_or(true, |(_, bd)| d < bd) { best = Some((i, d)); }
        if d == 0.0 { break; }
    }
    best.map(|(i, _)| i)
}

/// Colore / automatico / bianco e nero (scala di grigi: cosi' le linee chiare restano visibili),
/// chiaro-scuro (curva gamma: il bianco della carta resta bianco), contrasto, regolazione dei colori
/// (saturazione, solo con «Colori» e «Automatico») e inversione dei colori, valida anche per il
/// bianco e nero.
fn tone(buf: &mut [u8], st: &Settings) {
    let mono = st.color == ColorMode::Gray;
    let sat = if mono { 0 } else { st.satur.clamp(-100, 100) }; // in bianco e nero i colori non ci sono: la regolazione non serve
    if !mono && st.bright == 0 && st.contrast == 0 && sat == 0 && !st.invert { return; }
    let g = 2f32.powf(-(st.bright as f32) / 50.0); // >0 = piu' chiaro, <0 = piu' scuro
    let f = 1.0 + st.contrast as f32 / 100.0 * 0.8; // contrasto: -100 = piu' piatto, +100 = piu' deciso
    let lut: Vec<u8> = (0..256).map(|v| {
        let x = (v as f32 / 255.0).powf(g);
        let c = ((x - 0.5) * f + 0.5).clamp(0.0, 1.0); // contrasto intorno al grigio medio
        (255.0 * c).round().clamp(0.0, 255.0) as u8
    }).collect();
    let k = 1.0 + sat as f32 / 100.0; // colori: -100 = solo grigi, 0 = tinte del PDF, +100 = tinte piu' vive
    for p in buf.chunks_exact_mut(4) {
        let (mut r, mut v, mut b) = (lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize]);
        if mono || k != 1.0 {
            let l = 0.299 * r as f32 + 0.587 * v as f32 + 0.114 * b as f32; // grigio equivalente del colore
            if mono {
                // bianco e nero = scala di grigi: niente soglia netta, altrimenti le linee sottili
                // chiare (griglie, bordi, scansioni sbiadite) diventavano bianche e sparivano
                r = l.round().clamp(0.0, 255.0) as u8; v = r; b = r;
            } else { // la distanza dal grigio si allarga (>1) o si stringe (<1): a -100 resta solo il grigio
                r = (l + (r as f32 - l) * k).clamp(0.0, 255.0).round() as u8;
                v = (l + (v as f32 - l) * k).clamp(0.0, 255.0).round() as u8;
                b = (l + (b as f32 - l) * k).clamp(0.0, 255.0).round() as u8;
            }
        }
        if st.invert { p[0] = 255 - r; p[1] = 255 - v; p[2] = 255 - b; }
        else { p[0] = r; p[1] = v; p[2] = b; }
    }
}

/// Posizioni (indice di carattere) di tutte le occorrenze di `q` in `t`.
fn find_all(t: &[char], q: &[char]) -> Vec<usize> {
    let mut v = vec![];
    if q.is_empty() || t.len() < q.len() { return v; }
    for i in 0..=t.len() - q.len() { if t[i..i + q.len()] == *q { v.push(i); } }
    v
}

fn to_hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn from_hex(s: &str) -> Vec<u8> { (0..s.len() / 2).filter_map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).ok()).collect() }

/// Opzioni del driver per il lavoro di stampa: su Windows sono il DEVMODE scelto nella
/// finestra del driver, che contiene già tutto (fronte/retro compreso).
#[cfg(windows)]
fn job_dm(st: &Settings) -> Option<Vec<u8>> {
    if st.drv_printer == st.printer && !st.drv_mode.is_empty() { Some(from_hex(&st.drv_mode)) } else { None }
}

/// Opzioni della coda per il lavoro di stampa: quelle scelte nella finestra più il
/// fronte/retro. Su macOS/Linux la coda CUPS lo chiama `sides` (IPP Everywhere) oppure
/// `Duplex` (driver PPD).
#[cfg(not(windows))]
fn job_dm(st: &Settings) -> Option<Vec<u8>> {
    let base = if st.drv_printer == st.printer && !st.drv_mode.is_empty() { Some(from_hex(&st.drv_mode)) } else { None };
    let mode = match st.duplex {
        Duplex::Queue => return base, // come e' impostata la stampante
        Duplex::Off => None,
        Duplex::Long => Some(true),
        Duplex::Short => Some(false),
    };
    let mut list = base.as_deref().map(|b| spool::saved(Some(b))).unwrap_or_default();
    if let Some((k, v)) = spool::duplex(&st.printer, mode) {
        list.retain(|(a, _)| !a.eq_ignore_ascii_case(&k));
        list.push((k, v));
    }
    if list.is_empty() { return None; }
    let s = list.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(";");
    Some(s.into_bytes())
}

/// Ultima release pubblicata su GitHub: (messaggio per l'utente, pagina da aprire).
/// Usa curl (presente su Windows 10+, macOS e Linux) in un thread separato: l'interfaccia non si blocca.
fn latest_release() -> (String, String) {
    let url = "https://api.github.com/repos/gsepp86/Pdf-Reader-CP-MacOS-Linux/releases/latest";
    let out = std::process::Command::new("curl")
        .args(["-sS", "-L", "-m", "12", "-H", "Accept: application/vnd.github+json", url])
        .output();
    let Ok(out) = out else { return ("Controllo non riuscito: curl non disponibile".into(), String::new()) };
    if !out.status.success() { return ("Controllo non riuscito: nessuna connessione".into(), String::new()) }
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return ("Risposta di GitHub non leggibile".into(), String::new())
    };
    let tag = v.get("tag_name").and_then(|t| t.as_str()).unwrap_or("").trim_start_matches('v').to_string();
    let page = v.get("html_url").and_then(|t| t.as_str()).unwrap_or(GITHUB_URL).to_string();
    if tag.is_empty() {
        let why = v.get("message").and_then(|t| t.as_str()).unwrap_or("");
        let m = if why.contains("rate limit") { "Controllo non riuscito: GitHub ha limitato le richieste, riprova piu' tardi" }
                else { "Nessuna release pubblicata su GitHub" };
        return (m.into(), String::new())
    }
    let cur = app_version();
    if version_newer(&tag, cur) { (format!("Nuova versione disponibile: {tag} (questa e' {cur})"), page) }
    else { (format!("Hai gia' la versione piu' recente ({cur})"), page) }
}

// ---------- installazione diretta dell'ultima release (senza aprire il sito GitHub) ----------
/// Indirizzo dell'API con l'ultima release pubblicata.
const RELEASES_API: &str = "https://api.github.com/repos/gsepp86/Pdf-Reader-CP-MacOS-Linux/releases/latest";

/// Avanzamento dell'installazione mostrato nella finestra Info.
enum InstMsg {
    Step(&'static str),
    Done(Result<String, String>),
}

/// Estensioni dei pacchetti installabili su questo sistema, in ordine di preferenza.
#[cfg(target_os = "macos")]
fn asset_exts() -> &'static [&'static str] { &[".pkg", ".dmg"] }

/// Linux: il pacchetto della distribuzione in uso (Arch, Alpine o Debian/Ubuntu).
#[cfg(all(unix, not(target_os = "macos")))]
fn asset_exts() -> &'static [&'static str] {
    if std::path::Path::new("/usr/bin/pacman").exists() { &[".pkg.tar.zst"] }
    else if std::path::Path::new("/sbin/apk").exists() || std::path::Path::new("/usr/sbin/apk").exists() { &[".apk"] }
    else { &[".deb"] }
}

#[cfg(not(any(target_os = "macos", unix)))]
fn asset_exts() -> &'static [&'static str] { &[] }

/// Legge un JSON da GitHub con curl (c'e' su macOS e Linux, non serve una libreria HTTP).
fn curl_json(url: &str) -> Result<serde_json::Value, String> {
    let out = std::process::Command::new("curl")
        .args(["-sS", "-L", "-m", "15", "-H", "Accept: application/vnd.github+json", url])
        .output()
        .map_err(|_| t("curl non disponibile", "curl not available").to_string())?;
    if !out.status.success() { return Err(t("Nessuna connessione a GitHub", "No connection to GitHub").into()); }
    serde_json::from_slice(&out.stdout).map_err(|_| t("Risposta di GitHub non leggibile", "GitHub reply not readable").to_string())
}

/// Asset dell'ultima release da installare qui: (nome del file, indirizzo di download).
fn pick_asset(v: &serde_json::Value) -> Option<(String, String)> {
    let list: Vec<(String, String)> = v.get("assets")?.as_array()?.iter().filter_map(|a| {
        Some((a.get("name")?.as_str()?.to_string(), a.get("browser_download_url")?.as_str()?.to_string()))
    }).collect();
    asset_exts().iter().find_map(|ext| list.iter().find(|(n, _)| n.ends_with(*ext)).cloned())
}

/// Scarica l'ultima release e ne avvia l'installazione, senza passare dal sito GitHub.
fn install_latest(step: &dyn Fn(InstMsg)) -> Result<String, String> {
    step(InstMsg::Step(t("Cerco l'ultima versione…", "Looking for the latest version…")));
    let v = curl_json(RELEASES_API)?;
    let tag = v.get("tag_name").and_then(|t| t.as_str()).unwrap_or("").trim_start_matches('v').to_string();
    let (name, url) = pick_asset(&v).ok_or_else(|| t("Nessun pacchetto da installare per questo sistema", "No package to install for this system").to_string())?;
    if !tag.is_empty() && !version_newer(&tag, app_version()) {
        return Ok(t("Hai gia' l'ultima versione.", "You already have the latest version.").to_string());
    }
    let dir = std::env::temp_dir().join("PDFReaderCP-install");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join(&name);
    step(InstMsg::Step(t("Scarico il pacchetto…", "Downloading the package…")));
    let out = std::process::Command::new("curl")
        .args(["-sS", "-L", "--fail", "-m", "900", "-o"]).arg(&file).arg(&url)
        .output().map_err(|_| t("curl non disponibile", "curl not available").to_string())?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if lang::english() { format!("Download failed: {why}") } else { format!("Scaricamento non riuscito: {why}") });
    }
    step(InstMsg::Step(t("Avvio l'installazione…", "Starting the installation…")));
    install_file(&file)
}

/// Avvia il pacchetto scaricato: installer di macOS oppure programma di installazione di Linux.
#[cfg(target_os = "macos")]
fn install_file(path: &std::path::Path) -> Result<String, String> {
    // il .pkg installa l'app e toglie la quarantena; il .dmg apre la finestra con l'app da trascinare
    let ok = std::process::Command::new("open").arg(path).status().map(|s| s.success()).unwrap_or(false);
    if !ok { return Err(t("Non riesco ad aprire l'installer", "Cannot open the installer").to_string()); }
    Ok(t("Installer aperto: segui la procedura, poi riapri PDF Reader CP.", "Installer opened: follow the steps, then open PDF Reader CP again.").into())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn install_file(path: &std::path::Path) -> Result<String, String> {
    let p = path.to_string_lossy().to_string();
    let cmd: Vec<&str> = if p.ends_with(".pkg.tar.zst") { vec!["pacman", "-U", "--noconfirm"] }
        else if p.ends_with(".apk") { vec!["apk", "add", "--allow-untrusted"] }
        else { vec!["apt-get", "install", "-y", "--allow-downgrades"] };
    // pkexec apre la finestra della password: il pacchetto si installa come amministratore
    let done = std::path::Path::new("/usr/bin/pkexec").exists()
        && std::process::Command::new("pkexec").args(&cmd).arg(&p).status().map(|s| s.success()).unwrap_or(false);
    if done { return Ok(t("Installazione completata: chiudi e riapri PDF Reader CP.", "Installation complete: close and open PDF Reader CP again.").into()); }
    // senza pkexec si apre il programma di installazione della distribuzione
    let opened = std::process::Command::new("xdg-open").arg(&p).status().map(|s| s.success()).unwrap_or(false);
    if opened { return Ok(t("Programma di installazione aperto: conferma l'installazione, poi riapri PDF Reader CP.", "Installer opened: confirm the installation, then open PDF Reader CP again.").into()); }
    Err(format!("{} {p}", t("Installazione non riuscita. Il pacchetto scaricato e' in", "Installation failed. The downloaded package is in")))
}

#[cfg(not(any(target_os = "macos", unix)))]
fn install_file(_: &std::path::Path) -> Result<String, String> {
    Err(t("Installazione automatica non disponibile su Windows", "Automatic installation is not available on Windows").to_string())
}

/// Versione mostrata all'utente, la stessa dichiarata in Cargo.toml.
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn version_newer(a: &str, b: &str) -> bool {
    fn t(v: &str) -> (u32, u32, u32) {
        let mut n = v.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse::<u32>().unwrap_or(0));
        (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0))
    }
    t(a) > t(b)
}

fn confirm(title: &str, text: &str) -> bool {
    rfd::MessageDialog::new().set_title(title).set_description(text).set_buttons(rfd::MessageButtons::YesNo).set_level(rfd::MessageLevel::Warning).show() == rfd::MessageDialogResult::Yes
}


// ---------- condivisione file (menu File > Condividi…) ----------
// Azioni oneste e senza nuove dipendenze: il file viene copiato negli appunti come
// file (si incolla con Ctrl+V / Cmd+V in WhatsApp, e-mail ecc.) e, per e-mail e
// WhatsApp, si apre il client/la pagina: nessun allegato automatico promesso,
// perché i client di posta e WhatsApp Web non lo garantiscono da un programma esterno.
// I percorsi viaggiano sempre come argomenti separati o variabile d'ambiente,
// mai interpolati in una riga di comando: nomi con spazi/apostrofi sono sicuri.
mod share {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    #[derive(Clone, Copy, PartialEq)]
    pub enum Act { CopyFile, Mail, WhatsApp, CopyPath, Reveal }

    fn msg(en: bool, it: &str, en_s: &str) -> String { if en { en_s.to_string() } else { it.to_string() } }

    /// Percent-encoding per URL (mailto, file://): lascia solo caratteri non riservati e '/'.
    fn pct_encode(s: &str, keep_slash: bool) -> String {
        let mut out = String::new();
        for b in s.bytes() {
            let ok = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') || (keep_slash && b == b'/');
            if ok { out.push(b as char); } else { out.push_str(&format!("%{b:02X}")); }
        }
        out
    }

    fn run_ok(cmd: &mut Command) -> Result<(), String> {
        match cmd.status() {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("comando terminato con {s}")),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Apre un URL con il programma predefinito del sistema (argomento separato, nessuna shell).
    fn open_url(url: &str) -> Result<(), String> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            run_ok(Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).creation_flags(0x0800_0000))
        }
        #[cfg(target_os = "macos")]
        { run_ok(Command::new("open").arg(url)) }
        #[cfg(all(unix, not(target_os = "macos")))]
        { run_ok(Command::new("xdg-open").arg(url)) }
        #[cfg(not(any(windows, unix)))]
        { let _ = url; Err("sistema non supportato".into()) }
    }

    /// Copia il FILE negli appunti (come "Copia" in Esplora risorse/Finder):
    /// incollandolo in WhatsApp o in una e-mail viene allegato/inviato il file.
    fn copy_file(path: &Path, en: bool) -> Result<(), String> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // percorso in variabile d'ambiente: nessuna interpolazione nello script
            run_ok(Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", "Set-Clipboard -LiteralPath $env:PDFCP_SHARE_PATH"])
                .env("PDFCP_SHARE_PATH", path)
                .creation_flags(0x0800_0000))
                .map_err(|e| format!("{} ({e})", msg(en, "Copia del file non riuscita", "Could not copy the file")))
        }
        #[cfg(target_os = "macos")]
        {
            run_ok(Command::new("osascript")
                .args(["-e", "set the clipboard to (POSIX file (system attribute \"PDFCP_SHARE_PATH\"))"])
                .env("PDFCP_SHARE_PATH", path))
                .map_err(|e| format!("{} ({e})", msg(en, "Copia del file non riuscita", "Could not copy the file")))
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            use std::io::Write as _;
            let uri = format!("file://{}\r\n", pct_encode(&path.to_string_lossy(), true));
            // Wayland: wl-copy; X11: xclip. Entrambi con tipo text/uri-list (file, non testo).
            let tools: Vec<(&str, Vec<&str>)> = if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                vec![("wl-copy", vec!["--type", "text/uri-list"]), ("xclip", vec!["-selection", "clipboard", "-t", "text/uri-list"])]
            } else {
                vec![("xclip", vec!["-selection", "clipboard", "-t", "text/uri-list"]), ("wl-copy", vec!["--type", "text/uri-list"])]
            };
            let mut last = String::new();
            for (tool, args) in tools {
                match Command::new(tool).args(&args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                    Ok(mut child) => {
                        if let Some(mut sin) = child.stdin.take() { let _ = sin.write_all(uri.as_bytes()); }
                        match child.wait() {
                            Ok(s) if s.success() => return Ok(()),
                            Ok(s) => last = format!("{tool}: {s}"),
                            Err(e) => last = format!("{tool}: {e}"),
                        }
                    }
                    Err(e) => last = format!("{tool}: {e}"),
                }
            }
            Err(format!("{} ({last}). {}", msg(en, "Copia del file non riuscita", "Could not copy the file"),
                msg(en, "Su Linux serve xclip (X11) o wl-clipboard (Wayland).", "On Linux xclip (X11) or wl-clipboard (Wayland) is needed.")))
        }
        #[cfg(not(any(windows, unix)))]
        { let _ = (path, en); Err("sistema non supportato".into()) }
    }

    /// Mostra il file nella sua cartella (selezionato dove il sistema lo permette).
    fn reveal(path: &Path) -> Result<(), String> {
        #[cfg(windows)]
        {
            // explorer restituisce spesso codice 1 anche quando riesce: conta solo l'avvio
            Command::new("explorer").arg(format!("/select,\"{}\"", path.display()))
                .spawn().map(|_| ()).map_err(|e| e.to_string())
        }
        #[cfg(target_os = "macos")]
        { run_ok(Command::new("open").arg("-R").arg(path)) }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let dir: PathBuf = path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
            // FileManager1 (GNOME/KDE) seleziona il file; se manca, si apre la cartella
            let uri = format!("file://{}", pct_encode(&path.to_string_lossy(), true));
            let shown = Command::new("gdbus").args(["call", "--session", "--dest", "org.freedesktop.FileManager1",
                "--object-path", "/org/freedesktop/FileManager1", "--method", "org.freedesktop.FileManager1.ShowItems",
                &format!("[\"{uri}\"]"), ""])
                .stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
            if shown { Ok(()) } else { run_ok(Command::new("xdg-open").arg(dir)) }
        }
        #[cfg(not(any(windows, unix)))]
        { let _ = path; Err("sistema non supportato".into()) }
    }

    /// Esegue l'azione di condivisione e restituisce il messaggio da mostrare (toast).
    /// `note` = avviso extra già pronto (es. "copia con le modifiche" in PDF Pro CP).
    pub fn run(act: Act, path: &Path, note: &str, ctx: &eframe::egui::Context, en: bool) -> Result<String, String> {
        if !path.is_file() {
            return Err(msg(en, &format!("File non trovato: {}", path.display()), &format!("File not found: {}", path.display())));
        }
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let paste = if cfg!(target_os = "macos") { "Cmd+V" } else { "Ctrl+V" };
        let extra = if note.is_empty() { String::new() } else { format!(" ({note})") };
        match act {
            Act::CopyFile => {
                copy_file(path, en)?;
                Ok(format!("{}: «{name}»{extra}. {} {paste} {}.",
                    msg(en, "File copiato", "File copied"),
                    msg(en, "Incollalo con", "Paste it with"),
                    msg(en, "in WhatsApp o in una e-mail", "in WhatsApp or an e-mail")))
            }
            Act::Mail => {
                let copied = copy_file(path, en).is_ok();
                let subject = pct_encode(&name, false);
                let body = pct_encode(&msg(en,
                    &format!("Ti invio il file «{name}». (Se non è allegato, incollalo con {paste}: è già copiato.)"),
                    &format!("Here is the file \"{name}\". (If it is not attached, paste it with {paste}: it is already copied.)")), false);
                open_url(&format!("mailto:?subject={subject}&body={body}"))
                    .map_err(|e| format!("{} ({e})", msg(en, "Non riesco ad aprire il programma di posta", "Could not open the mail program")))?;
                Ok(if copied {
                    format!("{}: «{name}»{extra}. {} {paste} {}.",
                        msg(en, "Posta aperta e file copiato", "Mail opened and file copied"),
                        msg(en, "Incollalo nella e-mail con", "Paste it into the e-mail with"),
                        msg(en, "per allegarlo", "to attach it"))
                } else {
                    format!("{}: «{name}»{extra}. {}",
                        msg(en, "Posta aperta", "Mail opened"),
                        msg(en, "Allega il file a mano: la copia negli appunti non è riuscita.", "Attach the file by hand: copying it to the clipboard failed."))
                })
            }
            Act::WhatsApp => {
                let copied = copy_file(path, en).is_ok();
                open_url("https://web.whatsapp.com/")
                    .map_err(|e| format!("{} ({e})", msg(en, "Non riesco ad aprire WhatsApp Web", "Could not open WhatsApp Web")))?;
                Ok(if copied {
                    format!("{}: «{name}»{extra}. {} {paste} {}.",
                        msg(en, "WhatsApp Web aperto e file copiato", "WhatsApp Web opened and file copied"),
                        msg(en, "Apri la chat e incolla con", "Open the chat and paste with"),
                        msg(en, "per inviarlo", "to send it"))
                } else {
                    format!("{}: «{name}»{extra}. {}",
                        msg(en, "WhatsApp Web aperto", "WhatsApp Web opened"),
                        msg(en, "Allega il file a mano: la copia negli appunti non è riuscita.", "Attach the file by hand: copying it to the clipboard failed."))
                })
            }
            Act::CopyPath => {
                ctx.copy_text(path.to_string_lossy().to_string());
                Ok(format!("{}: {}", msg(en, "Percorso copiato", "Path copied"), path.display()))
            }
            Act::Reveal => {
                reveal(path).map_err(|e| format!("{} ({e})", msg(en, "Non riesco ad aprire la cartella", "Could not open the folder")))?;
                Ok(format!("{}: «{name}»{extra}", msg(en, "Cartella aperta", "Folder opened")))
            }
        }
    }
}

fn err(msg: &str) {
    rfd::MessageDialog::new().set_title("PDF Reader CP").set_description(msg).set_level(rfd::MessageLevel::Error).show();
}

// ---------- spooler Windows (GDI) ----------
#[cfg(windows)]
mod spool {
    use windows::{core::{w, PCWSTR}, Win32::Foundation::HANDLE, Win32::Graphics::Gdi::*, Win32::Graphics::Printing::{ClosePrinter, DocumentPropertiesW, OpenPrinterW}, Win32::Storage::Xps::*, Win32::UI::WindowsAndMessaging::GetForegroundWindow};
    pub struct Job { dc: HDC, aborted: bool }

    /// Crea il contesto di stampa, applicando (se presenti) le impostazioni del driver (DEVMODE).
    unsafe fn make_dc(printer: &str, devmode: Option<&[u8]>) -> HDC {
        let p: Vec<u16> = printer.encode_utf16().chain([0]).collect();
        let mut al: Vec<u64> = Vec::new(); // copia allineata del DEVMODE
        let dm: Option<*const DEVMODEW> = match devmode {
            Some(d) if d.len() >= std::mem::size_of::<DEVMODEW>() => {
                al = vec![0u64; (d.len() + 7) / 8];
                std::ptr::copy_nonoverlapping(d.as_ptr(), al.as_mut_ptr() as *mut u8, d.len());
                Some(al.as_ptr() as *const DEVMODEW)
            }
            _ => None,
        };
        let dc = CreateDCW(w!("WINSPOOL"), PCWSTR(p.as_ptr()), PCWSTR::null(), dm);
        drop(al);
        dc
    }

    /// Finestra "Proprieta'" del driver (fronte/retro, vassoio, qualita', colore...). Some(DEVMODE) se l'utente preme OK.
    pub fn driver_dialog(printer: &str, current: Option<&[u8]>) -> Option<Vec<u8>> {
        unsafe {
            let name: Vec<u16> = printer.encode_utf16().chain([0]).collect();
            let pn = PCWSTR(name.as_ptr());
            let mut h = HANDLE::default();
            OpenPrinterW(pn, &mut h, None).ok()?;
            let hwnd = GetForegroundWindow();
            let size = DocumentPropertiesW(hwnd, h, pn, None, None, 0);
            let mut out = None;
            if size > 0 {
                let mut buf = vec![0u64; (size as usize + 7) / 8];
                let dm = buf.as_mut_ptr() as *mut DEVMODEW;
                let mut mode = 4u32 | 2u32; // DM_IN_PROMPT | DM_OUT_BUFFER
                let mut input: Option<*const DEVMODEW> = None;
                if let Some(c) = current {
                    if c.len() == size as usize {
                        std::ptr::copy_nonoverlapping(c.as_ptr(), buf.as_mut_ptr() as *mut u8, c.len());
                        mode |= 8; // DM_IN_BUFFER: riparte dalle impostazioni attuali
                        input = Some(dm as *const DEVMODEW);
                    }
                }
                if DocumentPropertiesW(hwnd, h, pn, Some(dm), input, mode) == 1 { // IDOK
                    out = Some(std::slice::from_raw_parts(buf.as_ptr() as *const u8, size as usize).to_vec());
                }
            }
            let _ = ClosePrinter(h);
            out
        }
    }

    /// Dimensione fisica della carta (punti) con le impostazioni correnti del driver.
    pub fn paper_pts(printer: &str, devmode: Option<&[u8]>) -> Option<(f32, f32)> {
        unsafe {
            let dc = make_dc(printer, devmode);
            if dc.is_invalid() { return None; }
            let (dx, dy) = (GetDeviceCaps(dc, LOGPIXELSX) as f32, GetDeviceCaps(dc, LOGPIXELSY) as f32);
            let r = (GetDeviceCaps(dc, PHYSICALWIDTH) as f32 / dx * 72.0, GetDeviceCaps(dc, PHYSICALHEIGHT) as f32 / dy * 72.0);
            let _ = DeleteDC(dc);
            if r.0 > 50.0 && r.1 > 50.0 { Some(r) } else { None }
        }
    }

    /// Preferenze predefinite del driver (DEVMODE senza dialogo): colore e copie.
    #[derive(Default)]
    pub struct Defaults {
        /// Some(true) = bianco e nero, Some(false) = colori.
        pub color: Option<bool>,
        pub copies: Option<u32>,
        pub nup: Option<u32>,
    }

    /// Fronte/retro impostato nella stampante: su Windows si legge dal DEVMODE del driver,
    /// quindi qui non serve (la finestra di stampa mostra gia' le impostazioni del driver).
    #[allow(dead_code)]
    #[derive(Clone, Copy, PartialEq)]
    pub enum DuplexDefault { Off, Long, Short }
    #[allow(dead_code)]
    pub fn duplex_default(_: &str) -> Option<DuplexDefault> { None }

    pub fn defaults(printer: &str) -> Defaults {
        let mut d = Defaults::default();
        unsafe {
            let name: Vec<u16> = printer.encode_utf16().chain([0]).collect();
            let pn = PCWSTR(name.as_ptr());
            let mut h = HANDLE::default();
            if OpenPrinterW(pn, &mut h, None).is_err() { return d; }
            let hwnd = GetForegroundWindow();
            let size = DocumentPropertiesW(hwnd, h, pn, None, None, 0);
            if size > 0 {
                let mut buf = vec![0u64; (size as usize + 7) / 8];
                let dm = buf.as_mut_ptr() as *mut DEVMODEW;
                // DM_OUT_BUFFER (2): riempie il buffer con le impostazioni predefinite del driver
                if DocumentPropertiesW(hwnd, h, pn, Some(dm), None, 2) == 1 {
                    let d0 = &*dm;
                    if d0.dmFields & 0x0000_0800 != 0 { d.color = Some(d0.dmColor == 1); } // DM_COLOR / DMCOLOR_MONOCHROME
                    if d0.dmFields & 0x0000_1000 != 0 && d0.dmCopies > 0 { d.copies = Some(d0.dmCopies as u32); } // DM_COPIES
                }
            }
            let _ = ClosePrinter(h);
        }
        d
    }

    impl Job {
        pub fn new(printer: &str, name: &str, devmode: Option<&[u8]>) -> Result<Job, String> {
            unsafe {
                let dc = make_dc(printer, devmode);
                if dc.is_invalid() { return Err(format!("Impossibile aprire la stampante «{printer}»")); }
                let n: Vec<u16> = name.encode_utf16().chain([0]).collect();
                let di = DOCINFOW { cbSize: std::mem::size_of::<DOCINFOW>() as i32, lpszDocName: PCWSTR(n.as_ptr()), ..Default::default() };
                if StartDocW(dc, &di) <= 0 { let _ = DeleteDC(dc); return Err("Avvio del lavoro di stampa non riuscito".into()); }
                Ok(Job { dc, aborted: false })
            }
        }
        /// Area stampabile in punti e risoluzione (dpi).
        pub fn area(&self) -> (f32, f32, f32) {
            unsafe {
                let d = GetDeviceCaps(self.dc, LOGPIXELSX) as f32;
                (GetDeviceCaps(self.dc, HORZRES) as f32 / d * 72.0, GetDeviceCaps(self.dc, VERTRES) as f32 / d * 72.0, d)
            }
        }
        /// Annulla il lavoro: non viene mandato alla stampante.
        pub fn abort(&mut self) { if !self.aborted { self.aborted = true; unsafe { AbortDoc(self.dc); } } }
        pub fn page(&self, bgra: &[u8], w: i32, h: i32, x: i32, y: i32, dw: i32, dh: i32) {
            unsafe {
                StartPage(self.dc);
                let mut bi = BITMAPINFO::default();
                bi.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: 0, ..Default::default() };
                StretchDIBits(self.dc, x, y, dw, dh, 0, 0, w, h, Some(bgra.as_ptr() as *const _), &bi, DIB_RGB_COLORS, SRCCOPY);
                EndPage(self.dc);
            }
        }
    }
    impl Drop for Job { fn drop(&mut self) { unsafe { if !self.aborted { EndDoc(self.dc); } let _ = DeleteDC(self.dc); } } }
}
#[cfg(not(windows))]
#[path = "spool_unix.rs"]
mod spool;

// ---------- applicazione ----------
// ---------- compilazione moduli PDF (AcroForm) ----------
#[derive(Clone, Copy, PartialEq)]
enum FormKind { Text, Check, Radio, Choice }
#[derive(Clone)]
struct FormField { page: usize, rect: [f32; 4], kind: FormKind, value: String, checked: bool, options: Vec<String>, name: String }
fn load_form_fields(pdf: &PdfDocument) -> Vec<FormField> {
    let mut out = Vec::new();
    for p in 0..pdf.pages().len() {
        let Ok(page) = pdf.pages().get(p) else { continue };
        for a in page.annotations().iter() {
            let Some(w) = a.as_widget_annotation() else { continue };
            let Some(f) = w.form_field() else { continue };
            let Ok(b) = a.bounds() else { continue };
            let rect = [b.left().value, b.bottom().value, b.right().value, b.top().value];
            let (kind, value, checked, options) = match f.field_type() {
                PdfFormFieldType::Text => (FormKind::Text, f.as_text_field().and_then(|t| t.value()).unwrap_or_default(), false, Vec::new()),
                PdfFormFieldType::Checkbox => (FormKind::Check, String::new(), f.as_checkbox_field().and_then(|c| c.is_checked().ok()).unwrap_or(false), Vec::new()),
                PdfFormFieldType::RadioButton => (FormKind::Radio, String::new(), f.as_radio_button_field().and_then(|c| c.is_checked().ok()).unwrap_or(false), Vec::new()),
                PdfFormFieldType::ComboBox => (FormKind::Choice, f.as_combo_box_field().and_then(|c| c.value()).unwrap_or_default(), false,
                    f.as_combo_box_field().map(|c| c.options().iter().filter_map(|o| o.label().cloned()).collect()).unwrap_or_default()),
                PdfFormFieldType::ListBox => (FormKind::Choice, f.as_list_box_field().and_then(|c| c.value()).unwrap_or_default(), false,
                    f.as_list_box_field().map(|c| c.options().iter().filter_map(|o| o.label().cloned()).collect()).unwrap_or_default()),
                _ => continue,
            };
            out.push(FormField { page: p as usize, rect, kind, value, checked, options, name: f.name().unwrap_or_default() });
        }
    }
    out
}
/// Scrive il valore nel campo vero del documento in memoria (testo/checkbox/radio);
/// combo/list non hanno set in pdfium-render: restano materializzati in stampa/copia.
fn apply_form_value(pdf: &mut PdfDocument, fld: &FormField) {
    let Ok(mut page) = pdf.pages_mut().get(fld.page as u16) else { return };
    for mut a in page.annotations_mut().iter() {
        let Ok(b) = a.bounds() else { continue };
        if (b.left().value - fld.rect[0]).abs() > 1.0 || (b.bottom().value - fld.rect[1]).abs() > 1.0 { continue; }
        if let Some(w) = a.as_widget_annotation_mut() {
            if let Some(f) = w.form_field_mut() {
                match fld.kind {
                    FormKind::Text => { if let Some(t) = f.as_text_field_mut() { let _ = t.set_value(&fld.value); } }
                    FormKind::Check => { if let Some(c) = f.as_checkbox_field_mut() { let _ = c.set_checked(fld.checked); } }
                    FormKind::Radio => { if fld.checked { if let Some(c) = f.as_radio_button_field_mut() { let _ = c.set_checked(); } } }
                    FormKind::Choice => {}
                }
            }
        }
    }
}
/// Scrive i valori combo/list nel campo vero (/V e /I) con un aggiornamento
/// incrementale sul file salvato: pdfium-render non ha un setter per questi
/// campi, ma cosi' il valore e' leggibile anche dai sistemi automatici, come
/// con Adobe. Imposta anche NeedAppearances per rigenerare l'aspetto.
fn write_choice_values(path: &std::path::Path, fields: &[FormField]) -> Result<usize, String> {
    let choices: Vec<&FormField> = fields.iter().filter(|f| f.kind == FormKind::Choice && !f.value.trim().is_empty() && !f.name.is_empty()).collect();
    if choices.is_empty() { return Ok(0); }
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&data).into_owned();
    // oggetti indiretti non compressi: "N G obj ... endobj"
    let mut objects: Vec<(u32, u32, String)> = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() { i += 1; }
            let num: u32 = text[start..i].parse().unwrap_or(0);
            let save = i;
            while i < bytes.len() && bytes[i] == b' ' { i += 1; }
            let gstart = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() { i += 1; }
            if gstart < i && text[i..].starts_with(" obj") {
                let gen: u32 = text[gstart..i].parse().unwrap_or(0);
                let body_start = i + 4;
                if let Some(end) = text[body_start..].find("endobj") {
                    let body = &text[body_start..body_start + end];
                    if !body.contains("stream") { objects.push((num, gen, body.trim().to_string())); }
                    i = body_start + end + 6;
                    continue;
                }
            }
            i = save.max(start + 1);
        } else { i += 1; }
    }
    fn pdf_escape(s: &str) -> String { s.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)") }
    fn strip_key(dict: &str, key: &str) -> String {
        // rimuove "/V (...)" "/V <..>" "/V [..]" "/I [..]" semplici
        let mut out = dict.to_string();
        loop {
            let Some(pos) = out.find(key) else { break };
            let after = &out[pos + key.len()..];
            if !after.starts_with([' ', '\t', '\n', '\r', '(', '<', '[']) { break; }
            let mut j = pos + key.len();
            let b = out.as_bytes();
            while j < b.len() && b[j].is_ascii_whitespace() { j += 1; }
            if j >= b.len() { break; }
            let end = match b[j] {
                b'(' => { let mut d = 0i32; let mut k = j; while k < b.len() { match b[k] { b'\\' => k += 1, b'(' => d += 1, b')' => { d -= 1; if d == 0 { break; } } _ => {} } k += 1; } (k + 1).min(b.len()) }
                b'<' if b.get(j + 1) == Some(&b'<') => break,
                b'<' => out[j..].find('>').map(|p| j + p + 1).unwrap_or(b.len()),
                b'[' => out[j..].find(']').map(|p| j + p + 1).unwrap_or(b.len()),
                _ => { let mut k = j; while k < b.len() && !b[k].is_ascii_whitespace() && b[k] != b'/' && b[k] != b'>' { k += 1; } k }
            };
            out.replace_range(pos..end, "");
        }
        out
    }
    let mut updated: Vec<(u32, u32, String)> = Vec::new();
    for fld in &choices {
        let needle = format!("/T ({})", pdf_escape(&fld.name));
        let needle_hex = format!("/T <{}>", [0xFEu8,0xFF].into_iter().chain(fld.name.encode_utf16().flat_map(|u| u.to_be_bytes())).map(|b| format!("{b:02X}")).collect::<String>());
        let needle2 = format!("/T({})", pdf_escape(&fld.name));
        let Some((num, gen, body)) = objects.iter().rev().find(|(_, _, b)| (b.contains("/FT /Ch") || b.contains("/FT/Ch")) && (b.contains(&needle) || b.contains(&needle2) || b.contains(&needle_hex.to_lowercase()) || b.contains(&needle_hex))) else { continue };
        let mut dict = strip_key(&strip_key(body, "/V"), "/I");
        let idx = fld.options.iter().position(|o| o == &fld.value);
        let insert = match idx { Some(ix) => format!(" /V ({}) /I [{ix}] ", pdf_escape(&fld.value)), None => format!(" /V ({}) ", pdf_escape(&fld.value)) };
        if let Some(pos) = dict.rfind(">>") { dict.insert_str(pos, &insert); } else { continue; }
        updated.retain(|(n, _, _)| n != num);
        updated.push((*num, *gen, dict));
    }
    if updated.is_empty() { return Err("campo a tendina non trovato nel file salvato".into()); }
    // NeedAppearances true nell'AcroForm (catalogo o oggetto AcroForm)
    if let Some((num, gen, body)) = objects.iter().rev().find(|(_, _, b)| b.contains("/AcroForm")).cloned() {
        if !updated.iter().any(|(n, _, _)| *n == num) {
            let mut dict = body.clone();
            if dict.contains("/NeedAppearances") {
                dict = dict.replace("/NeedAppearances false", "/NeedAppearances true");
            } else if let Some(pos) = dict.find("/AcroForm") {
                if let Some(open) = dict[pos..].find("<<") { dict.insert_str(pos + open + 2, " /NeedAppearances true "); }
            }
            if dict != body { updated.push((num, gen, dict)); }
        }
    }
    let prev: usize = text.rsplit("startxref").next().and_then(|s| s.split_whitespace().next()).and_then(|s| s.parse().ok()).ok_or("startxref non trovato")?;
    let root = text.rsplit("/Root").next().and_then(|s| { let mut it = s.split_whitespace(); Some(format!("{} {} R", it.next()?, it.next()?)) }).ok_or("Root non trovato")?;
    let size = text.rsplit("/Size").next().and_then(|s| s.split_whitespace().next()).and_then(|s| s.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().ok()).unwrap_or(0).max(updated.iter().map(|(n, _, _)| n + 1).max().unwrap_or(0));
    let mut out = data.clone();
    if !out.ends_with(b"\n") { out.push(b'\n'); }
    let mut offsets: Vec<(u32, u32, usize)> = Vec::new();
    for (num, gen, body) in &updated {
        offsets.push((*num, *gen, out.len()));
        out.extend_from_slice(format!("{num} {gen} obj\n{body}\nendobj\n").as_bytes());
    }
    let xref = out.len();
    offsets.sort();
    out.extend_from_slice(b"xref\n");
    for (num, gen, off) in &offsets {
        out.extend_from_slice(format!("{num} 1\n{off:010} {gen:05} n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {size} /Root {root} /Prev {prev} >>\nstartxref\n{xref}\n%%EOF\n").as_bytes());
    std::fs::write(path, out).map_err(|e| e.to_string())?;
    Ok(choices.len())
}
/// Materializza i valori compilati come testo/X su una pagina copiata (stampa su PDF/copia con modifiche).
fn stamp_form_values(page: &mut pdfium_render::prelude::PdfPage, doc: &PdfDocument, font: PdfFontToken, fields: &[FormField], page_idx: usize) {
    for fld in fields.iter().filter(|f| f.page == page_idx) {
        let bounds = PdfRect::new_from_values(fld.rect[1], fld.rect[0], fld.rect[3], fld.rect[2]);
        if matches!(fld.kind, FormKind::Check | FormKind::Radio) {
            if !fld.checked { continue; }
            if let Ok(mut a) = page.annotations_mut().create_stamp_annotation() {
                let _ = a.set_bounds(bounds);
                let _ = a.objects_mut().create_path_object_line(
                    PdfPoints::new(fld.rect[0] + 2.0), PdfPoints::new(fld.rect[1] + 2.0),
                    PdfPoints::new(fld.rect[2] - 2.0), PdfPoints::new(fld.rect[3] - 2.0),
                    PdfColor::new(0, 0, 0, 255), PdfPoints::new(1.8));
                let _ = a.objects_mut().create_path_object_line(
                    PdfPoints::new(fld.rect[0] + 2.0), PdfPoints::new(fld.rect[3] - 2.0),
                    PdfPoints::new(fld.rect[2] - 2.0), PdfPoints::new(fld.rect[1] + 2.0),
                    PdfColor::new(0, 0, 0, 255), PdfPoints::new(1.8));
                let _ = a.set_is_printed(true);
            }
        } else if !fld.value.trim().is_empty() {
            if let Ok(mut a) = page.annotations_mut().create_stamp_annotation() {
                let _ = a.set_bounds(bounds);
                let size = ((fld.rect[3] - fld.rect[1]) * 0.62).clamp(7.0, 14.0);
                if let Ok(mut obj) = PdfPageTextObject::new(doc, &fld.value, font, PdfPoints::new(size)) {
                    let _ = obj.set_fill_color(PdfColor::new(0, 0, 0, 255));
                    let _ = obj.translate(PdfPoints::new(fld.rect[0] + 2.0), PdfPoints::new(fld.rect[1] + (fld.rect[3] - fld.rect[1] - size) * 0.32));
                    let _ = a.objects_mut().add_text_object(obj);
                }
                let _ = a.set_is_printed(true);
            }
        }
    }
}
struct Doc { id: u64, pdf: PdfDocument<'static>, path: PathBuf, name: String, sizes: Vec<(f32, f32)>, cur: usize, zoom: f32, fitpage: bool, tex: HashMap<(usize, i32), egui::TextureHandle>, text: HashMap<usize, Vec<TCh>>, ptext: HashMap<usize, Vec<char>>, thumbs: HashMap<usize, egui::TextureHandle> , form: Vec<FormField>, form_dirty: bool}
#[derive(PartialEq, Clone, Copy)]
enum Tab { Home, Doc(usize) }
type PvKey = (u64, ColorMode, i32, i32, i32, bool); // versione del foglio + colore + chiaro/scuro + contrasto + colori + inversione
/// Chiave dell'anteprima grezza: cambia quando il foglio va ricomposto. Nell'ultima tupla, dopo
/// posizione poster e spostamento, c'e' il fronte/retro orizzontale: cosi' l'anteprima si ruota
/// appena si sceglie Orizzontale.
type RawKey = ((usize, usize), PageSel, (String, String), u32, bool, ScaleMode, u32, bool, bool, (i32, i32), (bool, (u32, u32), f32, (i32, i32), bool), String); // ultimo: pagine del gruppo (vuoto = stampa normale)
/// Carattere del testo di una pagina: unicode + riquadro [sinistra, basso, destra, alto] in punti PDF.
struct TCh { c: char, r: [f32; 4] }
/// Selezione di testo: documento, pagina, indice del primo e dell'ultimo carattere.
struct Sel { doc: usize, page: usize, a: usize, b: usize }

/// Richiesta della password di un PDF protetto: la finestra compare solo quando il file non si apre senza.
struct PwdAsk { path: PathBuf, text: String, wrong: bool, focus: bool, queue: Vec<PathBuf> }

/// Lavoro di stampa in corso: procede un passo (un foglio) per volta cosi' l'interfaccia resta viva e mostra il cerchio di caricamento.
struct PrintTask {
    ids: Vec<u64>, st: Settings, di: usize, job: Option<spool::Job>,
    sheets: Vec<Vec<usize>>, order: Vec<usize>, pos: usize, area: (f32, f32, f32),
    last: Option<(usize, usize, usize, Vec<u8>)>, total: usize, done: usize, cancel: bool,
}

/// Salvataggio in PDF dalla finestra Stampa: i fogli si compongono come per la stampante,
/// uno per fotogramma (l'interfaccia resta viva), e finiscono in un unico file PDF.
struct PdfTask {
    jobs: Vec<(Vec<(u64, usize)>, usize)>, // (pagine del foglio anche di file diversi, riquadro del poster)
    st: Settings, path: PathBuf, title: String, pos: usize, area: (f32, f32),
    out: Vec<pdfsave::Sheet>, total: usize, done: usize, cancel: bool,
}

/// Un foglio della stampa a gruppo: le pagine che ci vanno sopra e, con la stampa poster, il
/// riquadro (`tile`, indice 0..poster_tiles) della pagina ingrandita.
struct GSheet { items: Vec<(u64, usize)>, tile: usize }

/// Stampa a gruppo: le pagine scelte nei vari file diventano UN solo lavoro, impaginate insieme
/// (la pagina 1 di un file e la pagina 3 di un altro possono stare sullo stesso foglio 2 su 1).
struct GroupJob {
    st: Settings, sheets: Vec<GSheet>, order: Vec<usize>, pos: usize, job: Option<spool::Job>,
    area: (f32, f32, f32), last: Option<(usize, usize, usize, Vec<u8>)>, total: usize, done: usize, cancel: bool,
}

/// "Stampa subito" in attesa: parte dopo tre secondi, cosi' il riepilogo nella finestrella
/// da' il tempo di annullare un tasto schiacciato per sbaglio. Le altre stampe non attendono.
/// L'attesa e l'avviso si tolgono con NON MOSTRARE PIU' nella finestrella o in Impostazioni > Stampa.
struct QuickWait { at: Instant, id: u64 }

// ---------- Invio / Esc / Tab nei dialoghi (stesso comportamento nelle tre varianti) ----------
// Regole comuni:
// - il dialogo si apre col fuoco sul pulsante principale (rosso; Annulla se l'azione
//   principale sarebbe distruttiva, es. chiudere senza salvare): Invio lo attiva subito;
// - se il fuoco e' su un altro controllo, Invio/Spazio attivano quel controllo (egui)
//   e NON anche l'azione principale: niente doppie azioni. In un campo di testo su una
//   riga Invio conferma solo il campo (non stampa/salva); nel multilinea va a capo;
// - senza fuoco su nessun controllo, Invio attiva l'azione principale;
// - Esc annulla/chiude il dialogo in cima; se e' aperto un elenco (stampante, menu)
//   Esc chiude solo l'elenco e Invio sceglie la voce, il dialogo resta aperto;
// - Tab/Maiusc+Tab girano solo dentro il dialogo (primo <-> ultimo controllo),
//   nell'ordine in cui i controlli sono disegnati; il fuoco si vede dal bordo scuro.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Dlg { Pwd, Pall, Cfg, Print, Info, Protect }
#[derive(Default)]
struct DlgFocus {
    seen: Option<Dlg>,                 // dialogo in cima al fotogramma precedente (fuoco iniziale)
    pending: Option<(Dlg, egui::Id)>,  // fuoco da dare al prossimo fotogramma (giro Tab ai bordi)
    frame_focused: Option<egui::Id>,   // fuoco a inizio fotogramma, prima che egui lo sposti
}
struct DlgKeys { enter: bool, esc: bool, tab: i8, focused: Option<egui::Id>, just_opened: bool }

/// Decide Invio/Esc/Tab del dialogo dagli eventi del fotogramma (funzione pura, testata sotto).
/// Invio vale come azione principale solo senza fuoco su un controllo e senza elenchi aperti:
/// altrimenti lo usa gia' il controllo col fuoco (pulsante, campo, elenco) e sarebbe doppio.
fn dlg_decide(events: &[egui::Event], focused: Option<egui::Id>, popup: bool) -> (bool, bool, i8) {
    let (mut enter, mut esc, mut tab) = (false, false, 0i8);
    for e in events {
        if let egui::Event::Key { key, pressed: true, repeat, modifiers, .. } = e {
            let plain = !modifiers.command && !modifiers.ctrl && !modifiers.alt && !modifiers.shift;
            match key {
                // niente ripetizione: tenere premuto Invio/Esc non conferma/annulla due volte
                egui::Key::Enter if plain && !repeat => enter = true,
                egui::Key::Escape if plain && !repeat => esc = true,
                // Ctrl+Tab cambia scheda, non deve anche spostare il fuoco nel dialogo
                egui::Key::Tab if !modifiers.command && !modifiers.ctrl && !modifiers.alt => {
                    tab = if modifiers.shift { -1 } else { 1 };
                }
                _ => {}
            }
        }
    }
    (enter && focused.is_none() && !popup, esc && !popup, if popup { 0 } else { tab })
}

/// Sense clic/trascina senza fuoco da tastiera: aree di trascinamento, pagina e anteprime
/// non devono rubare il Tab (li' il fuoco sarebbe invisibile e Invio non farebbe nulla di chiaro).
fn sense_no_focus(click: bool, drag: bool) -> egui::Sense {
    egui::Sense { click, drag, focusable: false }
}

impl App {
    /// Dialogo in cima: l'ultimo disegnato. Solo lui riceve Invio/Esc/Tab, gli altri sotto no.
    fn top_dlg(&self) -> Option<Dlg> {
        if !self.pending_save.is_empty() { Some(Dlg::Protect) }
        else if self.show_info { Some(Dlg::Info) }
        else if self.pwd.is_some() { Some(Dlg::Pwd) }
        else if self.show_print { Some(Dlg::Print) }
        else if self.show_cfg { Some(Dlg::Cfg) }
        else if self.show_pall { Some(Dlg::Pall) }
        else { None }
    }
    fn dlg_open(&self) -> bool { self.top_dlg().is_some() }

    /// Tasti del dialogo per questo fotogramma; da chiamare prima di disegnarlo.
    fn dlg_keys(&mut self, ctx: &egui::Context, dlg: Dlg) -> DlgKeys {
        let focused = self.dlg_focus.frame_focused;
        // inerte solo se sopra c'e' un altro dialogo; se top_dlg e' None questo dialogo
        // e' comunque aperto (password/testo vengono tolti dallo stato mentre si disegnano)
        if matches!(self.top_dlg(), Some(top) if top != dlg) {
            return DlgKeys { enter: false, esc: false, tab: 0, focused, just_opened: false };
        }
        // giro Tab ai bordi deciso al fotogramma prima: si applica ora, dopo la barra
        // del titolo (che altrimenti ruberebbe il fuoco come primo controllo disegnato)
        if let Some((d, id)) = self.dlg_focus.pending.take() {
            if d == dlg { ctx.memory_mut(|m| m.request_focus(id)); }
        }
        let just_opened = self.dlg_focus.seen != Some(dlg);
        if just_opened { self.dlg_focus.seen = Some(dlg); }
        let popup = ctx.memory(|m| m.any_popup_open());
        let (enter, esc, tab) = ctx.input(|i| dlg_decide(&i.events, focused, popup));
        DlgKeys { enter, esc, tab, focused, just_opened }
    }

    /// Dopo aver disegnato il dialogo: fuoco iniziale sul pulsante principale e giro
    /// Tab ai bordi (dall'ultimo controllo al primo e viceversa, anche senza fuoco).
    fn dlg_finish(&mut self, ctx: &egui::Context, dlg: Dlg, keys: &DlgKeys,
                  first: Option<egui::Id>, last: Option<egui::Id>, initial: Option<egui::Id>) {
        if keys.just_opened {
            if let Some(id) = initial {
                ctx.memory_mut(|m| m.request_focus(id));
                ctx.request_repaint(); // l'anello di fuoco si vede subito
            }
        }
        // Maiusc+Tab in egui sposta il fuoco al fotogramma dopo: senza repaint
        // l'anello resterebbe fermo fino al prossimo movimento del mouse
        if keys.tab < 0 { ctx.request_repaint(); }
        let wrap = if keys.tab > 0 && (keys.focused.is_none() || keys.focused == last) { first }
            else if keys.tab < 0 && (keys.focused.is_none() || keys.focused == first) { last }
            else { None };
        if let Some(id) = wrap {
            self.dlg_focus.pending = Some((dlg, id));
            ctx.request_repaint(); // il fuoco nuovo si deve vedere subito, senza aspettare un altro tasto
        }
    }
}

struct App {
    pdfium: &'static Pdfium, docs: Vec<Doc>, tab: Tab,
    st: Settings, draft: Settings, printers: Vec<String>,
    show_print: bool, prev: usize, pv: Option<(PvKey, egui::TextureHandle)>,
    msg: String, msg_at: Option<Instant>, logo: egui::TextureHandle, fs: bool, show_info: bool, scroll_tab: bool,
    ipc: Option<std::sync::mpsc::Receiver<Ipc>>, started: bool, boot: u8, boot_frames: u8, sel: Option<Sel>, paper: (f32, f32), paper_key: (String, String),
    upd: Option<std::sync::mpsc::Receiver<(String, String)>>, upd_msg: String, upd_url: String,
    inst: Option<std::sync::mpsc::Receiver<InstMsg>>, inst_msg: String, // installazione diretta dell'ultima release
    pwd: Option<PwdAsk>,
    pending_save: Vec<pdfprotect::PendingSave>,
    pv_raw: Option<(RawKey, usize, usize, Vec<u8>)>, pv_gen: u64, last_size: (i32, i32), last_change: Instant,
    pan: bool, search: String, search_hit: Option<(usize, usize)>, search_focus: bool, jump: bool,
    show_cfg: bool, cfg: Settings, cfg_tab: usize,
    show_pall: bool, pa_mode: bool, dlg_focus: DlgFocus, pall_spec: Vec<(u64, String)>, grp_use: bool, drv_seen: String, gjob: Option<GroupJob>,
    over_acc: f32, over_at: Instant, edge: (bool, bool), scroll_reset: Option<bool>, tabs_overflow: bool,
    task: Option<PrintTask>, form_edit: Option<(usize, usize, String, bool)>, pdftask: Option<PdfTask>, tab_drag: Option<usize>, next_id: u64,
    bar_hide: Instant, bar_lit: Instant, // barra a scomparsa su macOS: quando ritirarla e quando e' evidenziata
    cups_open: bool, // opzioni della coda CUPS aperte (si mostrano solo col tasto, macOS/Linux)
    quick_wait: Option<QuickWait>, // "Stampa subito" in attesa dei 3 secondi, con il riepilogo
}

impl App {
    fn new(cc: &eframe::CreationContext, listener: Option<std::net::TcpListener>, init: Vec<PathBuf>) -> Self {
        let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default();
        let lib = Pdfium::pdfium_platform_library_name_at_path(&exe);
        let bind = match Pdfium::bind_to_library(lib).or_else(|_| Pdfium::bind_to_system_library()) {
            Ok(b) => b,
            Err(_) => { err(&if lang::english() { format!("Library {PDFIUM_LIB} not found next to the program. Reinstall it.") } else { format!("Libreria {PDFIUM_LIB} non trovata accanto al programma. Reinstalla il programma.") }); std::process::exit(1) }
        };
        let mut v = egui::Visuals::light();
        v.selection.bg_fill = ACCENT;
        // fuoco da tastiera (Tab) ben visibile: bordo scuro spesso, anche sul pulsante rosso principale
        v.selection.stroke = egui::Stroke::new(2.0_f32, Color32::from_gray(20));
        v.widgets.active.bg_stroke = egui::Stroke::new(2.5_f32, Color32::from_gray(20));
        v.widgets.active.expansion = 2.0;
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, Color32::from_gray(80));
        cc.egui_ctx.set_visuals(v);
        let ic = eframe::icon_data::from_png_bytes(ICON).expect("icona");
        let logo = cc.egui_ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([ic.width as usize, ic.height as usize], &ic.rgba), Default::default());
        let mut printers: Vec<String> = printers::get_printers().into_iter().map(|p| p.name).collect();
        printers.sort_by_key(|p| p.to_lowercase()); // ordine alfabetico
        printers.dedup();
        let mut st = Settings::load();
        lang::set(st.lang); // lingua scelta in Impostazioni
        st.apply_startup(&printers);
        if !printers.contains(&st.printer) {
            st.printer = printers::get_default_printer().map(|p| p.name).or_else(|| printers.first().cloned()).unwrap_or_default();
        }
        let pdfium: &'static Pdfium = Box::leak(Box::new(Pdfium::new(bind))); // vive per tutto il programma: i PDF aperti restano in memoria
        detect_byte_order(pdfium);
        let start_pan = st.start_pan;
        let ipc = listener.map(|l| { let (tx, rx) = std::sync::mpsc::channel(); serve(l, tx, cc.egui_ctx.clone()); rx });
        let mut app = App { pdfium, docs: vec![], tab: Tab::Home, draft: st.clone(), st, printers, show_print: false, prev: 0, pv: None, msg: String::new(), msg_at: None, logo, fs: false, show_info: false, scroll_tab: false, ipc, started: false, boot: 0, boot_frames: 0, sel: None, paper: A4, paper_key: (String::new(), String::new()), pv_raw: None, pv_gen: 0, last_size: (0, 0), last_change: Instant::now(), pan: start_pan, search: String::new(), search_hit: None, search_focus: false, jump: false, show_cfg: false, cfg: Settings::default(), cfg_tab: 0, show_pall: false, pa_mode: false, dlg_focus: DlgFocus::default(), pall_spec: Vec::new(), grp_use: false, drv_seen: String::new(), gjob: None, over_acc: 0.0, over_at: Instant::now(), edge: (true, false), scroll_reset: None, tabs_overflow: false, task: None, form_edit: None, pdftask: None, tab_drag: None, next_id: 1, bar_hide: Instant::now() + Duration::from_secs(3), bar_lit: Instant::now(), upd: None, upd_msg: String::new(), upd_url: String::new(), inst: None, inst_msg: String::new(), pwd: None, pending_save: vec![], cups_open: false, quick_wait: None };
        #[cfg(target_os = "macos")]
        {
            mac_open::attach(cc.egui_ctx.clone());
            for p in mac_open::take() { app.open(p); } // PDF con cui e' stato lanciato dal Finder
        }
        for a in init { app.open(a); }
        app
    }

    /// Sposta una scheda (trascinandola): STAMPA TUTTO stampa le schede nell'ordine in cui sono disposte.
    fn move_tab(&mut self, from: usize, to: usize) {
        if from >= self.docs.len() || to >= self.docs.len() { return; }
        let cur_id = if let Tab::Doc(i) = self.tab { self.docs.get(i).map(|d| d.id) } else { None };
        let d = self.docs.remove(from);
        self.docs.insert(to, d);
        if let Some(id) = cur_id { if let Some(i) = self.docs.iter().position(|d| d.id == id) { self.tab = Tab::Doc(i); } }
        self.sel = None; self.pv = None; self.pv_raw = None; self.show_print = false; self.scroll_tab = true;
    }

    fn toast(&mut self, s: String) { self.msg = s; self.msg_at = Some(Instant::now()); }

    /// Mette in coda un PDF gia' scritto sul temporaneo: la finestra con la spunta
    /// «Proteggi con password» decide poi salvataggio normale o cifrato.
    fn queue_save(&mut self, tmp: PathBuf, dest: PathBuf, success: String, after: pdfprotect::AfterSave) {
        self.pending_save.push(pdfprotect::PendingSave::new(tmp, dest, success, after, lang::english()));
    }

    /// Piccola finestra discreta al salvataggio: spunta «Proteggi con password»
    /// non attiva di partenza, password solo se la si attiva.
    fn protect_window(&mut self, ctx: &egui::Context) {
        if self.pending_save.is_empty() { return; }
        let keys = self.dlg_keys(ctx, Dlg::Protect);
        let mut p = self.pending_save.remove(0);
        let (action, id_first, id_last, id_save) = pdfprotect::draw(ctx, &mut p, keys.enter, keys.esc, ACCENT);
        self.dlg_finish(ctx, Dlg::Protect, &keys, id_first, id_last, id_save);
        match action {
            pdfprotect::ProtectAction::None => self.pending_save.insert(0, p),
            pdfprotect::ProtectAction::Cancel => {
                p.discard();
                self.toast(if lang::english() { "PDF save cancelled".into() } else { "Salvataggio in PDF annullato".into() });
            }
            pdfprotect::ProtectAction::Save => match p.finalize() {
                Ok(protected) => {
                    match p.after {
                        pdfprotect::AfterSave::EditedCopy(di) => if let Some(d) = self.docs.get_mut(di) { d.form_dirty = false; },
                        pdfprotect::AfterSave::FilledCopy(di) => if let Some(d) = self.docs.get_mut(di) { d.form_dirty = false; },
                        pdfprotect::AfterSave::None => {}
                    }
                    let suffix = if protected { if lang::english() { " (password protected)" } else { " (protetto con password)" } } else { "" };
                    self.toast(format!("{}{suffix}", p.success));
                }
                Err(e) => { p.error = Some(e); self.pending_save.insert(0, p); }
            },
        }
    }

    /// Cerca su GitHub la release piu' recente in un thread separato (l'interfaccia resta viva).
    fn check_update(&mut self, ctx: &egui::Context) {
        if self.upd.is_some() { return; }
        self.upd_msg = "Controllo in corso...".to_string();
        self.upd_url.clear();
        let (tx, rx) = std::sync::mpsc::channel();
        self.upd = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(latest_release());
            ctx.request_repaint();
        });
    }

    /// Scarica e installa l'ultima release in un thread separato (l'interfaccia resta viva).
    fn install_update(&mut self, ctx: &egui::Context) {
        if self.inst.is_some() { return; }
        self.inst_msg.clear();
        let (tx, rx) = std::sync::mpsc::channel();
        self.inst = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let step = |m: InstMsg| { let _ = tx.send(m); ctx.request_repaint(); };
            let r = install_latest(&step);
            let _ = tx.send(InstMsg::Done(r));
            ctx.request_repaint();
        });
    }

    fn ensure_chars(&mut self, di: usize, page: usize) {
        if di >= self.docs.len() || self.docs[di].text.contains_key(&page) { return; }
        let v = load_chars(&self.docs[di].pdf, page);
        let d = &mut self.docs[di];
        if d.text.len() >= 20 { d.text.clear(); }
        d.text.insert(page, v);
    }

    /// Testo (minuscolo) di una pagina, per la ricerca.
    fn ensure_ptext(&mut self, di: usize, page: usize) {
        if di >= self.docs.len() || self.docs[di].ptext.contains_key(&page) { return; }
        let v: Vec<char> = self.docs[di].pdf.pages().get(page as u16).ok()
            .and_then(|p| p.text().ok().map(|t| t.all().chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect::<Vec<char>>()))
            .unwrap_or_default();
        self.docs[di].ptext.insert(page, v);
    }

    /// Cerca il risultato successivo/precedente (anche in altre pagine) e porta li' la vista.
    fn search_step(&mut self, di: usize, forward: bool) {
        let q: Vec<char> = self.search.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
        if q.is_empty() { return; }
        let n = self.docs[di].sizes.len();
        let p0 = self.docs[di].cur;
        let from = self.search_hit.filter(|(p, _)| *p == p0).map(|(_, s)| s);
        let mut found = None;
        for k in 0..=n {
            let p = if forward { (p0 + k) % n } else { (p0 + n - k % n) % n };
            self.ensure_ptext(di, p);
            let hits = find_all(&self.docs[di].ptext[&p], &q);
            let pick = if forward { hits.iter().copied().find(|&h| k > 0 || from.map_or(true, |f| h > f)) }
                       else { hits.iter().copied().rev().find(|&h| k > 0 || from.map_or(true, |f| h < f)) };
            if let Some(h) = pick { found = Some((p, h)); break; }
        }
        match found {
            Some((p, h)) => { self.docs[di].cur = p; self.search_hit = Some((p, h)); self.jump = true; }
            None => { let q = self.search.clone(); self.toast(if lang::english() { format!("No match for «{q}»") } else { format!("Nessun risultato per «{q}»") }); }
        }
    }

    fn selected_text(&self) -> Option<String> {
        let s = self.sel.as_ref()?;
        let ch = self.docs.get(s.doc)?.text.get(&s.page)?;
        let (lo, hi) = (s.a.min(s.b), s.a.max(s.b));
        let t: String = ch.get(lo..=hi)?.iter().map(|c| c.c).filter(|c| *c >= ' ' || matches!(*c, '\n' | '\r' | '\t')).collect();
        if t.trim().is_empty() { None } else { Some(t) }
    }

    fn open(&mut self, path: PathBuf) {
        // gia' aperto: passa a quella scheda invece di duplicarla
        if let Some(i) = self.docs.iter().position(|d| d.path == path) { self.tab = Tab::Doc(i); self.scroll_tab = true; return; }
        // se e' in corso una richiesta di password, i file aperti nel frattempo si accodano
        if let Some(p) = self.pwd.as_mut() { p.queue.push(path); return; }
        self.open_with(path, None, Vec::new());
    }

    /// Apre un PDF; se e' protetto da password la chiede nella finestra di dialogo, altrimenti mostra l'errore.
    /// `queue` sono i file aperti mentre era in corso la richiesta di password.
    fn open_with(&mut self, path: PathBuf, password: Option<&'static str>, mut queue: Vec<PathBuf>) {
        match self.pdfium.load_pdf_from_file(&path, password) {
            Ok(pdf) => {
                let sizes: Vec<(f32, f32)> = pdf.pages().iter().map(|p| (p.width().value, p.height().value)).collect();
                if sizes.is_empty() {
                    err(&if lang::english() { format!("Cannot open the file:\n{}", path.display()) } else { format!("Impossibile aprire il file:\n{}", path.display()) });
                } else {
                    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let id = self.next_id; self.next_id += 1;
                    let form = load_form_fields(&pdf);
                    self.docs.push(Doc { id, pdf, form, form_dirty: false, path, name, sizes, cur: 0, zoom: 1.0, fitpage: self.st.fit_page, tex: HashMap::new(), text: HashMap::new(), ptext: HashMap::new(), thumbs: HashMap::new() });
                    self.tab = Tab::Doc(self.docs.len() - 1);
                    self.scroll_tab = true;
                }
            }
            Err(PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError)) => {
                // protetto: solo in questo caso si chiede la password, senza bloccare il resto
                self.pwd = Some(PwdAsk { path, text: String::new(), wrong: password.is_some(), focus: true, queue });
                return;
            }
            Err(_) => err(&format!("Impossibile aprire il file:\n{}", path.display())),
        }
        if !queue.is_empty() { // il file successivo aperto mentre si aspettava la password
            let next = queue.remove(0);
            self.open_with(next, None, queue);
        }
    }

    /// Finestra della password di un PDF protetto: si apre solo quando il file non si apre senza.
    fn pwd_window(&mut self, ctx: &egui::Context) {
        let Some(mut p) = self.pwd.take() else { return };
        let keys = self.dlg_keys(ctx, Dlg::Pwd);
        let (mut open, mut go, mut cancel) = (true, keys.enter, keys.esc);
        let (mut id_first, mut id_last) = (None, None);
        let name = p.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let pos = ctx.screen_rect().center() - Vec2::new(200.0, 120.0);
        egui::Window::new(t("PDF protetto da password", "Password protected PDF")).open(&mut open).collapsible(false).resizable(false).movable(true)
            .default_pos(egui::pos2(pos.x.max(8.0), pos.y.max(8.0))).show(ctx, |ui| {
                ui.set_min_width(400.0);
                ui.label(RichText::new(if lang::english() { format!("The file «{name}» is password protected.") } else { format!("Il file «{name}» e' protetto da password.") }).strong().size(16.0));
                ui.label(t("Inserisci la password per aprirlo.", "Enter the password to open it."));
                ui.add_space(4.0);
                let r = ui.add(egui::TextEdit::singleline(&mut p.text).password(true).hint_text("Password").desired_width(360.0));
                if p.focus { r.request_focus(); p.focus = false; }
                id_first = Some(r.id);
                // Invio nel campo apre; se il fuoco e' su Annulla, Invio annulla e basta (niente doppia azione)
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { go = true; }
                if p.wrong { ui.label(RichText::new(t("Password errata, riprova.", "Wrong password, try again.")).strong().color(ACCENT)); }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.add(Button::new(RichText::new(t("Apri", "Open")).strong().color(Color32::WHITE)).fill(ACCENT).min_size(Vec2::new(110.0, 36.0))).clicked() { go = true; }
                    let r = ui.add(Button::new(t("Annulla", "Cancel")).min_size(Vec2::new(100.0, 36.0)));
                    id_last = Some(r.id);
                    if r.clicked() { cancel = true; }
                });
            });
        self.dlg_finish(ctx, Dlg::Pwd, &keys, id_first, id_last, None);
        if go && !p.text.is_empty() {
            // PdfDocument prende in prestito la password per tutta la sua vita: la stringa resta
            // in memoria (pochi byte) per potere tenere il documento aperto in una scheda
            let path = p.path.clone();
            let pw: &'static str = Box::leak(p.text.clone().into_boxed_str());
            self.pwd = None;
            self.open_with(path.clone(), Some(pw), p.queue);
            // password errata: la finestra resta aperta con il testo digitato, per correggerlo
            if let Some(a) = self.pwd.as_mut() { if a.path == path { a.text = pw.to_string(); a.focus = true; } }
        } else if go {
            p.wrong = true;
            self.pwd = Some(p);
        } else if cancel || !open {
            self.pwd = None;
            if !p.queue.is_empty() { let mut q = p.queue; let next = q.remove(0); self.open_with(next, None, q); }
        } else {
            self.pwd = Some(p);
        }
    }

    fn pick(&mut self) {
        // su Linux i filtri del file dialog distinguono maiuscole/minuscole: servono"pdf" e "PDF"
        if let Some(v) = rfd::FileDialog::new().add_filter("PDF", &["pdf", "PDF"]).set_title(t("Apri PDF", "Open PDF")).pick_files() {
            for p in v { self.open(p); }
        }
    }

    /// Mini anteprima di una pagina per la colonna di sinistra (resa una volta sola, poi in cache).
    fn thumb(&mut self, ctx: &egui::Context, di: usize, page: usize) -> Option<egui::TextureHandle> {
        if let Some(t) = self.docs[di].thumbs.get(&page) { return Some(t.clone()); }
        let (w, h, d) = render(&self.docs[di].pdf, page, 104)?;
        let t = ctx.load_texture("thumb", egui::ColorImage::from_rgba_unmultiplied([w, h], &d), egui::TextureOptions::LINEAR);
        let doc = &mut self.docs[di];
        if doc.thumbs.len() >= 400 { doc.thumbs.clear(); }
        doc.thumbs.insert(page, t.clone());
        Some(t)
    }

    fn get_tex(&mut self, ctx: &egui::Context, di: usize, page: usize, width: i32) -> Option<egui::TextureHandle> {
        if let Some(t) = self.docs[di].tex.get(&(page, width)) { return Some(t.clone()); }
        // mentre ridimensioni o fai zoom mostro la versione gia' pronta (scalata) e rifaccio il rendering a riposo: niente blocchi
        if self.last_change.elapsed() < Duration::from_millis(180) {
            if let Some(t) = self.docs[di].tex.iter().filter(|(k, _)| k.0 == page).min_by_key(|(k, _)| (k.1 - width).abs()).map(|(_, t)| t.clone()) {
                ctx.request_repaint_after(Duration::from_millis(200));
                return Some(t);
            }
        }
        let (w, h, d) = render(&self.docs[di].pdf, page, width)?;
        let t = ctx.load_texture("page", egui::ColorImage::from_rgba_unmultiplied([w, h], &d), egui::TextureOptions::LINEAR);
        let doc = &mut self.docs[di];
        doc.tex.retain(|k, _| k.0 != page);
        if doc.tex.len() >= 6 { doc.tex.clear(); }
        doc.tex.insert((page, width), t.clone());
        Some(t)
    }

    /// Disegna una pagina nell'area di lettura: immagine, selezione del testo col mouse,
    /// evidenziazione della ricerca e menu Copia / Seleziona tutto. `centered` = la pagina
    /// singola viene centrata nella vista (con le pagine affiancate ognuna sta al suo posto).
    /// Restituisce (pagina senza testo selezionabile, richiesta di copiare il testo).
    fn page_view(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, i: usize, page: usize, w: f32, h: f32, centered: bool) -> (bool, bool) {
        let (mut no_text, mut copy_req) = (false, false);
        let mut form_click: Option<usize> = None;
        let bucket = (((w * ctx.pixels_per_point()) as i32).clamp(800, 3200) + 399) / 400 * 400;
        let Some(t) = self.get_tex(ctx, i, page, bucket) else { return (false, false) };
        let (pw, ph) = self.docs[i].sizes[page];
        let empty: Vec<TCh> = Vec::new();
        let loaded = self.docs[i].text.contains_key(&page);
        let chars = self.docs[i].text.get(&page).unwrap_or(&empty);
        let ptext = self.docs[i].ptext.get(&page);
        let sel = &mut self.sel;
        let pan = self.pan;
        let shit = self.search_hit;
        let q: Vec<char> = self.search.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
        let img = egui::Image::new(egui::load::SizedTexture::new(t.id(), Vec2::new(w, h))).sense(sense_no_focus(true, !pan));
        let resp = if centered { ui.vertical_centered(|ui| ui.add(img)).inner } else { ui.add(img) };
        let to_pt = |p: egui::Pos2| ((p.x - resp.rect.min.x) / w * pw, ph - (p.y - resp.rect.min.y) / h * ph);
        let rect_of = |c: &TCh| egui::Rect::from_min_max(
            egui::pos2(resp.rect.min.x + c.r[0] / pw * w, resp.rect.min.y + (ph - c.r[3]) / ph * h),
            egui::pos2(resp.rect.min.x + c.r[2] / pw * w, resp.rect.min.y + (ph - c.r[1]) / ph * h));
        if resp.hovered() {
            if pan { ctx.set_cursor_icon(if ui.input(|i| i.pointer.primary_down()) { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab }); }
            else if !loaded || !chars.is_empty() { ctx.set_cursor_icon(egui::CursorIcon::Text); }
        }
        if !pan {
            if resp.drag_started() {
                if loaded && chars.is_empty() { no_text = true; }
                *sel = resp.interact_pointer_pos().and_then(|p| { let (x, y) = to_pt(p); hit(chars, x, y) }).map(|k| Sel { doc: i, page, a: k, b: k });
            } else if resp.dragged() {
                if let (Some(p), Some(s)) = (resp.interact_pointer_pos(), sel.as_mut()) {
                    let (x, y) = to_pt(p);
                    if let Some(k) = hit(chars, x, y) { s.b = k; }
                }
            } else if resp.clicked() {
                *sel = None;
                if let Some(pos) = resp.interact_pointer_pos() {
                    let (x, y) = to_pt(pos);
                    form_click = self.docs[i].form.iter().position(|f| f.page == page && x >= f.rect[0] && x <= f.rect[2] && y >= f.rect[1] && y <= f.rect[3]);
                }
            }
        }
        // risultati della ricerca (giallo; quello corrente arancione)
        if let (false, Some(tx)) = (q.is_empty(), ptext) {
            let cur_hit = shit.filter(|(p, _)| *p == page).map(|(_, st)| st);
            for st in find_all(tx, &q) {
                let col = if Some(st) == cur_hit { Color32::from_rgba_unmultiplied(255, 140, 0, 150) } else { Color32::from_rgba_unmultiplied(255, 214, 0, 110) };
                for c in chars.iter().skip(st).take(q.len()) { if c.r[2] - c.r[0] >= 0.01 { ui.painter().rect_filled(rect_of(c), 0.0, col); } }
            }
        }
        // testo selezionato
        if let Some(s) = sel.as_ref() {
            let (lo, hi) = (s.a.min(s.b), s.a.max(s.b));
            for c in chars.iter().skip(lo).take(hi + 1 - lo) { if c.r[2] - c.r[0] >= 0.01 { ui.painter().rect_filled(rect_of(c), 0.0, Color32::from_rgba_unmultiplied(51, 144, 255, 90)); } }
        }
        for fld in self.docs[i].form.iter().filter(|f| f.page == page) {
            let fr = egui::Rect::from_min_max(
                egui::pos2(resp.rect.min.x + fld.rect[0] / pw * w, resp.rect.min.y + (ph - fld.rect[3]) / ph * h),
                egui::pos2(resp.rect.min.x + fld.rect[2] / pw * w, resp.rect.min.y + (ph - fld.rect[1]) / ph * h));
            ui.painter().rect_stroke(fr, 0.0, egui::Stroke::new(1.2_f32, Color32::from_rgb(70, 140, 220)));
            if fld.checked && matches!(fld.kind, FormKind::Check | FormKind::Radio) {
                ui.painter().line_segment([fr.min + egui::vec2(2.0, 2.0), fr.max - egui::vec2(2.0, 2.0)], egui::Stroke::new(1.8_f32, Color32::BLACK));
                ui.painter().line_segment([egui::pos2(fr.min.x + 2.0, fr.max.y - 2.0), egui::pos2(fr.max.x - 2.0, fr.min.y + 2.0)], egui::Stroke::new(1.8_f32, Color32::BLACK));
            }
            if fld.kind == FormKind::Choice && !fld.value.is_empty() {
                let fs = (fr.height() * 0.62).clamp(8.0, 22.0);
                let galley = ui.painter().layout_no_wrap(fld.value.clone(), egui::FontId::proportional(fs), Color32::BLACK);
                ui.painter().galley(egui::pos2(fr.min.x + 3.0, fr.center().y - galley.size().y / 2.0), galley, Color32::BLACK);
            }
        }
        resp.context_menu(|ui| {
            if ui.button(lang::t("Copia", "Copy")).clicked() { copy_req = true; ui.close_menu(); }
            if ui.button(lang::t("Seleziona tutto", "Select all")).clicked() {
                let mut it = chars.iter().enumerate().filter(|(_, c)| c.r[2] - c.r[0] > 0.01 && c.r[3] - c.r[1] > 0.01).map(|(k, _)| k);
                if let Some(a) = it.next() { let b = it.last().unwrap_or(a); *sel = Some(Sel { doc: i, page, a, b }); }
                ui.close_menu();
            }
        });
        if let Some(fi) = form_click {
            let fld = self.docs[i].form[fi].clone();
            if matches!(fld.kind, FormKind::Check | FormKind::Radio) {
                let d = &mut self.docs[i];
                if fld.kind == FormKind::Radio { for f in d.form.iter_mut().filter(|f| f.kind == FormKind::Radio) { f.checked = false; } }
                d.form[fi].checked = !fld.checked || fld.kind == FormKind::Radio;
                let f2 = d.form[fi].clone();
                apply_form_value(&mut d.pdf, &f2);
                d.form_dirty = true;
                d.tex.retain(|k, _| k.0 != page);
                self.pv = None; self.pv_raw = None;
            } else {
                self.form_edit = Some((i, fi, fld.value.clone(), true));
            }
        }
        (no_text, copy_req)
    }

    /// Allinea le scelte della finestra di stampa alle preferenze attuali del driver della stampante
    /// scelta (es. stampante impostata in bianco e nero -> "Bianco e nero" gia' selezionato).
    /// Si esegue quando cambia la stampante, non a ogni fotogramma: le scelte fatte a mano restano.
    fn sync_printer_defaults(&mut self) {
        let p = self.draft.printer.clone();
        if p.is_empty() { return; }
        if self.draft.drv_printer != p { self.draft.drv_mode.clear(); self.draft.drv_printer = p.clone(); }
        let d = spool::defaults(&p);
        if let Some(mono) = d.color { self.draft.color = if mono { ColorMode::Gray } else { ColorMode::Color }; }
        if let Some(c) = d.copies { self.draft.copies = c.clamp(1, 99); }
        if let Some(n) = d.nup { if NUPS.contains(&n) { self.draft.nup = n; } }
        self.paper_key = (String::new(), String::new()); // la carta si rilegge dal driver
        self.sync_duplex_from_printer(true);
        self.drv_seen = p;
    }

    /// Allinea il fronte/retro a come e' impostata la stampante: la coda CUPS su macOS/Linux
    /// (valore attivo di `sides`/`Duplex`), il driver su Windows. Cosi' il programma non forza
    /// mai una sola facciata, ne' nella finestra di stampa ne' con «Stampa subito».
    /// `draft` = true aggiorna la finestra di stampa, false le impostazioni di «Stampa subito».
    fn sync_duplex_from_printer(&mut self, draft: bool) {
        let printer = if draft { self.draft.printer.clone() } else { self.st.printer.clone() };
        if printer.is_empty() { return; }
        let d = match spool::duplex_default(&printer) {
            Some(spool::DuplexDefault::Off) => Some(Duplex::Off),
            Some(spool::DuplexDefault::Long) => Some(Duplex::Long),
            Some(spool::DuplexDefault::Short) => Some(Duplex::Short),
            None => None, // la stampante non dichiara il fronte/retro: non si cambia nulla
        };
        if let Some(d) = d {
            if draft { self.draft.duplex = d; } else { self.st.duplex = d; }
        }
    }


    /// Allinea l'elenco delle pagine scelte alle schede aperte (nuove schede: tutte le pagine).
    fn group_sync(&mut self) {
        let gp: Vec<(u64, String)> = self.docs.iter().map(|d| {
            let spec = self.pall_spec.iter().find(|(id, _)| *id == d.id).map(|x| x.1.clone()).unwrap_or_else(|| format!("1-{}", d.sizes.len()));
            (d.id, spec)
        }).collect();
        self.pall_spec = gp;
    }

    /// Pagine scelte per il gruppo (documento + pagina, nell'ordine delle schede).
    fn group_items(&self) -> Vec<(u64, usize)> {
        let mut v = Vec::new();
        for d in self.docs.iter() {
            let spec = self.pall_spec.iter().find(|(id, _)| *id == d.id).map(|x| x.1.as_str()).unwrap_or("");
            for p in spec_pages(spec, d.sizes.len(), d.cur) { v.push((d.id, p)); }
        }
        v
    }

    /// Sezione «Pagine da unire tra schede» della finestra Stampa normale: pagine scelte
    /// scheda per scheda (anche da file diversi) impaginate insieme in un unico lavoro.
    fn group_ui(&mut self, ui: &mut egui::Ui) {
        self.group_sync();
        let names: Vec<(String, usize)> = self.docs.iter().map(|d| (d.name.clone(), d.sizes.len())).collect();
        ui.checkbox(&mut self.grp_use, RichText::new(t("Usa le pagine scelte qui sotto (gruppo)",
            "Use the pages chosen below (group)")).strong().size(14.0));
        ui.label(RichText::new(t("Es. «1» nella prima scheda e «4» nella seconda: con 2 su 1 finiscono sullo stesso foglio. «1-3, 5» · «2x3» = pagina 2 tre volte · vuoto = nessuna pagina.",
            "E.g. «1» in the first tab and «4» in the second: with 2 per sheet they share the sheet. «1-3, 5» · «2x3» = page 2 three times · empty = no pages.")).weak().small());
        ui.add_enabled_ui(self.grp_use, |ui| {
            egui::ScrollArea::vertical().id_salt("grp_files").drag_to_scroll(false).max_height(96.0).auto_shrink([false, true]).show(ui, |ui| {
                for (i, (name, np)) in names.iter().enumerate() {
                    let Some((_, spec)) = self.pall_spec.get_mut(i) else { continue };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}. {}", i + 1, short(name, 26))).size(13.5));
                        ui.label(RichText::new(if lang::english() { format!("({np} p.)") } else { format!("({np} pag.)") }).weak().small());
                        ui.add(egui::TextEdit::singleline(spec).hint_text(t("pagine", "pages")).desired_width(120.0).font(egui::FontId::proportional(14.0)));
                    });
                }
            });
        });
    }

    /// Prepara la stampa a gruppo: `items` sono (id scheda, pagina) nell'ordine voluto. Le pagine
    /// dei vari file vengono impaginate insieme (N su 1) in UN solo lavoro di stampa; con la
    /// stampa poster ognuna viene divisa nei fogli della griglia e resta nello stesso lavoro.
    fn print_group(&mut self, items: Vec<(u64, usize)>) {
        if self.task.is_some() || self.gjob.is_some() || self.pdftask.is_some() { self.toast(t("Stampa gia' in corso", "Printing already in progress").into()); return; }
        if self.st.printer.is_empty() { err(t("Nessuna stampante selezionata", "No printer selected")); return; }
        if items.is_empty() { self.toast(t("Nessuna pagina selezionata per il gruppo", "No pages selected for the group").into()); return; }
        let st = self.st.clone();
        let nup = st.nup.max(1) as usize;
        // Con la stampa poster ogni pagina scelta viene ingrandita e divisa nei fogli della griglia:
        // le pagine dei vari file restano impaginate insieme, ognuna sui suoi riquadri.
        let sheets: Vec<GSheet> = if st.poster {
            let per = st.poster_tiles();
            items.iter().flat_map(|&(id, p)| (0..per).map(move |tile| GSheet { items: vec![(id, p)], tile })).collect()
        } else {
            items.chunks(nup).map(|c| GSheet { items: c.to_vec(), tile: 0 }).collect()
        };
        let c = st.copies.max(1) as usize;
        let order: Vec<usize> = if st.collate {
            (0..c).flat_map(|_| 0..sheets.len()).collect()
        } else {
            (0..sheets.len()).flat_map(|s| std::iter::repeat(s).take(c)).collect()
        };
        let total = order.len();
        self.gjob = Some(GroupJob { st, sheets, order, pos: 0, job: None, area: (595.0, 842.0, 72.0), last: None, total, done: 0, cancel: false });
    }

    /// Un passo della stampa a gruppo (un foglio per volta, come la stampa normale).
    fn group_step(&mut self, ctx: &egui::Context) {
        let Some(mut g) = self.gjob.take() else { return };
        if g.cancel {
            if let Some(j) = g.job.as_mut() { j.abort(); }
            self.toast(t("Stampa del gruppo annullata", "Group printing cancelled").into());
            return;
        }
        match self.group_advance(&mut g) {
            Ok(true) => { self.gjob = Some(g); ctx.request_repaint(); }
            Ok(false) => {
                let (p, n) = (g.st.printer.clone(), g.sheets.len());
                self.toast(if lang::english() { format!("Group sent to «{p}» ({n} sheets in a single job)") } else { format!("Gruppo inviato a «{p}» ({n} fogli in un solo lavoro)") });
            }
            Err(e) => { if let Some(j) = g.job.as_mut() { j.abort(); } err(&e); }
        }
    }

    fn group_advance(&self, g: &mut GroupJob) -> Result<bool, String> {
        if g.job.is_none() { // un solo lavoro per tutto il gruppo
            let dm = job_dm(&g.st);
            let job = spool::Job::new(&g.st.printer, "PDF Reader CP - gruppo", dm.as_deref())
                .or_else(|e| if dm.is_some() { spool::Job::new(&g.st.printer, "PDF Reader CP - gruppo", None) } else { Err(e) })?;
            g.area = job.area(); g.job = Some(job); g.pos = 0; g.last = None;
            return Ok(true);
        }
        if g.pos < g.order.len() {
            let s = g.order[g.pos];
            if g.last.as_ref().map(|l| l.0) != Some(s) {
                let (aw, ah, _) = g.area;
                // le schede chiuse nel frattempo vengono saltate; il foglio si compone con quelle rimaste
                let sh = &g.sheets[s];
                let items: Vec<(usize, usize)> = sh.items.iter()
                    .filter_map(|&(id, p)| self.docs.iter().position(|d| d.id == id).map(|di| (di, p)))
                    .collect();
                if items.is_empty() { g.pos += 1; return Ok(true); }
                let made = if g.st.poster {
                    // stampa poster: questo foglio e' un riquadro della pagina ingrandita
                    let (cols, _rows) = g.st.poster_grid();
                    compose_poster(&self.docs[items[0].0], items[0].1, (aw, ah), &g.st, 300.0 / 72.0, true, sh.tile % cols, sh.tile / cols)
                } else {
                    compose_group(&self.docs, &items, (aw, ah), &g.st, 300.0 / 72.0, true, None)
                };
                #[allow(unused_mut)] // `b` serve mutabile solo su Windows (RGBA -> BGRA)
                let (w, h, mut b) = made.ok_or(t("Rendering della pagina non riuscito", "Page rendering failed"))?;
                #[cfg(windows)]
                for q in b.chunks_exact_mut(4) { q.swap(0, 2); }
                g.last = Some((s, w, h, b));
            }
            if let (Some(l), Some(job)) = (g.last.as_ref(), g.job.as_ref()) {
                let (aw, ah, dpi) = g.area;
                let f = dpi / 72.0;
                job.page(&l.3, l.1 as i32, l.2 as i32, 0, 0, (aw * f) as i32, (ah * f) as i32);
            }
            g.pos += 1; g.done += 1;
            return Ok(true);
        }
        g.job = None; // chiude il lavoro: il gruppo va in coda alla stampante tutto insieme
        Ok(false)
    }

    /// Avvia la stampa delle schede indicate (nell'ordine dato). `all_pages` = true: tutte le pagine di ogni scheda (STAMPA TUTTO).
    fn print_docs(&mut self, idx: &[usize], all_pages: bool) {
        if self.task.is_some() || self.pdftask.is_some() { self.toast(t("Stampa gia' in corso", "Printing already in progress").into()); return; }
        if self.st.printer.is_empty() { err(t("Nessuna stampante selezionata", "No printer selected")); return; }
        let mut st = self.st.clone();
        if all_pages { st.sel = PageSel::All; }
        let ids: Vec<u64> = idx.iter().filter_map(|&i| self.docs.get(i).map(|d| d.id)).collect();
        if ids.is_empty() { return; }
        let nup = st.nup.max(1) as usize;
        let c = st.copies.max(1) as usize;
        let total: usize = ids.iter().filter_map(|id| self.docs.iter().find(|d| d.id == *id))
            .map(|d| ((pages_for(&st, d.cur, d.sizes.len()).len() + nup - 1) / nup) * c * st.poster_tiles()).sum();
        self.task = Some(PrintTask { ids, st, di: 0, job: None, sheets: vec![], order: vec![], pos: 0, area: (595.0, 842.0, 72.0), last: None, total, done: 0, cancel: false });
    }

    /// Un passo del lavoro di stampa. Quando finisce, il lavoro e' in coda nella stampante e il cerchio di caricamento sparisce.
    fn print_step(&mut self, ctx: &egui::Context) {
        let Some(mut t) = self.task.take() else { return };
        if t.cancel {
            if let Some(j) = t.job.as_mut() { j.abort(); }
            self.toast(lang::t("Stampa annullata", "Printing cancelled").into());
            return;
        }
        match self.advance(&mut t) {
            Ok(true) => { self.task = Some(t); ctx.request_repaint(); }
            Ok(false) => { let (p, n) = (t.st.printer.clone(), t.ids.len()); self.toast(if lang::english() { format!("Job sent to «{p}» ({n} tabs queued)") } else { format!("Lavoro inviato a «{p}» ({n} schede in coda)") }); }
            Err(e) => { if let Some(j) = t.job.as_mut() { j.abort(); } err(&e); }
        }
    }

    /// Esegue un'unita' di lavoro: apre il lavoro di una scheda, oppure invia un foglio, oppure chiude il lavoro (che va in coda).
    fn advance(&self, t: &mut PrintTask) -> Result<bool, String> {
        if t.job.is_none() { // apri la scheda successiva
            if t.di >= t.ids.len() { return Ok(false); }
            let Some(d) = self.docs.iter().find(|d| d.id == t.ids[t.di]) else { t.di += 1; return Ok(true); }; // scheda chiusa nel frattempo
            let pages = pages_for(&t.st, d.cur, d.sizes.len());
            if pages.is_empty() { return Err(if lang::english() { format!("No page to print in {}", d.name) } else { format!("Nessuna pagina da stampare in {}", d.name) }); }
            let nup = t.st.nup.max(1) as usize;
            let per = t.st.poster_tiles(); // con il poster ogni pagina occupa piu' fogli
            t.sheets = pages.chunks(nup).flat_map(|c| (0..per).map(move |_| c.to_vec())).collect();
            let (c, ns) = (t.st.copies.max(1) as usize, t.sheets.len());
            t.order = if t.st.collate { (0..c).flat_map(|_| 0..ns).collect() } else { (0..ns).flat_map(|s| std::iter::repeat(s).take(c)).collect() };
            let dm = job_dm(&t.st);
            let job = spool::Job::new(&t.st.printer, &d.name, dm.as_deref()).or_else(|e| if dm.is_some() { spool::Job::new(&t.st.printer, &d.name, None) } else { Err(e) })?;
            t.area = job.area(); t.pos = 0; t.last = None; t.job = Some(job);
            return Ok(true);
        }
        if t.pos < t.order.len() { // invia un foglio
            let Some(d) = self.docs.iter().find(|d| d.id == t.ids[t.di]) else {
                if let Some(j) = t.job.as_mut() { j.abort(); }
                t.job = None; t.di += 1; return Ok(true);
            };
            let s = t.order[t.pos];
            if t.last.as_ref().map(|l| l.0) != Some(s) {
                let (aw, ah, _) = t.area;
                #[allow(unused_mut)] // `b` serve mutabile solo su Windows (RGBA -> BGRA)
                let (w, h, mut b) = if t.st.poster {
                    let (cols, _rows) = t.st.poster_grid();
                    let tile = s % t.st.poster_tiles();
                    compose_poster(d, t.sheets[s][0], (aw, ah), &t.st, 300.0 / 72.0, true, tile % cols, tile / cols)
                } else {
                    compose(&self.pdfium, d, &t.sheets[s], (aw, ah), &t.st, 300.0 / 72.0, true)
                }.ok_or(lang::t("Rendering della pagina non riuscito", "Page rendering failed"))?;
                #[cfg(windows)]
                for q in b.chunks_exact_mut(4) { q.swap(0, 2); } // RGBA -> BGRA per GDI (su macOS/Linux resta RGBA per il PNG)
                t.last = Some((s, w, h, b));
            }
            if let (Some(l), Some(job)) = (t.last.as_ref(), t.job.as_ref()) {
                let (aw, ah, dpi) = t.area;
                let f = dpi / 72.0;
                job.page(&l.3, l.1 as i32, l.2 as i32, 0, 0, (aw * f) as i32, (ah * f) as i32);
            }
            t.pos += 1; t.done += 1;
            return Ok(true);
        }
        t.job = None; // chiude il lavoro: la scheda e' in coda nella stampante
        t.di += 1;
        Ok(true)
    }

    /// Salva in PDF quello che la finestra Stampa stamperebbe (stesse pagine, N su 1, poster,
    /// colore e luminosita'), senza mandare nulla alla stampante. Le copie non contano: il PDF
    /// contiene una copia sola. Il file lo si sceglie con la finestra di salvataggio del sistema.
    fn pdf_start(&mut self, all: bool) {
        if self.task.is_some() || self.gjob.is_some() || self.pdftask.is_some() {
            self.toast(t("Stampa o salvataggio gia' in corso", "Printing or saving already in progress").into());
            return;
        }
        let st = self.draft.clone();
        let ids: Vec<u64> = if all { self.docs.iter().map(|d| d.id).collect() } else {
            match self.tab { Tab::Doc(i) => self.docs.get(i).map(|d| vec![d.id]).unwrap_or_default(), _ => vec![] }
        };
        if ids.is_empty() { return; }
        let nome = if ids.len() > 1 { if lang::english() { "documents".to_string() } else { "documenti".to_string() } } else {
            self.docs.iter().find(|d| d.id == ids[0]).and_then(|d| d.path.file_stem().map(|s| s.to_string_lossy().to_string())).unwrap_or_default()
        };
        let mut dlg = rfd::FileDialog::new().add_filter("PDF", &["pdf", "PDF"]).set_title(t("Salva in PDF", "Save as PDF"))
            .set_file_name(format!("{nome} (PDF Reader CP).pdf"));
        if let Some(dir) = self.docs.iter().find(|d| d.id == ids[0]).and_then(|d| d.path.parent()) { dlg = dlg.set_directory(dir); }
        let Some(mut path) = dlg.save_file() else { return };
        if path.extension().map_or(true, |e| !e.eq_ignore_ascii_case("pdf")) { path.set_extension("pdf"); }
        // Testo selezionabile (predefinito): le pagine originali vengono copiate nel nuovo PDF,
        // senza rasterizzarle, quindi testo, font e immagini restano quelli del file di partenza.
        // Il PDF vettoriale copia le pagine originali, quindi non puo' portarsi dietro le regolazioni:
        // con bianco e nero, luminosita', contrasto, colori o inversione il PDF e' un'immagine (300 dpi),
        // altrimenti il file salvato non mostrerebbe quello che si vede nell'anteprima.
        let tone_on = st.bright != 0 || st.contrast != 0 || st.satur != 0 || st.invert || st.color == ColorMode::Gray;
        if st.pdf_text && !tone_on && st.nup == 1 && !st.poster && st.scale != ScaleMode::Custom {
            let tmp = pdfprotect::tmp_path(&path);
            match self.pdf_vector(&ids, &st, &tmp) {
                Ok(np) => {
                    let nome = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let msg = if lang::english() { format!("PDF saved with the original pages: {nome} ({np} pages)") } else { format!("PDF salvato con le pagine originali: {nome} ({np} pagine)") };
                    self.queue_save(tmp, path, msg, pdfprotect::AfterSave::None);
                }
                Err(e) => { let _ = std::fs::remove_file(&tmp); err(&e); }
            }
            return;
        }
        // fogli da comporre: le stesse pagine della finestra di stampa
        let nup = st.nup.max(1) as usize;
        let (cols, rows) = st.poster_grid();
        let mut jobs: Vec<(Vec<(u64, usize)>, usize)> = vec![];
        for d in self.docs.iter() {
            if !ids.contains(&d.id) { continue; }
            let pages = pages_for(&st, d.cur, d.sizes.len());
            if pages.is_empty() { continue; }
            if st.poster {
                for p in pages { for tile in 0..cols * rows { jobs.push((vec![(d.id, p)], tile)); } }
            } else {
                for chunk in pages.chunks(nup) { jobs.push((chunk.iter().map(|&p| (d.id, p)).collect(), 0)); }
            }
        }
        if jobs.is_empty() { err(t("Nessuna pagina da salvare", "No page to save")); return; }
        let title = if ids.len() > 1 { "PDF Reader CP".to_string() }
            else { self.docs.iter().find(|d| d.id == ids[0]).map(|d| d.name.clone()).unwrap_or_default() };
        let total = jobs.len();
        self.pdftask = Some(PdfTask { jobs, st, path, title, pos: 0, area: self.paper, out: Vec::new(), total, done: 0, cancel: false });
    }

    /// Un foglio per fotogramma: compone il foglio come per la stampa e lo comprime per il PDF;
    /// quando ci sono tutti i fogli scrive il file (l'interfaccia resta viva durante il lavoro).
    fn pdf_step(&mut self, ctx: &egui::Context) {
        let Some(mut p) = self.pdftask.take() else { return };
        if p.cancel {
            self.toast(t("Salvataggio in PDF annullato", "PDF save cancelled").into());
            return;
        }
        // le schede chiuse nel frattempo vengono saltate (il foglio non si puo' piu' comporre)
        while p.pos < p.total && p.jobs[p.pos].0.iter().all(|(id, _)| !self.docs.iter().any(|d| d.id == *id)) { p.pos += 1; }
        if p.pos >= p.total { self.finish_pdf(p); return; }
        let (items_id, tile) = { let j = &p.jobs[p.pos]; (j.0.clone(), j.1) };
        let items: Vec<(usize, usize)> = items_id.iter()
            .filter_map(|&(id, pg)| self.docs.iter().position(|d| d.id == id).map(|di| (di, pg))).collect();
        if items.is_empty() { p.pos += 1; self.pdftask = Some(p); ctx.request_repaint(); return; }
        let ppp = 300.0 / 72.0; // come la stampa: 300 dpi
        let (aw, ah) = p.area;
        // con il poster i fogli sono ritagli di una pagina ingrandita: il livello di testo
        // resta solo nella composizione normale (per il poster il PDF e' come la stampa)
        let mut lay = Layout::default();
        let made = if p.st.poster {
            let (cols, _rows) = p.st.poster_grid();
            compose_poster(&self.docs[items[0].0], items[0].1, (aw, ah), &p.st, ppp, true, tile % cols, tile / cols)
        } else {
            compose_group(&self.docs, &items, (aw, ah), &p.st, ppp, true, Some(&mut lay))
        };
        let Some((w, h, b)) = made else {
            err(t("Rendering della pagina non riuscito", "Page rendering failed"));
            return;
        };
        let text = if p.st.poster { Vec::new() } else { sheet_glyphs(&self.docs, &lay) };
        let data = pdfsave::encode(&b, w, h);
        p.out.push(pdfsave::Sheet { w, h, wpt: w as f32 / ppp, hpt: h as f32 / ppp, data, text });
        p.done += 1;
        p.pos += 1;
        if p.pos < p.total { self.pdftask = Some(p); ctx.request_repaint(); return; }
        self.finish_pdf(p);
    }

    /// Salva in PDF copiando le pagine originali (nessuna rasterizzazione): testo, font e immagini
    /// restano quelli del PDF, il file e' leggero e il testo si seleziona, si copia e si cerca.
    /// Rispetta intervallo pagine, "Tutto tranne" e ordine delle schede; le pagine non vengono
    /// scalate ne' ritoccate (per questo si usa solo con 1 pagina per foglio e senza poster).
    fn pdf_vector(&self, ids: &[u64], st: &Settings, path: &std::path::Path) -> Result<usize, String> {
        let mut dest = self.pdfium.create_new_pdf().map_err(|e| format!("{}: {e}", t("Creazione del PDF non riuscita", "Could not create the PDF")))?;
        let mut jobs: Vec<(&Doc, usize)> = Vec::new(); // (documento, pagina), nell'ordine voluto
        for &id in ids {
            let Some(d) = self.docs.iter().find(|d| d.id == id) else { continue };
            for p in pages_for(st, d.cur, d.sizes.len()) { jobs.push((d, p)); }
        }
        if jobs.is_empty() { return Err(t("Nessuna pagina da salvare", "No page to save").into()); }
        let font = dest.fonts_mut().helvetica();
        for (d, p) in &jobs {
            let at = dest.pages().len();
            dest.pages_mut().copy_page_range_from_document(&d.pdf, *p as u16..=*p as u16, at)
                .map_err(|e| format!("{}: {e}", t("Copia della pagina non riuscita", "Could not copy the page")))?;
            if d.form_dirty {
                if let Ok(mut page) = dest.pages_mut().get(at) {
                    stamp_form_values(&mut page, &dest, font, &d.form, *p);
                }
            }
        }
        dest.save_to_file(path).map_err(|e| format!("{} «{}»: {e}", t("Non riesco a scrivere", "Cannot write"), path.display()))?;
        Ok(jobs.len())
    }

    /// Chiude il salvataggio: scrive il file scelto e lo dice all'utente.
    fn finish_pdf(&mut self, p: PdfTask) {
        let path = p.path.clone();
        if p.out.is_empty() {
            err(t("Nessuna pagina da salvare", "No page to save"));
            return;
        }
        // sul temporaneo: la destinazione viene sostituita solo dopo la finestra
        // con la spunta «Proteggi con password» (annullando resta intatta)
        let tmp = pdfprotect::tmp_path(&path);
        match pdfsave::write(&tmp, &p.title, &p.out) {
            Ok(()) => {
                let msg = if lang::english() { format!("PDF saved: {} ({} pages)", path.display(), p.out.len()) } else { format!("PDF salvato: {} ({} pagine)", path.display(), p.out.len()) };
                self.queue_save(tmp, path, msg, pdfprotect::AfterSave::None);
            }
            Err(e) => { let _ = std::fs::remove_file(&tmp); err(&e); }
        }
    }


    /// UNISCI IN PDF: le pagine scelte dalle varie schede (gruppo) in un nuovo PDF,
    /// un foglio composto per pagina, con le stesse impostazioni della stampa
    /// (N su 1, scala/spostamento personalizzati, colore). Le copie vengono ripetute
    /// come in stampa. Nessuna stampa viene inviata; scrittura atomica.
    fn save_group_pdf(&mut self, items: Vec<(u64, usize)>) {
        if self.task.is_some() || self.gjob.is_some() || self.pdftask.is_some() {
            self.toast(t("Stampa o salvataggio gia' in corso", "Printing or saving already in progress").into());
            return;
        }
        if items.is_empty() { self.toast(t("Nessuna pagina scelta da unire in PDF", "No pages chosen to merge into a PDF").into()); return; }
        let st = self.st.clone();
        let mut dlg = rfd::FileDialog::new().add_filter("PDF", &["pdf", "PDF"])
            .set_title(t("Unisci le pagine scelte in un PDF", "Merge the chosen pages into a PDF"))
            .set_file_name(t("Pagine unite (PDF Reader CP).pdf", "Merged pages (PDF Reader CP).pdf"));
        if let Some(dir) = items.first().and_then(|(id, _)| self.docs.iter().find(|d| d.id == *id)).and_then(|d| d.path.parent()) {
            dlg = dlg.set_directory(dir);
        }
        let Some(mut path) = dlg.save_file() else { return };
        if path.extension().map_or(true, |e| !e.eq_ignore_ascii_case("pdf")) { path.set_extension("pdf"); }
        // testo selezionabile: pagine originali copiate, solo quando il foglio composto
        // coincide con la pagina originale (1 su 1, niente poster/scala/toni)
        let tone_on = st.bright != 0 || st.contrast != 0 || st.satur != 0 || st.invert || st.color == ColorMode::Gray;
        if st.pdf_text && !tone_on && st.nup == 1 && !st.poster && st.scale != ScaleMode::Custom {
            let tmp = pdfprotect::tmp_path(&path);
            match self.pdf_vector_items(&items, &st, &tmp) {
                Ok(np) => {
                    let nome = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let msg = if lang::english() { format!("Merged PDF saved with selectable text: {nome} ({np} pages)") }
                        else { format!("PDF unito salvato con testo selezionabile: {nome} ({np} pagine)") };
                    self.queue_save(tmp, path, msg, pdfprotect::AfterSave::None);
                }
                Err(e) => { let _ = std::fs::remove_file(&tmp); err(&e); }
            }
            return;
        }
        let nup = st.nup.max(1) as usize;
        let (cols, rows) = st.poster_grid();
        let sheets: Vec<(Vec<(u64, usize)>, usize)> = if st.poster {
            items.iter().flat_map(|&(id, p)| (0..cols * rows).map(move |tile| (vec![(id, p)], tile))).collect()
        } else {
            items.chunks(nup).map(|c| (c.to_vec(), 0)).collect()
        };
        if sheets.is_empty() { return; }
        let c = st.copies.max(1) as usize;
        let order: Vec<usize> = if st.collate { (0..c).flat_map(|_| 0..sheets.len()).collect() }
            else { (0..sheets.len()).flat_map(|i| std::iter::repeat(i).take(c)).collect() };
        let jobs: Vec<(Vec<(u64, usize)>, usize)> = order.iter().map(|&i| sheets[i].clone()).collect();
        let total = jobs.len();
        self.pdftask = Some(PdfTask { jobs, st, path, title: "PDF Reader CP".to_string(), pos: 0, area: self.paper, out: Vec::new(), total, done: 0, cancel: false });
    }

    /// Unione vettoriale: copia le pagine originali scelte (anche da file diversi)
    /// nell'ordine del gruppo, ripetendo le copie come in stampa. Scrittura atomica.
    fn pdf_vector_items(&self, items: &[(u64, usize)], st: &Settings, path: &std::path::Path) -> Result<usize, String> {
        let mut dest = self.pdfium.create_new_pdf().map_err(|e| format!("{}: {e}", t("Creazione del PDF non riuscita", "Could not create the PDF")))?;
        let c = st.copies.max(1) as usize;
        let order: Vec<usize> = if st.collate { (0..c).flat_map(|_| 0..items.len()).collect() }
            else { (0..items.len()).flat_map(|i| std::iter::repeat(i).take(c)).collect() };
        if order.is_empty() { return Err(t("Nessuna pagina da unire", "No pages to merge").into()); }
        for &k in &order {
            let (id, p) = items[k];
            let Some(d) = self.docs.iter().find(|d| d.id == id) else { continue };
            let at = dest.pages().len();
            dest.pages_mut().copy_page_range_from_document(&d.pdf, p as u16..=p as u16, at)
                .map_err(|e| format!("{}: {e}", t("Copia della pagina non riuscita", "Could not copy the page")))?;
        }
        dest.save_to_file(path).map_err(|e| format!("{} «{}»: {e}", t("Non riesco a scrivere", "Cannot write"), path.display()))?;
        Ok(order.len())
    }

    /// Anteprima reale del primo foglio composto del gruppo (finestra STAMPA TUTTO):
    /// si ricompone solo quando cambiano pagine scelte o impostazioni rilevanti.

    /// Azione del menu File > Condividi… sulla scheda attiva (file originale).
    fn share_current(&mut self, act: share::Act, ctx: &egui::Context) {
        let Some(di) = (if let Tab::Doc(i) = self.tab { Some(i) } else { None }) else {
            self.toast(t("Apri prima un PDF da condividere", "Open a PDF to share first").into()); return;
        };
        let Some(path) = self.docs.get(di).map(|d| d.path.clone()) else { return };
        match share::run(act, &path, "", ctx, lang::english()) {
            Ok(m) => self.toast(m),
            Err(e) => err(&e),
        }
    }

    /// STAMPA TUTTO: tutte le schede aperte (ognuna per intero), in sequenza, con un solo messaggio di conferma.
    fn print_all(&mut self) {
        if !self.docs.is_empty() { self.show_pall = true; }
    }

    /// STAMPA TUTTO semplificata: copie in sezione separata e sobria, riepilogo breve, conferma.
    fn pall_window(&mut self, ctx: &egui::Context) {
        // Visione semplice e sobria (correzione Jos 24 dic): niente gruppo/unione qui,
        // quella sta nella finestra Stampa normale. Caratteri moderati, copie in una
        // sezione separata ma senza esagerare.
        let n = self.docs.len();
        if n == 0 { self.show_pall = false; return; }
        let keys = self.dlg_keys(ctx, Dlg::Pall);
        let (mut open, mut go, mut one, mut change, mut cancel) =
            (true, keys.enter, false, false, keys.esc);
        let (mut id_first, mut id_last, mut id_def) = (None, None, None);
        let scr = ctx.screen_rect();
        let win_w = (scr.width() - 16.0).clamp(560.0, 700.0);
        egui::Window::new(t("STAMPA TUTTO", "PRINT ALL")).open(&mut open).collapsible(false).resizable(true).movable(true)
            .default_width(win_w).min_width(540.0)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_min_width(win_w - 24.0);
            {
                let s = ui.style_mut();
                s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.5));
                s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.5));
                s.spacing.button_padding = Vec2::new(12.0, 6.0);
                s.spacing.interact_size.y = 28.0;
            }
            ui.spacing_mut().item_spacing.y = 6.0;
            // valori ricalcolati a ogni fotogramma: le copie aggiornano subito il totale
            let c = self.st.copies.max(1);
            let nup = if self.st.poster { 1 } else { self.st.nup.max(1) as usize };
            let pagine: usize = self.docs.iter().map(|d| d.sizes.len()).sum();
            let fogli: usize = self.docs.iter().map(|d| ((d.sizes.len() + nup - 1) / nup) * self.st.poster_tiles()).sum();
            let colore = match self.st.color {
                ColorMode::Color => t("Colori", "Color"),
                ColorMode::Auto => t("Automatico", "Auto"),
                ColorMode::Gray => t("Bianco e nero", "Black and white"),
            };
            let stampante = if self.st.printer.is_empty() { t("(nessuna)", "(none)").to_string() } else { self.st.printer.clone() };
            let scala_txt = if self.st.poster {
                let (pc, pr) = self.st.poster_grid();
                if lang::english() { format!("Poster {pc} x {pr}") } else { format!("Poster {pc} × {pr}") }
            } else { match self.st.scale {
                ScaleMode::Fit => t("Adatta alla pagina", "Fit to page").to_string(),
                ScaleMode::Actual => t("Dimensioni reali (100%)", "Actual size (100%)").to_string(),
                ScaleMode::Custom => if lang::english() {
                    format!("Custom {}% · shift X {:+.0} mm, Y {:+.0} mm", self.st.pct.clamp(10, 400), self.st.shift_x, self.st.shift_y)
                } else {
                    format!("Personalizzata {}% · spostamento X {:+.0} mm, Y {:+.0} mm", self.st.pct.clamp(10, 400), self.st.shift_x, self.st.shift_y)
                },
            } };
            ui.label(RichText::new(t("Stampare tutte le schede aperte con le impostazioni attuali?",
                "Print all open tabs with the current settings?")).strong().size(17.0));
            // ===== Copie a sinistra, TOTALE FOGLI grande a destra (correzione Jos 19:00) =====
            egui::Frame::group(ui.style()).fill(Color32::from_rgb(253, 242, 242))
                .stroke(egui::Stroke::new(2.0_f32, ACCENT)).inner_margin(egui::Margin::same(10.0)).show(ui, |ui| {
                ui.set_min_width(win_w - 48.0);
                ui.horizontal_top(|ui| {
                    // ---- sinistra: numero di copie ----
                    ui.vertical(|ui| {
                        ui.set_width(372.0);
                        ui.label(RichText::new(t("COPIE CHE STANNO PER ESSERE STAMPATE", "COPIES ABOUT TO BE PRINTED")).strong().size(15.0).color(ACCENT));
                        ui.horizontal(|ui| {
                            let r = ui.add(Button::new(RichText::new("−").strong().size(22.0)).min_size(Vec2::splat(44.0)));
                            id_first = Some(r.id);
                            if r.on_hover_text(t("Una copia in meno", "One copy less")).clicked() {
                                self.st.copies = self.st.copies.saturating_sub(1).max(1); self.st.save();
                            }
                            ui.label(RichText::new(format!("{c}")).strong().size(32.0).color(ACCENT));
                            if ui.add(Button::new(RichText::new("+").strong().size(22.0)).min_size(Vec2::splat(44.0)))
                                .on_hover_text(t("Una copia in più", "One more copy")).clicked() {
                                self.st.copies = (self.st.copies + 1).min(99); self.st.save();
                            }
                            ui.label(RichText::new(if c == 1 { t("copia per ogni file", "copy of each file") }
                                else { t("copie per ogni file", "copies of each file") }).size(15.0));
                            let mut typed = self.st.copies;
                            if ui.add(egui::DragValue::new(&mut typed).range(1..=99)).changed() {
                                self.st.copies = typed.clamp(1, 99); self.st.save();
                            }
                        });
                        if c > 1 {
                            ui.label(RichText::new(if lang::english() { format!("⚠ Warning: {c} copies of each file will be printed.") }
                                else { format!("⚠ Attenzione: verranno stampate {c} copie di ogni file.") }).strong().size(14.5).color(ACCENT));
                        }
                    });
                    // ---- destra: totale fogli, numero ben piu' grande ----
                    ui.vertical(|ui| {
                        ui.set_width(238.0);
                        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                            ui.label(RichText::new(t("TOTALE FOGLI", "TOTAL SHEETS")).strong().size(15.0).color(ACCENT));
                            ui.label(RichText::new(format!("{}", fogli * c as usize)).strong().size(46.0).color(ACCENT));
                            ui.label(RichText::new(if lang::english() { format!("{fogli} sheets per copy × {c} {}", if c == 1 { "copy" } else { "copies" }) }
                                else { format!("{fogli} fogli per copia × {c} {}", if c == 1 { "copia" } else { "copie" }) }).weak().size(13.5));
                        });
                    });
                });
            });
            // ===== Riepilogo breve =====
            ui.group(|ui| {
                ui.set_min_width(win_w - 44.0);
                ui.label(if lang::english() { format!("Open tabs: {n} · Pages in all tabs: {pagine}") }
                    else { format!("Schede aperte: {n} · Pagine in tutte le schede: {pagine}") });
                if self.st.poster {
                    let (pc, pr) = self.st.poster_grid();
                    ui.label(if lang::english() { format!("Sheets per copy: {fogli} (poster {pc} x {pr})") }
                        else { format!("Fogli per copia: {fogli} (poster {pc} × {pr})") });
                } else {
                    ui.label(if lang::english() { format!("Sheets per copy: {fogli} · {nup} {} per sheet", if nup == 1 { "page" } else { "pages" }) }
                        else { format!("Fogli per copia: {fogli} · {nup} {} per foglio", if nup == 1 { "pagina" } else { "pagine" }) });
                }
                ui.label(format!("{}: {stampante}", t("Stampante", "Printer")));
                ui.label(format!("{}: {colore}{}", t("Colore", "Color"),
                    if self.st.invert { t(" · colori invertiti (negativo)", " · colours inverted (negative)") } else { "" }));
                ui.label(format!("{}: {scala_txt}", t("Ingrandimento", "Scale")));
                ui.horizontal_wrapped(|ui| {
                    let two = self.st.nup == 2 && !self.st.poster;
                    let mut b = Button::new(RichText::new(if two { t("Affiancate (2 su 1): attiva", "Side by side (2 per sheet): on") }
                            else { t("Affianca 2 pagine (2 su 1)", "Put 2 pages side by side (2 per sheet)") }).size(14.5)
                        .color(if two { Color32::WHITE } else { Color32::from_gray(30) })).min_size(Vec2::new(270.0, 34.0));
                    if two { b = b.fill(ACCENT); }
                    if ui.add(b).on_hover_text(t("Mette due pagine per foglio (2 su 1); premilo di nuovo per tornare a una pagina per foglio",
                        "Puts two pages per sheet; press again to go back to one page per sheet")).clicked() {
                        if two { self.st.nup = 1; } else { self.st.nup = 2; self.st.poster = false; }
                        self.st.save();
                    }
                    if self.st.poster { ui.label(RichText::new(t("Poster attivo: le pagine per foglio non vengono usate.",
                        "Poster on: pages per sheet are not used.")).weak().size(13.5)); }
                });
                ui.label(RichText::new(t("Le schede vengono stampate nell'ordine in cui sono disposte. Per unire pagine di schede diverse usa la finestra Stampa.",
                    "Tabs print in the order they are arranged. To merge pages from different tabs use the Print window.")).weak().size(13.5));
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let r = ui.add(Button::new(RichText::new(t("STAMPA", "PRINT")).strong().size(15.0).color(Color32::WHITE)).fill(ACCENT).min_size(Vec2::new(130.0, 38.0)));
                id_def = Some(r.id);
                if r.on_hover_text(t("Stampa tutte le schede aperte, ognuna per intero", "Prints all open tabs, each in full")).clicked() { go = true; }
                if ui.add(Button::new(RichText::new(t("CAMBIA IMPOSTAZIONI", "CHANGE SETTINGS")).size(14.5)).min_size(Vec2::new(210.0, 38.0)))
                    .on_hover_text(t("Apre le impostazioni di stampa", "Opens the print settings")).clicked() { change = true; }
                if c > 1 && ui.add(Button::new(RichText::new(t("1 COPIA PER FILE", "1 COPY PER FILE")).size(14.5)).min_size(Vec2::new(180.0, 38.0)))
                    .on_hover_text(t("Imposta 1 copia per file e stampa", "Sets 1 copy per file and prints")).clicked() { one = true; }
                let r = ui.add(Button::new(RichText::new(t("ANNULLA", "CANCEL")).size(14.5)).min_size(Vec2::new(110.0, 38.0)));
                id_last = Some(r.id);
                if r.on_hover_text(t("Chiude senza stampare", "Closes without printing")).clicked() { cancel = true; }
            });
        });
        self.dlg_finish(ctx, Dlg::Pall, &keys, id_first, id_last, id_def);
        let all: Vec<usize> = (0..n).collect();
        if go { self.show_pall = false; self.print_docs(&all, true); }
        else if one { self.show_pall = false; self.st.copies = 1; self.st.save(); self.print_docs(&all, true); }
        else if change { // impostazioni di stampa: lì il pulsante principale stampa tutte le schede
            self.show_pall = false;
            if !matches!(self.tab, Tab::Doc(_)) { self.tab = Tab::Doc(0); }
            self.show_print = true; self.draft = self.st.clone(); self.sync_duplex_from_printer(true); self.prev = 0; self.pv = None; self.pv_raw = None; self.pa_mode = true;
        }
        else if cancel || !open { self.show_pall = false; }
    }

    /// Stampa subito la scheda indicata; con piu' di una copia chiede conferma.
    fn print_one(&mut self, di: usize) {
        // anche «Stampa subito» segue il fronte/retro della stampante, come la finestra di stampa
        self.sync_duplex_from_printer(false);
        let c = self.st.copies;
        if c > 1 && self.st.ask_copies && !confirm(t("Stampa", "Print"), &if lang::english() { format!("Are you sure you want to print {c} copies of this file?\n\n{}", self.docs[di].name) } else { format!("Sicuro di voler stampare {c} copie del file?\n\n{}", self.docs[di].name) }) { return; }
        self.print_docs(&[di], false);
    }

    /// Finestra Impostazioni: si modifica una copia e si applica/salva con "Salva".
    fn settings_window(&mut self, ctx: &egui::Context) {
        let keys = self.dlg_keys(ctx, Dlg::Cfg);
        let (mut open, mut save, mut cancel, mut reset) = (true, keys.enter, keys.esc, false);
        let (mut id_first, mut id_last, mut id_def) = (None, None, None);
        #[allow(unused_mut)] // cfg_drv si usa solo su Windows
        let (mut cfg_drv, mut take) = (false, false);
        egui::Window::new(t("Impostazioni", "Settings")).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
            ui.set_min_width(470.0);
            ui.horizontal(|ui| {
                for (i, n) in [(t("Generale", "General")), (t("Stampa", "Printing"))].into_iter().enumerate() {
                    let r = ui.selectable_label(self.cfg_tab == i, RichText::new(n).size(16.0));
                    if i == 0 { id_first = Some(r.id); }
                    if r.clicked() { self.cfg_tab = i; }
                }
            });
            ui.separator();
            if self.cfg_tab == 0 {
                ui.group(|ui| {
                    ui.label(RichText::new(t("Lingua", "Language")).strong().color(ACCENT));
                    ui.horizontal(|ui| {
                        let mut l = self.cfg.lang;
                        ui.radio_value(&mut l, Lang::It, "Italiano");
                        ui.radio_value(&mut l, Lang::En, "English");
                        if l != self.cfg.lang {
                            self.cfg.lang = l;
                            self.st.lang = l; // la lingua cambia subito, senza riavviare
                            self.st.save();
                            lang::set(l);
                        }
                    });
                    ui.label(RichText::new(t("L'interfaccia cambia lingua subito.", "The interface switches language immediately.")).weak());
                });
                ui.group(|ui| {
                    ui.label(RichText::new(t("Avvio e finestre", "Startup and windows")).strong().color(ACCENT));
                    ui.checkbox(&mut self.cfg.background, t("Apri sempre la finestra in secondo piano (non ruba il focus)", "Always open the window in the background (it does not take focus)"));
                    ui.label(RichText::new(t("Aprendo altri PDF con il programma già aperto, restano nella sua finestra senza portarla davanti.", "Opening other PDFs while the program is already running keeps them in its window without bringing it to the front.")).weak());
                    ui.checkbox(&mut self.cfg.start_max, t("Avvia sempre ingrandita", "Always start maximized"));
                    #[cfg(target_os = "macos")]
                    {
                        ui.separator();
                        ui.checkbox(&mut self.cfg.tabs_pin, t("Fissa la barra delle schede", "Pin the tab bar"));
                        ui.label(RichText::new(t("La finestra usa la barra del titolo di macOS: se la barra non e' fissata, quella con File, stampa e schede compare solo portando il mouse in cima alla finestra.", "The window uses the macOS title bar: unless the bar is pinned, the one with File, printing and tabs only appears when the mouse reaches the top of the window.")).weak());
                    }
                });
                ui.group(|ui| {
                    ui.label(RichText::new(t("Visualizzazione", "View")).strong().color(ACCENT));
                    ui.horizontal(|ui| {
                        ui.label(t("Strumento iniziale:", "Initial tool:"));
                        ui.radio_value(&mut self.cfg.start_pan, false, t("Seleziona testo", "Select text"));
                        ui.radio_value(&mut self.cfg.start_pan, true, t("Sposta pagina", "Move page"));
                    });
                    ui.horizontal(|ui| {
                        ui.label(t("Vista iniziale:", "Initial view:"));
                        ui.radio_value(&mut self.cfg.fit_page, false, t("Larghezza", "Width"));
                        ui.radio_value(&mut self.cfg.fit_page, true, t("Pagina intera", "Whole page"));
                    });
                    ui.separator();
                    // come si vedono le pagine: miniature a sinistra oppure due pagine affiancate
                    let r = ui.checkbox(&mut self.cfg.thumbs, t("Mini anteprime sulla sinistra", "Thumbnails on the left"));
                    if r.changed() && self.cfg.thumbs { self.cfg.facing = false; }
                    let r = ui.checkbox(&mut self.cfg.facing, t("Pagine affiancate (2 per volta)", "Facing pages (2 at a time)"));
                    if r.changed() && self.cfg.facing { self.cfg.thumbs = false; }
                    ui.label(RichText::new(t("La scelta viene salvata e resta al prossimo avvio.", "The choice is saved and stays for the next start.")).weak().small());
                });
            } else {
                ui.group(|ui| {
                    ui.label(RichText::new(t("All'avvio del programma", "When the program starts")).strong().color(ACCENT));
                    ui.radio_value(&mut self.cfg.start_mode, StartMode::Last, t("Usa le ultime impostazioni di stampa utilizzate", "Use the last print settings used"));
                    ui.radio_value(&mut self.cfg.start_mode, StartMode::Mine, t("Usa le mie impostazioni predefinite (qui sotto)", "Use my print defaults (below)"));
                    ui.checkbox(&mut self.cfg.reset_std, t("Ripristina sempre la stampa standard (1 su 1, tutte le pagine)", "Always reset to standard printing (1 up, all pages)"));
                    ui.checkbox(&mut self.cfg.use_driver_defaults, t("Usa le impostazioni predefinite del driver (es. fronte/retro)", "Use the driver defaults (e.g. duplex)"));
                });
                ui.add_enabled_ui(self.cfg.start_mode == StartMode::Mine, |ui| {
                    ui.group(|ui| {
                        ui.label(RichText::new(t("Le mie impostazioni predefinite", "My print defaults")).strong().color(ACCENT));
                        ui.horizontal(|ui| {
                            ui.label(t("Stampante:", "Printer:"));
                            egui::ComboBox::from_id_salt("cfg_pr").width(300.0).selected_text(self.cfg.mine.printer.clone()).show_ui(ui, |ui| {
                                for p in &self.printers { ui.selectable_value(&mut self.cfg.mine.printer, p.clone(), p); }
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label(t("Copie:", "Copies:"));
                            ui.add(egui::DragValue::new(&mut self.cfg.mine.copies).range(1..=99));
                        });
                        ui.horizontal(|ui| {
                            ui.label(t("Colore:", "Color:"));
                            ui.radio_value(&mut self.cfg.mine.color, ColorMode::Color, t("Colori", "Color"));
                            ui.radio_value(&mut self.cfg.mine.color, ColorMode::Auto, t("Automatico", "Auto"));
                            ui.radio_value(&mut self.cfg.mine.color, ColorMode::Gray, t("Bianco e nero", "Black and white"));
                        });
                        #[cfg(windows)]
                        ui.horizontal(|ui| {
                            if ui.add(Button::new(t("Impostazioni driver stampante…", "Printer driver settings…")).min_size(Vec2::new(250.0, 32.0))).clicked() { cfg_drv = true; }
                            if !self.cfg.mine.drv_mode.is_empty() { ui.label(RichText::new(t("attive", "on")).weak()); }
                        });
                        #[cfg(not(windows))]
                        {
                            ui.horizontal(|ui| {
                                let tasto = format!("{} {}", if self.cups_open { "▾" } else { "▸" }, t("Opzioni stampante (CUPS)…", "Printer options (CUPS)…"));
                                if ui.add(Button::new(tasto).min_size(Vec2::new(270.0, 32.0))).clicked() { self.cups_open = !self.cups_open; }
                                if !self.cfg.mine.drv_mode.is_empty() { ui.label(RichText::new(t("opzioni attive", "options on")).weak()); }
                            });
                            if self.cups_open {
                                cups_options(ui, &self.cfg.mine.printer, &mut self.cfg.mine.drv_printer, &mut self.cfg.mine.drv_mode, false);
                            }
                        }
                        if ui.add(Button::new(t("Prendi le impostazioni di stampa attuali", "Take the current print settings")).min_size(Vec2::new(250.0, 32.0))).clicked() { take = true; }
                    });
                });
                ui.group(|ui| {
                    ui.label(RichText::new(t("Conferme", "Confirmation")).strong().color(ACCENT));
                    ui.checkbox(&mut self.cfg.ask_copies, t("Chiedi conferma quando stampo più di una copia", "Ask for confirmation when printing more than one copy"));
                    ui.checkbox(&mut self.cfg.quick_ask, t("Avviso di 3 secondi prima di \"Stampa subito\" (per annullare)", "3-second warning before \"Print now\" (to cancel)"));
                });
            }
            ui.separator();
            ui.label(RichText::new(format!("{} {}", t("Salvate in:", "Saved in:"), Settings::path().map(|p| p.display().to_string()).unwrap_or_default())).weak().small());
            ui.horizontal(|ui| {
                let r = ui.add(Button::new(RichText::new(t("Salva", "Save")).strong().color(Color32::WHITE)).fill(ACCENT).min_size(Vec2::new(110.0, 34.0)));
                id_def = Some(r.id);
                if r.clicked() { save = true; }
                if ui.add(Button::new(t("Annulla", "Cancel")).min_size(Vec2::new(90.0, 34.0))).clicked() { cancel = true; }
                let r = ui.add(Button::new(t("Ripristina predefinite", "Reset to defaults")).min_size(Vec2::new(170.0, 34.0)));
                id_last = Some(r.id);
                if r.clicked() { reset = true; }
            });
        });
        self.dlg_finish(ctx, Dlg::Cfg, &keys, id_first, id_last, id_def);
        if reset { let p = self.cfg.printer.clone(); self.cfg = Settings::default(); self.cfg.printer = p; }
        #[cfg(windows)]
        if cfg_drv {
            if self.cfg.mine.printer.is_empty() { self.cfg.mine.printer = self.st.printer.clone(); }
            let cur = if self.cfg.mine.drv_printer == self.cfg.mine.printer && !self.cfg.mine.drv_mode.is_empty() { Some(from_hex(&self.cfg.mine.drv_mode)) } else { None };
            if let Some(dm) = spool::driver_dialog(&self.cfg.mine.printer, cur.as_deref()) {
                self.cfg.mine.drv_printer = self.cfg.mine.printer.clone();
                self.cfg.mine.drv_mode = to_hex(&dm);
            }
        }
        #[cfg(not(windows))]
        let _ = cfg_drv;
        if take { self.cfg.mine = PrintPrefs::from_settings(&self.st); }
        if save {
            self.st = self.cfg.clone(); self.st.save(); lang::set(self.st.lang); self.show_cfg = false;
            // avviso tolto nelle impostazioni: se era in attesa una stampa subito, si annulla
            if !self.st.quick_ask { self.quick_wait = None; }
            self.toast(t("Impostazioni salvate", "Settings saved").into());
        }
        if cancel || !open { self.show_cfg = false; }
    }

    fn print_dialog(&mut self, ctx: &egui::Context, di: usize) {
        let keys = self.dlg_keys(ctx, Dlg::Print);
        #[allow(unused_mut)] // drv si usa solo su Windows
        let (mut open, mut go, mut cancel, mut pdf, mut drv, mut drv_reset, mut grp_go, mut grp_pdf) = (true, keys.enter, keys.esc, false, false, false, false, false);
        let (mut id_first, mut id_last, mut id_def) = (None, None, None);
        let n = self.docs[di].sizes.len();
        // cambiando stampante le scelte seguono le preferenze del driver (colore, copie, N su 1, carta)
        if self.drv_seen != self.draft.printer { self.sync_printer_defaults(); }
        // le impostazioni del driver valgono solo per la stampante per cui sono state fatte
        if self.draft.drv_printer != self.draft.printer { self.draft.drv_mode.clear(); }
        let pk = (self.draft.printer.clone(), self.draft.drv_mode.clone());
        if self.paper_key != pk {
            let dm = if pk.1.is_empty() { None } else { Some(from_hex(&pk.1)) };
            self.paper = spool::paper_pts(&pk.0, dm.as_deref()).unwrap_or(A4);
            self.paper_key = pk;
        }
        let nup = self.draft.nup.max(1) as usize;
        let pages = pages_for(&self.draft, self.docs[di].cur, n);
        let per = self.draft.poster_tiles(); // fogli per pagina (1 se il poster e' spento)
        // gruppo/unione tra schede (solo stampa normale, non nelle impostazioni STAMPA TUTTO):
        // con il gruppo attivo l'anteprima mostra i fogli composti delle pagine scelte
        self.group_sync();
        let g_items = if self.pa_mode { Vec::new() } else { self.group_items() };
        let grp_on = self.grp_use && !self.pa_mode && !g_items.is_empty();
        let g_sheets = sheet_count(&self.draft, g_items.len());
        let sheets = if grp_on { g_sheets } else { sheet_count(&self.draft, pages.len()) };
        let prev = self.prev.min(sheets.saturating_sub(1));
        // Anteprima regolata sulle dimensioni del foglio composto (correzione Jos 19:00):
        // foglio orizzontale (2/6 su 1, pagina orizzontale, carta orizzontale) -> anteprima
        // orizzontale e dritta e finestra piu' larga; foglio verticale -> come prima.
        let first_size = if grp_on {
            let idx = if self.draft.poster { prev / per } else { prev * nup };
            g_items.get(idx).and_then(|&(id, pg)| self.docs.iter().find(|d| d.id == id).and_then(|d| d.sizes.get(pg).copied()))
        } else {
            pages.get((prev / per) * nup).and_then(|&pg| self.docs[di].sizes.get(pg).copied())
        }.unwrap_or_else(|| self.docs[di].sizes.get(self.docs[di].cur).copied().unwrap_or(A4));
        let sheet_land = sheet_landscape(first_size, nup, self.draft.poster, self.draft.rotate);
        let duplex_h = self.draft.duplex == Duplex::Short;
        let (disp_land, pv_rot) = preview_transform(sheet_land, self.paper, duplex_h);
        let drag_swap = preview_drag_swapped(sheet_land, self.paper, duplex_h);
        let (dw, dh) = if disp_land { (self.paper.0.max(self.paper.1), self.paper.0.min(self.paper.1)) }
            else { (self.paper.0.min(self.paper.1), self.paper.0.max(self.paper.1)) };
        let scr = ctx.screen_rect();
        let (box_w, box_h) = if disp_land {
            ((scr.width() - 500.0).clamp(260.0, 380.0), (scr.height() - 330.0).clamp(180.0, 280.0))
        } else {
            ((scr.width() - 500.0).clamp(220.0, 300.0), 424.0)
        };
        let pv_boxk = (box_w / dw).min(box_h / dh);
        // anteprima: il foglio si ricompone solo se cambiano pagine/scala/carta; colore e chiaro/scuro si applicano al volo
        let d0 = &self.draft;
        let rk: RawKey = ((di, prev), d0.sel, (d0.custom.clone(), d0.except.clone()), d0.nup, d0.border, d0.scale, d0.pct, d0.rotate, d0.center, (self.paper.0 as i32, self.paper.1 as i32), (d0.poster, (d0.poster_cols, d0.poster_rows), d0.poster_ov, ((d0.shift_x * 10.0) as i32, (d0.shift_y * 10.0) as i32), d0.duplex == Duplex::Short), if grp_on { format!("{:?}", g_items) } else { String::new() });
        if self.pv_raw.as_ref().map(|r| &r.0) != Some(&rk) {
            self.pv_gen += 1;
            self.pv_raw = if grp_on {
                // foglio composto del gruppo: pagine anche di schede diverse
                let idx: Vec<(usize, usize)> = g_items.iter()
                    .filter_map(|&(id, pg)| self.docs.iter().position(|d| d.id == id).map(|x| (x, pg))).collect();
                if self.draft.poster {
                    idx.get(prev / per).and_then(|&(x, pg)| {
                        let (cols, _rows) = self.draft.poster_grid();
                        let tile = prev % per;
                        compose_poster(&self.docs[x], pg, self.paper, &self.draft, 1.5, false, tile % cols, tile / cols)
                    })
                } else {
                    idx.chunks(nup).nth(prev).and_then(|chunk| compose_group(&self.docs, chunk, self.paper, &self.draft, 1.5, false, None))
                }
            } else {
                pages.chunks(nup).nth(prev / per)
                    .and_then(|chunk| if self.draft.poster {
                        let (cols, _rows) = self.draft.poster_grid();
                        let tile = prev % per;
                        compose_poster(&self.docs[di], chunk[0], self.paper, &self.draft, 1.5, false, tile % cols, tile / cols)
                    } else {
                        compose(&self.pdfium, &self.docs[di], chunk, self.paper, &self.draft, 1.5, false)
                    })
            }
                .map(|(w, h, b)| match pv_rot {
                    1 => { let (w, h, b) = rot90(w, h, &b); (rk, w, h, b) }
                    -1 => { let (w, h, b) = rot90_inv(w, h, &b); (rk, w, h, b) }
                    _ => (rk, w, h, b),
                });
        }
        let tk: PvKey = (self.pv_gen, self.draft.color, self.draft.bright, self.draft.contrast, self.draft.satur, self.draft.invert);
        if self.pv.as_ref().map(|p| &p.0) != Some(&tk) {
            self.pv = self.pv_raw.as_ref().map(|(_, w, h, b)| {
                let mut t = b.clone();
                tone(&mut t, &self.draft);
                (tk, ctx.load_texture("pv", egui::ColorImage::from_rgba_unmultiplied([*w, *h], &t), egui::TextureOptions::LINEAR))
            });
        }
        let maxh = (scr.height() - 140.0).max(320.0);
        // finestra spostabile: si trascina dalla barra del titolo (egui ricorda la posizione);
        // all'apertura e' centrata tenendo conto della larghezza dell'anteprima
        let est_w = 390.0 + (dw * pv_boxk).max(240.0) + 48.0;
        let est_h = (maxh + 120.0).min(scr.height() - 16.0);
        let pos = egui::pos2(((scr.width() - est_w) / 2.0).max(8.0), ((scr.height() - est_h) / 2.0).max(8.0));
        egui::Window::new(t("Stampa", "Print")).open(&mut open).collapsible(false).resizable(false).movable(true)
            .default_pos(pos).show(ctx, |ui| {
            { // testi compatti ma leggibili
                let s = ui.style_mut();
                s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.5));
                s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.5));
                s.spacing.button_padding = Vec2::new(10.0, 5.0);
                s.spacing.interact_size.y = 26.0;
                s.spacing.icon_width = 18.0;
                s.spacing.slider_width = 180.0;
            }
            if self.pa_mode {
                let avviso = if lang::english() {
                    format!("PRINT ALL: THESE SETTINGS APPLY TO ALL {} OPEN TABS (ALL PAGES OF EVERY TAB)", self.docs.len())
                } else {
                    format!("STAMPA TUTTO: LE IMPOSTAZIONI VALGONO PER TUTTE LE {} SCHEDE APERTE (TUTTE LE PAGINE DI OGNI SCHEDA)", self.docs.len())
                };
                ui.label(RichText::new(avviso).strong().color(ACCENT));
                ui.add_space(4.0);
            }
            ui.horizontal_top(|ui| {
                ui.spacing_mut().scroll = egui::style::ScrollStyle::solid(); // barra di scorrimento ben visibile quando serve
                egui::ScrollArea::vertical().drag_to_scroll(false).max_height(maxh).auto_shrink([true, true]).show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(390.0);
                        ui.group(|ui| {
                            ui.label(RichText::new(t("Stampante", "Printer")).strong().color(ACCENT));
                            let r = egui::ComboBox::from_id_salt("pr").width(350.0).selected_text(self.draft.printer.clone()).show_ui(ui, |ui| {
                                for p in &self.printers { ui.selectable_value(&mut self.draft.printer, p.clone(), p); }
                            });
                            id_first = Some(r.response.id);
                            #[cfg(windows)]
                            {
                                ui.horizontal(|ui| {
                                    if ui.add(Button::new(t("Impostazioni driver stampante…", "Printer driver settings…")).min_size(Vec2::new(270.0, 34.0)))
                                        .on_hover_text(t("Apre le proprietà del driver: fronte/retro, vassoio, qualità, colore, finitura...", "Opens the driver properties: duplex, tray, quality, color, finishing...")).clicked() { drv = true; }
                                    if !self.draft.drv_mode.is_empty() && ui.add(Button::new(t("Azzera", "Clear")).min_size(Vec2::new(70.0, 34.0))).on_hover_text(t("Torna alle impostazioni predefinite del driver", "Back to the driver defaults")).clicked() { drv_reset = true; }
                                });
                                if !self.draft.drv_mode.is_empty() { ui.label(RichText::new(t("Impostazioni del driver attive", "Driver settings active")).weak()); }
                                else { ui.label(RichText::new(t("Impostazioni predefinite del driver (es. fronte/retro)", "Driver defaults (e.g. duplex)")).weak()); }
                            }
                            #[cfg(not(windows))]
                            {
                                // le opzioni della coda CUPS restano nascoste dietro un tasto:
                                // vassoio, qualita'... si aprono solo se servono (il fronte/retro
                                // ha il suo riquadro qui sotto)
                                ui.horizontal(|ui| {
                                    let tasto = format!("{} {}", if self.cups_open { "▾" } else { "▸" }, t("Opzioni stampante (CUPS)…", "Printer options (CUPS)…"));
                                    if ui.add(Button::new(tasto).min_size(Vec2::new(270.0, 32.0)))
                                        .on_hover_text(t("Apre le opzioni della coda: vassoio, qualità, colore... (il fronte/retro ha il suo riquadro qui sotto)", "Opens the queue options: tray, quality, color... (duplex has its own box below)"))
                                        .clicked()
                                    {
                                        self.cups_open = !self.cups_open;
                                    }
                                    if !self.draft.drv_mode.is_empty() { ui.label(RichText::new(t("opzioni attive", "options on")).weak()); }
                                });
                                if self.cups_open {
                                    cups_options(ui, &self.draft.printer, &mut self.draft.drv_printer, &mut self.draft.drv_mode, true);
                                    if !self.draft.drv_mode.is_empty()
                                        && ui.add(Button::new(t("Azzera opzioni", "Clear options")).min_size(Vec2::new(160.0, 30.0))).clicked()
                                    {
                                        drv_reset = true;
                                    }
                                }
                            }
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(t("Copie", "Copies")).strong().size(16.0)
                                    .color(if self.draft.copies > 1 { ACCENT } else { Color32::from_gray(30) }));
                                if ui.add(Button::new(RichText::new("-").strong().size(20.0)).min_size(Vec2::new(38.0, 32.0))).clicked() { self.draft.copies = self.draft.copies.saturating_sub(1).max(1); }
                                ui.add(egui::DragValue::new(&mut self.draft.copies).range(1..=99));
                                if ui.add(Button::new(RichText::new("+").strong().size(20.0)).min_size(Vec2::new(38.0, 32.0))).clicked() { self.draft.copies = (self.draft.copies + 1).min(99); }
                                if self.draft.copies > 1 {
                                    ui.label(RichText::new(if lang::english() { format!("⚠ {} copies", self.draft.copies) }
                                        else { format!("⚠ {} copie", self.draft.copies) }).strong().size(15.0).color(ACCENT));
                                }
                                ui.checkbox(&mut self.draft.collate, t("Fascicola", "Collate"));
                            });
                        });
                        // fronte/retro: la coda CUPS lo espone come `sides` o `Duplex`, con i
                        // valori per la rilegatura sul lato lungo (verticale) o corto (orizzontale)
                        #[cfg(not(windows))]
                        ui.group(|ui| {
                            ui.label(RichText::new(t("Fronte/retro (duplex)", "Duplex (front/back)")).strong().color(ACCENT));
                            if self.draft.printer.is_empty() {
                                ui.label(RichText::new(t("Scegli prima una stampante", "Choose a printer first")).weak());
                            } else if spool::has_duplex(&self.draft.printer) {
                                ui.horizontal_wrapped(|ui| {
                                    ui.radio_value(&mut self.draft.duplex, Duplex::Off, t("Solo fronte", "Front only"))
                                        .on_hover_text(t("Stampa una sola facciata", "Prints one side only"));
                                    ui.radio_value(&mut self.draft.duplex, Duplex::Long, t("Verticale (lato lungo)", "Vertical (long edge)"))
                                        .on_hover_text(t("Fronte/retro verticale: il foglio si gira sul lato lungo, come un libro", "Vertical duplex: the sheet turns on the long edge, like a book"));
                                    ui.radio_value(&mut self.draft.duplex, Duplex::Short, t("Orizzontale (lato corto)", "Horizontal (short edge)"))
                                        .on_hover_text(t("Fronte/retro orizzontale: il foglio si gira sul lato corto, come un calendario", "Horizontal duplex: the sheet turns on the short edge, like a calendar"));
                                });
                                ui.label(RichText::new(t("All'apertura il pulsante è già spuntato secondo come è impostata la stampante (coda CUPS): la scelta resta modificabile a mano e vale per la stampa, per «Stampa subito» e per STAMPA TUTTO. L'anteprima si adatta alle dimensioni e all'orientamento del foglio composto.", "When the window opens the button is already selected according to the printer setting (CUPS queue): you can still change it by hand and it applies to printing, to Print now and to PRINT ALL. The preview adapts to the size and orientation of the composed sheet.")).weak().small());
                            } else {
                                ui.label(RichText::new(t("Questa stampante non riporta il fronte/retro nella coda: si imposta nelle opzioni della stampante (o nel suo driver).", "This printer does not report duplex in the queue: set it in the printer options (or in its driver).")).weak().small());
                            }
                        });
                        ui.group(|ui| {
                            let titolo_pagine = if lang::english() { format!("Page range · {n} in total") } else { format!("Intervallo pagine · {n} totali") };
                            ui.label(RichText::new(titolo_pagine).strong().color(ACCENT));
                            ui.horizontal_wrapped(|ui| {
                                ui.radio_value(&mut self.draft.sel, PageSel::All, t("Tutto", "All"));
                                ui.radio_value(&mut self.draft.sel, PageSel::Current, t("Corrente", "Current"));
                                ui.radio_value(&mut self.draft.sel, PageSel::Custom, t("Personalizzato", "Custom"));
                                ui.radio_value(&mut self.draft.sel, PageSel::Except, t("Tutto tranne", "All except"));
                            });
                            if self.draft.sel == PageSel::Custom {
                                ui.text_edit_singleline(&mut self.draft.custom);
                                ui.label(RichText::new(t("Esempi: 1-3, 5  ·  1,1 (pagina 1 due volte)  ·  2x3 (pagina 2 tre volte)", "Examples: 1-3, 5  ·  1,1 (page 1 twice)  ·  2x3 (page 2 three times)")).weak().small());
                            }
                            if self.draft.sel == PageSel::Except {
                                // stampa tutte le pagine fuorche' quelle scritte qui (es. "3-4")
                                ui.horizontal(|ui| {
                                    ui.label(t("Pagine da saltare:", "Pages to skip:"));
                                    ui.add(egui::TextEdit::singleline(&mut self.draft.except).hint_text(t("es. 3-4", "e.g. 3-4")).desired_width(140.0));
                                    let k = pages_for(&self.draft, self.docs[di].cur, n).len();
                                    ui.label(RichText::new(if lang::english() { format!("= {k} pages will be printed") } else { format!("= {k} pagine da stampare") }).strong());
                                });
                                ui.label(RichText::new(t("Stampa tutte le pagine tranne quelle indicate (es. 3-4, 7). Vuoto = tutte.", "Prints every page except the ones listed here (e.g. 3-4, 7). Empty = all pages.")).weak().small());
                            }
                        });
                        ui.group(|ui| {
                            ui.label(RichText::new(t("Pagine per foglio e scala", "Pages per sheet and scale")).strong().color(ACCENT));
                            if ui.checkbox(&mut self.draft.poster, t("Stampa poster (una pagina su piu' fogli)", "Poster printing (one page on several sheets)")).changed() && self.draft.poster {
                                self.draft.nup = 1; // il poster divide sempre una sola pagina
                            }
                            if self.draft.poster {
                                ui.horizontal(|ui| {
                                    ui.label(t("Griglia di fogli", "Sheet grid"));
                                    let mut g = (self.draft.poster_cols, self.draft.poster_rows);
                                    egui::ComboBox::from_id_salt("po").width(90.0).selected_text(format!("{} x {}", g.0, g.1)).show_ui(ui, |ui| {
                                        for (c, r) in [(1u32, 2u32), (2, 1), (2, 2), (3, 2), (2, 3), (3, 3), (4, 4)] {
                                            ui.selectable_value(&mut g, (c, r), format!("{c} x {r}"));
                                        }
                                    });
                                    if g != (self.draft.poster_cols, self.draft.poster_rows) { self.draft.poster_cols = g.0; self.draft.poster_rows = g.1; }
                                    ui.label(RichText::new(if lang::english() { format!("= {} sheets per page", g.0 * g.1) } else { format!("= {} fogli per pagina", g.0 * g.1) }).weak());
                                });
                                ui.horizontal(|ui| {
                                    ui.label(t("Sovrapposizione", "Overlap"));
                                    ui.add(egui::DragValue::new(&mut self.draft.poster_ov).range(0.0..=30.0).speed(0.5).suffix(" mm"))
                                        .on_hover_text(t("Margine ripetuto sui lati interni dei fogli, per unirli senza tagliare il disegno", "Margin repeated on the inner edges of the sheets, so they can be joined without cutting the drawing"));
                                });
                                ui.label(RichText::new(t("La pagina viene ingrandita sull'intero poster: ogni foglio ne stampa una parte, da unire. Con sovrapposizione maggiore di zero il foglio riporta i segni di taglio e la scritta R<riga>C<colonna>.", "The page is enlarged over the whole poster: each sheet prints a part of it, to be joined. With an overlap greater than zero the sheet also shows cut marks and the label R<row>C<column>.")).weak().small());
                            }
                            ui.add_enabled_ui(!self.draft.poster, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(t("Pagine per foglio", "Pages per sheet"));
                                    egui::ComboBox::from_id_salt("nu").width(90.0).selected_text(if lang::english() { format!("{} per sheet", self.draft.nup) } else { format!("{} su 1", self.draft.nup) }).show_ui(ui, |ui| {
                                        for k in NUPS { ui.selectable_value(&mut self.draft.nup, k, if lang::english() { format!("{k} per sheet") } else { format!("{k} su 1") }); }
                                    });
                                });
                                ui.add_enabled_ui(self.draft.nup > 1, |ui| ui.checkbox(&mut self.draft.border, t("Bordo attorno alle pagine", "Border around pages")));
                                ui.radio_value(&mut self.draft.scale, ScaleMode::Fit, t("Adatta alla pagina", "Fit to page"));
                                ui.radio_value(&mut self.draft.scale, ScaleMode::Actual, t("Dimensioni reali (100%)", "Actual size (100%)"));
                                ui.radio_value(&mut self.draft.scale, ScaleMode::Custom, t("Ingrandimento / riduzione personalizzato (10-400%)", "Custom enlargement / reduction (10-400%)"));
                                if self.draft.scale == ScaleMode::Custom {
                                    ui.horizontal(|ui| {
                                        if ui.add(Button::new(RichText::new("−").strong().size(20.0)).min_size(Vec2::new(44.0, 36.0)))
                                            .on_hover_text(t("Riduci del 10%", "Reduce by 10%")).clicked() {
                                            self.draft.pct = self.draft.pct.saturating_sub(10).clamp(10, 400);
                                        }
                                        ui.label(RichText::new(format!("{}%", self.draft.pct.clamp(10, 400))).strong().size(26.0).color(ACCENT));
                                        if ui.add(Button::new(RichText::new("+").strong().size(20.0)).min_size(Vec2::new(44.0, 36.0)))
                                            .on_hover_text(t("Ingrandisci del 10%", "Enlarge by 10%")).clicked() {
                                            self.draft.pct = (self.draft.pct + 10).clamp(10, 400);
                                        }
                                        ui.add(egui::DragValue::new(&mut self.draft.pct).range(10..=400).suffix(" %"));
                                    });
                                    ui.add(egui::Slider::new(&mut self.draft.pct, 10..=400).suffix(" %").text(t("ingrandimento", "scale")));
                                    ui.label(RichText::new(if self.draft.nup > 1 {
                                        t("Con più pagine per foglio la percentuale è rispetto all'adattamento nella cella (100% = come sempre). Oltre il 100% le pagine escono dai margini e vengono ritagliate ai bordi del foglio.",
                                          "With several pages per sheet the percentage is relative to the cell fit (100% = as usual). Above 100% pages go past the margins and are cropped at the sheet edges.")
                                    } else {
                                        t("Oltre il 100% la pagina esce dai margini e viene ritagliata ai bordi del foglio: utile per ingrandire una parte della pagina.",
                                          "Above 100% the page goes past the margins and is cropped at the sheet edges: useful to enlarge part of the page.")
                                    }).weak().small());
                                }
                            });
                            // «Proporzione personalizzata»: la pagina si sposta sul foglio di X/Y mm,
                            // scrivendo i valori o trascinandola nell'anteprima qui a fianco.
                            let can_shift = !self.draft.poster && self.draft.scale == ScaleMode::Custom; // anche con N su 1
                            ui.add_enabled_ui(can_shift, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(t("Posizione sul foglio", "Position on the sheet"));
                                    ui.add(egui::DragValue::new(&mut self.draft.shift_x).speed(0.5).range(-300.0..=300.0).prefix("X ").suffix(" mm"))
                                        .on_hover_text(t("Spostamento orizzontale in millimetri", "Horizontal shift in millimetres"));
                                    ui.add(egui::DragValue::new(&mut self.draft.shift_y).speed(0.5).range(-300.0..=300.0).prefix("Y ").suffix(" mm"))
                                        .on_hover_text(t("Spostamento verticale in millimetri", "Vertical shift in millimetres"));
                                    if ui.add(Button::new(t("Centra / Azzera", "Centre / Reset")).min_size(Vec2::new(150.0, 28.0)))
                                        .on_hover_text(t("Riporta la pagina al centro del foglio (X 0, Y 0)", "Back to the centre of the sheet (X 0, Y 0)")).clicked()
                                    {
                                        self.draft.shift_x = 0.0;
                                        self.draft.shift_y = 0.0;
                                    }
                                });
                                ui.label(RichText::new(t("Trascina l'anteprima per spostare la pagina sul foglio, anche fuori dai margini, o clicca il punto in cui centrarla.", "Drag the preview to move the page on the sheet, even past the margins, or click the point to centre it on.")).weak().small());
                            });
                            ui.checkbox(&mut self.draft.rotate, t("Ruota automaticamente", "Rotate automatically"));
                            ui.checkbox(&mut self.draft.center, t("Centra automaticamente", "Center automatically"));
                        });
                        egui::CollapsingHeader::new(RichText::new(t("Impostazioni extra (unione schede, poster, colore, salva in PDF)", "Extra settings (merge tabs, poster, color, save as PDF)")).strong().color(ACCENT))
                            .id_salt("print_extra").default_open(self.grp_use || self.draft.poster).show(ui, |ui| {
                        if !self.pa_mode {
                        ui.group(|ui| {
                            ui.label(RichText::new(t("Pagine da unire tra schede", "Pages to merge across tabs")).strong().color(ACCENT));
                            self.group_ui(ui);
                            if self.grp_use {
                                ui.label(RichText::new(if lang::english() {
                                    format!("Group: {} pages · {} sheets per copy · {} total with {} copies",
                                        g_items.len(), g_sheets, g_sheets * self.draft.copies.max(1) as usize, self.draft.copies.max(1))
                                } else {
                                    format!("Gruppo: {} pagine · {} fogli per copia · {} totali con {} copie",
                                        g_items.len(), g_sheets, g_sheets * self.draft.copies.max(1) as usize, self.draft.copies.max(1))
                                }).strong().size(13.5));
                            } else {
                                ui.label(RichText::new(t("Attiva il gruppo per stampare o unire in un PDF pagine di schede diverse.",
                                    "Turn the group on to print or merge pages from different tabs into a PDF.")).weak().small());
                            }
                            ui.label(RichText::new(t("«Stampa gruppo» e «Unisci in PDF» usano copie, pagine per foglio, ingrandimento e colore scelti qui. Nell'unione le copie vengono ripetute come in stampa.",
                                "«Print group» and «Merge into PDF» use the copies, pages per sheet, scale and colour chosen here. In the merged PDF the copies are repeated as in printing.")).weak().small());
                        });
                        }
                        ui.group(|ui| {
                            ui.label(RichText::new(t("Colore, luminosità, contrasto e inversione", "Color, brightness, contrast and inversion")).strong().color(ACCENT));
                            ui.horizontal_wrapped(|ui| {
                            ui.radio_value(&mut self.draft.color, ColorMode::Color, t("Colori", "Color"));
                            ui.radio_value(&mut self.draft.color, ColorMode::Auto, t("Automatico", "Auto"));
                            ui.radio_value(&mut self.draft.color, ColorMode::Gray, t("Bianco e nero", "Black and white"));
                            });
                            ui.label(RichText::new(t("Automatico: decide la stampante. Bianco e nero: il foglio viene convertito in scala di grigi.", "Auto: the printer decides. Black and white: the sheet is converted to grayscale.")).weak().small());
                            ui.horizontal(|ui| {
                                ui.label(t("Scuro", "Darker"));
                                ui.add(egui::Slider::new(&mut self.draft.bright, -100..=100).show_value(false));
                                ui.label(t("Chiaro", "Lighter"));
                                if ui.add(Button::new("0").min_size(Vec2::new(36.0, 30.0))).on_hover_text(t("Azzera chiaro/scuro", "Reset brightness")).clicked() { self.draft.bright = 0; }
                            });
                            ui.horizontal(|ui| {
                                ui.label(t("Contrasto", "Contrast"));
                                ui.add(egui::Slider::new(&mut self.draft.contrast, -100..=100).show_value(false))
                                    .on_hover_text(t("Meno contrasto = grigi più tenui; più contrasto = neri più decisi, utile per le scansioni sbiadite", "Less contrast = softer greys; more contrast = deeper blacks, useful for faded scans"));
                                if ui.add(Button::new("0").min_size(Vec2::new(36.0, 30.0))).on_hover_text(t("Azzera il contrasto", "Reset contrast")).clicked() { self.draft.contrast = 0; }
                                ui.label(RichText::new(t("Basso ─ Alto", "Low ─ High")).weak().small());
                            });
                            // la regolazione dei colori vale solo con «Colori» e «Automatico»: il bianco e nero e' gia' in scala di grigi
                            let colori = self.draft.color != ColorMode::Gray;
                            ui.horizontal(|ui| {
                                ui.add_enabled_ui(colori, |ui| {
                                    ui.label(t("Colori", "Colours"));
                                    ui.add(egui::Slider::new(&mut self.draft.satur, -100..=100).show_value(false))
                                        .on_hover_text(t("Meno colori = tinte più tenui, fino al grigio; più colori = tinte più vive. Vale con «Colori» e «Automatico»", "Fewer colours = fainter tints, down to grey; more colours = brighter tints. Applies with \"Color\" and \"Auto\""));
                                    ui.label(t("Vivi", "Vivid"));
                                });
                                if ui.add_enabled(colori, Button::new("0").min_size(Vec2::new(36.0, 30.0))).on_hover_text(t("Azzera la regolazione dei colori", "Reset the colour adjustment")).clicked() { self.draft.satur = 0; }
                            });
                            if !colori { ui.label(RichText::new(t("La regolazione dei colori vale con «Colori» e «Automatico».", "The colour adjustment applies with \"Color\" and \"Auto\".")).weak().small()); }
                            ui.checkbox(&mut self.draft.invert, t("Inverti i colori (negativo)", "Invert colours (negative)"))
                                .on_hover_text(t("Stampa le pagine come un negativo: il bianco diventa nero e il nero diventa bianco. Vale anche per il bianco e nero", "Prints the pages as a negative: white becomes black and black becomes white. It applies to black and white too"));
                            if ui.add(Button::new(t("Azzera luminosità, contrasto, colori e inversione", "Reset brightness, contrast, colours and inversion")).min_size(Vec2::new(270.0, 30.0)))
                                .on_hover_text(t("Riporta i cursori a 0 e toglie l'inversione, come nel PDF originale", "Sets the sliders back to 0 and turns the inversion off, as in the original PDF"))
                                .clicked()
                            {
                                self.draft.bright = 0;
                                self.draft.contrast = 0;
                                self.draft.satur = 0;
                                self.draft.invert = false;
                            }
                        });
                        ui.group(|ui| {
                            ui.label(RichText::new(t("Salva in PDF", "Save as PDF")).strong().color(ACCENT));
                            ui.checkbox(&mut self.draft.pdf_text, t("Testo selezionabile: copia le pagine originali (vettoriale)", "Selectable text: copies the original pages (vector)"))
                                .on_hover_text(t("Il PDF salvato copia le pagine originali cosi' come sono: il testo resta selezionabile e ricercabile, i font e le immagini sono quelli del file e il PDF e' piu' leggero.", "The saved PDF copies the original pages as they are: the text stays selectable and searchable, fonts and images are those of the file and the PDF is lighter."));
                            let tone_on = self.draft.bright != 0 || self.draft.contrast != 0 || self.draft.satur != 0 || self.draft.invert || self.draft.color == ColorMode::Gray;
                            ui.label(RichText::new(if self.draft.nup > 1 || self.draft.poster {
                                t("Con piu' pagine per foglio o con il poster il PDF viene salvato come immagine a 300 dpi (con il livello di testo invisibile).", "With several pages per sheet or with poster printing the PDF is saved as a 300 dpi image (with the invisible text layer).")
                            } else if !self.draft.pdf_text {
                                t("Il PDF immagine usa tutte le impostazioni della stampa (scala, posizione, colore, luminosita', contrasto, colori e inversione).", "The image PDF uses every print setting (scale, position, colour, brightness, contrast, colours and inversion).")
                            } else if tone_on {
                                t("Con una regolazione di colore, luminosita', contrasto o inversione il PDF viene salvato come immagine a 300 dpi, cosi' le regolazioni si vedono anche nel file.", "With a colour, brightness, contrast or inversion adjustment the PDF is saved as a 300 dpi image, so the adjustments show in the file too.")
                            } else {
                                t("Le pagine vengono copiate come sono: scala, posizione X/Y e rotazione non si applicano al PDF.", "The pages are copied as they are: scale, X/Y position and rotation do not apply to the PDF.")
                            }).weak().small());
                        });
                        });
                        ui.label(RichText::new(t("Le impostazioni vengono ricordate per «Stampa subito».", "These settings are remembered for \"Print now\".")).weak());
                    });
                });
                ui.vertical(|ui| {
                    let mm = |p: f32| (p / 72.0 * 25.4).round() as i32;
                    // riquadro come il foglio composto: orizzontale largo e dritto,
                    // verticale come prima (la finestra si allarga di conseguenza)
                    ui.set_width((dw * pv_boxk).max(240.0));
                    ui.label(if lang::english() {
                        format!("Paper: {} × {} mm ({})", mm(dw), mm(dh), if disp_land { "landscape" } else { "portrait" })
                    } else {
                        format!("Carta: {} × {} mm ({})", mm(dw), mm(dh), if disp_land { "orizzontale" } else { "verticale" })
                    });
                    if pv_rot == 1 {
                        ui.label(RichText::new(t("Anteprima ruotata: fronte/retro orizzontale (lato corto)", "Rotated preview: horizontal duplex (short edge)")).weak().small());
                    }
                    let k = pv_boxk;
                    // con «Proporzione personalizzata» l'anteprima si trascina (o si clicca) per
                    // spostare la pagina di X/Y mm sul foglio
                    let can_shift = !self.draft.poster && self.draft.scale == ScaleMode::Custom; // anche con N su 1: si sposta tutto il foglio composto
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(dw * k, dh * k), if can_shift { sense_no_focus(true, true) } else { egui::Sense::hover() });
                    if can_shift {
                        if resp.dragged() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                            let d = ui.input(|i| i.pointer.delta());
                            // anteprima ruotata: assi scambiati; anteprima dritta: trascinamento diretto
                            let (dx, dy) = if drag_swap { (d.y, -d.x) } else { (d.x, d.y) };
                            self.draft.shift_x = (self.draft.shift_x + dx / k * 25.4 / 72.0).clamp(-300.0, 300.0);
                            self.draft.shift_y = (self.draft.shift_y + dy / k * 25.4 / 72.0).clamp(-300.0, 300.0);
                        } else if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                        }
                        if resp.clicked() {
                            if let Some(pos) = resp.interact_pointer_pos() { // clic: la pagina si centra nel punto scelto
                                let c = rect.center();
                                let (dx, dy) = if drag_swap { (pos.y - c.y, -(pos.x - c.x)) } else { (pos.x - c.x, pos.y - c.y) };
                                self.draft.shift_x = (dx / k * 25.4 / 72.0).clamp(-300.0, 300.0);
                                self.draft.shift_y = (dy / k * 25.4 / 72.0).clamp(-300.0, 300.0);
                            }
                        }
                    }
                    ui.painter().rect_filled(rect, 0.0, Color32::WHITE);
                    if let Some((_, t)) = &self.pv {
                        ui.painter().image(t.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    ui.painter().rect_stroke(rect, 0.0, (1.0, Color32::GRAY));
                    ui.label(RichText::new(if lang::english() { format!("Sheets: {sheets} in total - tap a number for its preview") } else { format!("Fogli: {sheets} in tutto - tocca un numero per la sua anteprima") }).small().strong());
                            egui::ScrollArea::vertical().id_salt("sheet_numbers").max_height((ui.available_height() - 64.0).clamp(118.0, 460.0)).auto_shrink([false, true]).show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    for p in 0..sheets { if ui.selectable_label(prev == p, (p + 1).to_string()).clicked() { self.prev = p; } }
                                });
                            });
                    if self.draft.poster {
                        let (cols, rows) = self.draft.poster_grid();
                        let tile = prev % per;
                        ui.label(if lang::english() {
                            format!("Sheet {} of {} · poster {} x {} (row {}, column {})", prev + 1, sheets.max(1), cols, rows, tile / cols + 1, tile % cols + 1)
                        } else {
                            format!("Foglio {} di {} · poster {} x {} (riga {}, colonna {})", prev + 1, sheets.max(1), cols, rows, tile / cols + 1, tile % cols + 1)
                        });
                    } else {
                        ui.label(RichText::new(if lang::english() { format!("Total: {} sheets - sheet {} of {} - {} page(s) per sheet", sheets.max(1), prev + 1, sheets.max(1), nup) } else { format!("Totale: {} fogli · foglio {} di {} · {} pag. per foglio", sheets.max(1), prev + 1, sheets.max(1), nup) }).size(16.0).strong());
                    }
                    if grp_on {
                        ui.label(RichText::new(if lang::english() {
                            format!("Group: {} pages from {} tabs", g_items.len(),
                                g_items.iter().map(|x| x.0).collect::<std::collections::HashSet<_>>().len())
                        } else {
                            format!("Gruppo: {} pagine da {} schede", g_items.len(),
                                g_items.iter().map(|x| x.0).collect::<std::collections::HashSet<_>>().len())
                        }).strong().size(13.5).color(ACCENT));
                    }
                });
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let avvio = if self.pa_mode { t("STAMPA TUTTO", "PRINT ALL") } else { t("Stampa", "Print") };
                let r = ui.add(Button::new(RichText::new(avvio).size(15.0).strong().color(Color32::WHITE)).fill(ACCENT).min_size(Vec2::new(if self.pa_mode { 160.0 } else { 120.0 }, 38.0)));
                id_def = Some(r.id);
                if r.clicked() { go = true; }
                // invece di stampare: salva in PDF quello che uscirebbe dalla stampante
                if ui.add(Button::new(RichText::new(t("Salva in PDF…", "Save as PDF…")).size(15.0)).min_size(Vec2::new(140.0, 38.0)))
                    .on_hover_text(t("Salva in un file PDF le stesse pagine della stampa, senza mandare nulla alla stampante", "Saves the same pages as the print job to a PDF file, without sending anything to the printer"))
                    .clicked() { pdf = true; }
                if !self.pa_mode {
                    if ui.add_enabled(grp_on, Button::new(RichText::new(t("Stampa gruppo", "Print group")).size(15.0)).min_size(Vec2::new(140.0, 38.0)))
                        .on_hover_text(t("Stampa solo le pagine scelte nella sezione «Pagine da unire tra schede», impaginate insieme",
                            "Prints only the pages chosen in the «Pages to merge across tabs» section, laid out together")).clicked() { grp_go = true; }
                    if ui.add_enabled(grp_on, Button::new(RichText::new(t("Unisci in PDF", "Merge into PDF")).size(15.0)).min_size(Vec2::new(140.0, 38.0)))
                        .on_hover_text(t("Crea un nuovo PDF con le pagine scelte tra le schede, senza stampare",
                            "Creates a new PDF with the pages chosen across tabs, without printing")).clicked() { grp_pdf = true; }
                }
                let r = ui.add(Button::new(RichText::new(t("Annulla", "Cancel")).size(15.0)).min_size(Vec2::new(105.0, 38.0)));
                id_last = Some(r.id);
                if r.clicked() { cancel = true; }
            });
        });
        self.dlg_finish(ctx, Dlg::Print, &keys, id_first, id_last, id_def);
        #[cfg(windows)]
        if drv {
            let cur = if self.draft.drv_printer == self.draft.printer && !self.draft.drv_mode.is_empty() { Some(from_hex(&self.draft.drv_mode)) } else { None };
            if let Some(dm) = spool::driver_dialog(&self.draft.printer, cur.as_deref()) {
                self.draft.drv_printer = self.draft.printer.clone();
                self.draft.drv_mode = to_hex(&dm);
            }
        }
        #[cfg(not(windows))]
        let _ = drv; // su macOS/Linux le opzioni sono nella finestra (cups_options)
        if drv_reset { self.draft.drv_mode.clear(); self.drv_seen.clear(); }
        if go {
            let c = self.draft.copies;
            let testo = if lang::english() {
                if self.pa_mode { format!("Are you sure you want to print {c} copies of the open files?") } else { format!("Are you sure you want to print {c} copies of this file?

{}", self.docs[di].name) }
            } else if self.pa_mode { format!("Sicuro di voler stampare {c} copie dei file aperti?") } else { format!("Sicuro di voler stampare {c} copie del file?

{}", self.docs[di].name) };
            if c > 1 && self.st.ask_copies && !confirm(t("Stampa", "Print"), &testo) {
                // risposta "No": resta aperta la finestra di stampa
            } else {
                self.st = self.draft.clone(); self.st.save(); self.show_print = false;
                if self.pa_mode { self.pa_mode = false; let all: Vec<usize> = (0..self.docs.len()).collect(); self.print_docs(&all, true); }
                else { self.print_docs(&[di], false); }
            }
        }
        if pdf {
            let all = self.pa_mode;
            self.st = self.draft.clone(); self.st.save();
            self.show_print = false; self.pa_mode = false; self.drv_seen.clear();
            self.pdf_start(all);
        }
        if grp_go {
            let c = self.draft.copies;
            let testo = if lang::english() { format!("Are you sure you want to print {c} copies of the merged pages?") }
                else { format!("Sicuro di voler stampare {c} copie delle pagine unite?") };
            if c > 1 && self.st.ask_copies && !confirm(t("Stampa", "Print"), &testo) {
                // risposta "No": resta aperta la finestra di stampa
            } else {
                self.st = self.draft.clone(); self.st.save(); self.show_print = false; self.drv_seen.clear();
                let items = self.group_items(); self.print_group(items);
            }
        }
        if grp_pdf {
            self.st = self.draft.clone(); self.st.save(); self.show_print = false; self.drv_seen.clear();
            let items = self.group_items(); self.save_group_pdf(items);
        }
        if cancel || !open { self.show_print = false; self.pa_mode = false; self.drv_seen.clear(); }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Ic { Preview, Quick, All, Min, Max, Close, Pan, Sel, Thumbs }

fn icon_btn(ui: &mut egui::Ui, ic: Ic, tip: &str, enabled: bool) -> bool { icon_btn_a(ui, ic, tip, enabled, false) }

/// Pulsante-icona disegnato a mano (nessun font di icone necessario). `active` = strumento attivo (sfondo evidenziato).
fn icon_btn_a(ui: &mut egui::Ui, ic: Ic, tip: &str, enabled: bool, active: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let hov = enabled && resp.hovered();
    let p = ui.painter();
    if active { p.rect_filled(rect, 4.0, Color32::from_rgb(250, 218, 218)); }
    if hov { p.rect_filled(rect, 4.0, if ic == Ic::Close { Color32::from_rgb(232, 17, 35) } else { Color32::from_gray(205) }); }
    let col = if !enabled { Color32::from_gray(160) } else if ic == Ic::Close && hov { Color32::WHITE } else if ic == Ic::All || active { ACCENT } else { Color32::from_gray(35) };
    let st = egui::Stroke::new(1.6_f32, col);
    let c = rect.center();
    let v = |x: f32, y: f32| c + Vec2::new(x, y);
    match ic {
        Ic::Sel => { // cursore a I: seleziona testo
            p.line_segment([v(0.0, -9.0), v(0.0, 9.0)], st);
            p.line_segment([v(-4.0, -9.0), v(4.0, -9.0)], st);
            p.line_segment([v(-4.0, 9.0), v(4.0, 9.0)], st);
        }
        Ic::Pan => { // quattro frecce: sposta la pagina
            p.line_segment([v(-9.0, 0.0), v(9.0, 0.0)], st);
            p.line_segment([v(0.0, -9.0), v(0.0, 9.0)], st);
            for (dx, dy) in [(1.0_f32, 0.0_f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let (tx, ty, bx, by, px, py) = (dx * 11.0, dy * 11.0, dx * 6.0, dy * 6.0, -dy * 3.5, dx * 3.5);
                p.add(egui::Shape::convex_polygon(vec![v(tx, ty), v(bx + px, by + py), v(bx - px, by - py)], col, egui::Stroke::NONE));
            }
        }
        Ic::Thumbs => { // colonna di mini pagine + pagina grande: le anteprime a sinistra
            for i in 0..3 {
                let y = -9.0 + i as f32 * 6.0;
                p.rect_stroke(egui::Rect::from_min_max(v(-9.0, y), v(-2.0, y + 4.5)), 0.0, st);
            }
            p.rect_stroke(egui::Rect::from_min_max(v(0.0, -9.0), v(9.0, 9.0)), 1.0, st);
        }
        Ic::Min => { p.line_segment([v(-5.0, 4.0), v(5.0, 4.0)], st); }
        Ic::Max => { p.rect_stroke(egui::Rect::from_center_size(c, Vec2::splat(10.0)), 0.0, st); }
        Ic::Close => { p.line_segment([v(-5.0, -5.0), v(5.0, 5.0)], st); p.line_segment([v(-5.0, 5.0), v(5.0, -5.0)], st); }
        _ => {
            if ic == Ic::All { p.rect_stroke(egui::Rect::from_min_max(v(-2.0, -12.0), v(8.0, -4.0)), 0.0, st); } // pagine impilate
            p.rect_stroke(egui::Rect::from_min_max(v(-5.0, -9.0), v(5.0, -1.0)), 0.0, st);   // foglio in alto
            p.rect_stroke(egui::Rect::from_min_max(v(-10.0, -1.0), v(10.0, 7.0)), 2.0, st);  // corpo stampante
            let out = egui::Rect::from_min_max(v(-5.0, 4.0), v(5.0, 11.0));
            p.rect_filled(out, 0.0, BAR);
            p.rect_stroke(out, 0.0, st);                                                     // foglio in uscita
            match ic {
                Ic::Preview => { p.circle_stroke(v(8.0, 8.0), 3.5, st); p.line_segment([v(10.5, 10.5), v(13.0, 13.0)], st); }
                Ic::Quick => { p.add(egui::Shape::convex_polygon(vec![v(7.0, 3.0), v(7.0, 13.0), v(14.0, 8.0)], col, egui::Stroke::NONE)); }
                _ => {}
            }
        }
    }
    if enabled && resp.has_focus() { p.rect_stroke(rect.shrink(1.0), 4.0, egui::Stroke::new(2.5_f32, ACCENT)); }
    resp.on_hover_text(tip).clicked()
}

/// Scheda con la "×" di chiusura integrata. Restituisce (risposta, chiusura_richiesta).
fn tab_widget(ui: &mut egui::Ui, text: &str, selected: bool, tip: &str, num: Option<usize>) -> (egui::Response, bool) {
    let col = if selected { Color32::from_gray(20) } else { Color32::from_gray(70) };
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::TextStyle::Button.resolve(ui.style()), col);
    let (pad, xw) = (10.0_f32, 18.0_f32);
    let extra = if num.is_some() { 13.0 } else { 0.0 };
    let (full, resp) = ui.allocate_exact_size(Vec2::new(pad + galley.size().x + 8.0 + xw + 4.0, 26.0 + extra), egui::Sense::click_and_drag());
    let rect = egui::Rect::from_min_size(full.min, Vec2::new(full.width(), 26.0));
    let xr = egui::Rect::from_center_size(egui::pos2(rect.right() - 4.0 - xw / 2.0, rect.center().y), Vec2::splat(xw));
    let hover_x = resp.hovered() && ui.input(|i| i.pointer.hover_pos()).map_or(false, |p| xr.contains(p));
    let close = resp.clicked() && resp.interact_pointer_pos().map_or(false, |p| xr.contains(p));
    let p = ui.painter();
    let bg = if selected { Color32::WHITE } else if resp.hovered() { Color32::from_gray(220) } else { Color32::from_gray(205) };
    p.rect_filled(rect, egui::Rounding { nw: 6.0, ne: 6.0, sw: 0.0, se: 0.0 }, bg);
    if selected { p.rect_filled(egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), 2.0)), 0.0, ACCENT); }
    p.galley(egui::pos2(rect.left() + pad, rect.center().y - galley.size().y / 2.0), galley.clone(), col);
    if hover_x { p.rect_filled(xr, 4.0, Color32::from_rgb(232, 17, 35)); }
    let st = egui::Stroke::new(1.4_f32, if hover_x { Color32::WHITE } else { Color32::from_gray(90) });
    let c = xr.center();
    p.line_segment([c + Vec2::new(-3.5, -3.5), c + Vec2::new(3.5, 3.5)], st);
    p.line_segment([c + Vec2::new(-3.5, 3.5), c + Vec2::new(3.5, -3.5)], st);
    if let Some(k) = num { p.text(egui::pos2(rect.center().x, rect.bottom() + 7.0), egui::Align2::CENTER_CENTER, k.to_string(), egui::FontId::proportional(10.0), Color32::from_gray(100)); }
    if resp.has_focus() { p.rect_stroke(rect.shrink(1.0), 4.0, egui::Stroke::new(2.5_f32, ACCENT)); }
    (resp.on_hover_text(tip), close)
}

/// Voce di menu: chiude il menu al clic.
fn mi(ui: &mut egui::Ui, text: &str, shortcut: &str, en: bool) -> bool {
    let c = ui.add_enabled(en, Button::new(text).shortcut_text(shortcut)).clicked();
    if c { ui.close_menu(); }
    c
}

/// Su Linux la finestra e' senza cornice di sistema: bordi e angoli diventano maniglie di
/// ridimensionamento, altrimenti la finestra resterebbe di dimensione fissa. Su macOS la
/// cornice e' quella nativa, quindi il ridimensionamento e' quello di sistema.
#[cfg(all(unix, not(target_os = "macos")))]
fn resize_grips(ctx: &egui::Context) {
    use egui::viewport::ResizeDirection as D;
    let r = ctx.screen_rect();
    let (t, c) = (6.0_f32, 14.0_f32); // spessore dei bordi, lato degli angoli
    let items: [(egui::Rect, D, egui::CursorIcon); 8] = [
        (egui::Rect::from_min_max(egui::pos2(r.left() + c, r.top()), egui::pos2(r.right() - c, r.top() + t)), D::North, egui::CursorIcon::ResizeVertical),
        (egui::Rect::from_min_max(egui::pos2(r.left() + c, r.bottom() - t), egui::pos2(r.right() - c, r.bottom())), D::South, egui::CursorIcon::ResizeVertical),
        (egui::Rect::from_min_max(egui::pos2(r.left(), r.top() + c), egui::pos2(r.left() + t, r.bottom() - c)), D::West, egui::CursorIcon::ResizeHorizontal),
        (egui::Rect::from_min_max(egui::pos2(r.right() - t, r.top() + c), egui::pos2(r.right(), r.bottom() - c)), D::East, egui::CursorIcon::ResizeHorizontal),
        (egui::Rect::from_min_max(egui::pos2(r.left(), r.top()), egui::pos2(r.left() + c, r.top() + c)), D::NorthWest, egui::CursorIcon::ResizeNwSe),
        (egui::Rect::from_min_max(egui::pos2(r.right() - c, r.top()), egui::pos2(r.right(), r.top() + c)), D::NorthEast, egui::CursorIcon::ResizeNeSw),
        (egui::Rect::from_min_max(egui::pos2(r.left(), r.bottom() - c), egui::pos2(r.left() + c, r.bottom())), D::SouthWest, egui::CursorIcon::ResizeNeSw),
        (egui::Rect::from_min_max(egui::pos2(r.right() - c, r.bottom() - c), egui::pos2(r.right(), r.bottom())), D::SouthEast, egui::CursorIcon::ResizeNwSe),
    ];
    for (i, (rect, dir, cursor)) in items.into_iter().enumerate() {
        egui::Area::new(egui::Id::new(("ridimensiona", i)))
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                let resp = ui.allocate_response(rect.size(), sense_no_focus(false, true));
                if resp.hovered() { ctx.set_cursor_icon(cursor); }
                if resp.drag_started() { ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir)); }
            });
    }
}

/// Opzioni della coda CUPS dentro la finestra di stampa (macOS/Linux): vassoio,
/// qualita', colore... Si salvano in `drv_mode` per quella stampante. Il fronte/retro,
/// che nella finestra Stampa ha il suo riquadro, si omette quando `skip_duplex` e' vero.
#[cfg(not(windows))]
fn cups_options(ui: &mut egui::Ui, printer: &str, drv_printer: &mut String, drv_mode: &mut String, skip_duplex: bool) {
    if printer.is_empty() {
        ui.label(RichText::new(t("Scegli prima una stampante", "Choose a printer first")).weak());
        return;
    }
    if printer != drv_printer.as_str() { // stampante cambiata: si riparte dalle sue impostazioni
        drv_printer.clear();
        drv_mode.clear();
        *drv_printer = printer.to_string();
    }
    let opts = spool::options(printer);
    if opts.is_empty() {
        ui.label(RichText::new(t("La coda CUPS non riporta opzioni (driver senza PPD?)", "The CUPS queue reports no options (driver without a PPD?)")).weak());
        return;
    }
    let raw = from_hex(drv_mode);
    let mut saved = spool::saved(if raw.is_empty() { None } else { Some(&raw) });
    let mut changed = false;
    for o in &opts {
        if skip_duplex && (o.key.eq_ignore_ascii_case("sides") || o.key.eq_ignore_ascii_case("Duplex")) { continue; }
        let cur = saved.iter().find(|(k, _)| *k == o.key).map(|(_, v)| v.clone()).unwrap_or_else(|| o.current.clone());
        ui.horizontal(|ui| {
            ui.label(format!("{}:", o.label));
            egui::ComboBox::from_id_salt(("cups", &o.key)).width(260.0).selected_text(cur.clone()).show_ui(ui, |ui| {
                for v in &o.values {
                    if ui.selectable_label(cur == *v, v).clicked() {
                        saved.retain(|(k, _)| *k != o.key);
                        saved.push((o.key.clone(), v.clone()));
                        changed = true;
                    }
                }
            });
        });
    }
    if changed {
        let s = saved.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(";");
        *drv_mode = to_hex(s.as_bytes());
    }
}

impl App {
    fn form_window(&mut self, ctx: &egui::Context) {
        let Some((di, fi, mut text, first)) = self.form_edit.take() else { return };
        if di >= self.docs.len() || fi >= self.docs[di].form.len() { return; }
        let fld = self.docs[di].form[fi].clone();
        let mut open = true;
        let mut done = false;
        let mut cancel = false;
        egui::Window::new(t("Compila il campo", "Fill in the field")).open(&mut open).collapsible(false).resizable(false)
            .pivot(egui::Align2::CENTER_CENTER).default_pos(ctx.screen_rect().center()).show(ctx, |ui| {
            ui.set_min_width(340.0);
            if fld.kind == FormKind::Choice && !fld.options.is_empty() {
                for opt in &fld.options {
                    if ui.selectable_label(&text == opt, opt).clicked() { text = opt.clone(); }
                }
            }
            let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(340.0));
            if first { r.request_focus(); }
            ui.horizontal(|ui| {
                if ui.add(Button::new(RichText::new(t("Conferma", "Confirm")).strong().color(Color32::WHITE)).fill(ACCENT).min_size(Vec2::new(120.0, 32.0))).clicked() { done = true; }
                if ui.add(Button::new(t("Annulla", "Cancel")).min_size(Vec2::new(100.0, 32.0))).clicked() { cancel = true; }
            });
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) { done = true; }
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) { cancel = true; }
        });
        if done {
            let d = &mut self.docs[di];
            d.form[fi].value = text;
            let f2 = d.form[fi].clone();
            apply_form_value(&mut d.pdf, &f2);
            d.form_dirty = true;
            let page = f2.page;
            d.tex.retain(|k, _| k.0 != page);
            self.pv = None; self.pv_raw = None;
        } else if open && !cancel {
            self.form_edit = Some((di, fi, text, false));
        }
    }
    fn save_filled_copy(&mut self, di: usize) {
        let d = &self.docs[di];
        let stem = d.path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "documento".into());
        let mut dlg = rfd::FileDialog::new().set_title(t("Salva copia compilata", "Save filled copy"))
            .set_file_name(format!("{stem} (compilato).pdf")).add_filter("PDF", &["pdf"]);
        if let Some(dir) = d.path.parent() { dlg = dlg.set_directory(dir); }
        let Some(mut path) = dlg.save_file() else { return };
        if path.extension().map(|e| e.to_string_lossy().to_lowercase()) != Some("pdf".to_string()) { path.set_extension("pdf"); }
        if path == self.docs[di].path {
            self.msg = t("Non sovrascrivo l'originale: scegli un altro nome.", "I will not overwrite the original: choose another name.").into();
            self.msg_at = Some(Instant::now());
            return;
        }
        let tmp = pdfprotect::tmp_path(&path);
        let saved = self.docs[di].pdf.save_to_file(&tmp);
        if saved.is_ok() { let _ = write_choice_values(&tmp, &self.docs[di].form); }
        match saved {
            Ok(_) => {
                let msg = if lang::english() { format!("Filled copy saved: {}", path.display()) } else { format!("Copia compilata salvata: {}", path.display()) };
                self.queue_save(tmp, path, msg, pdfprotect::AfterSave::FilledCopy(di));
            }
            Err(e) => { let _ = std::fs::remove_file(&tmp); self.msg = format!("Salvataggio non riuscito: {e}"); self.msg_at = Some(Instant::now()); }
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        if self.form_edit.is_some() { self.form_window(ctx); }
        // PDF aperti dal Finder (doppio clic, Apri con) mentre il programma era gia' avviato
        #[cfg(target_os = "macos")]
        for p in mac_open::take() { self.open(p); }
        let before = self.st.clone();
        self.dlg_focus.frame_focused = ctx.memory(|m| m.focused());
        if !self.started {
            self.started = true;
            #[cfg(target_os = "macos")]
            mac_menu::install(); // menu dell'app in italiano (AppKit lo crea in inglese)
        }
        // Avvio finestra (stessa correzione della versione Windows): lo stato puo' dire
        // "ingrandita" mentre il rettangolo resta quello ridotto e spostato in basso, soprattutto
        // con with_active(false) ("secondo piano"). Quindi non basta controllare `maximized`:
        // si verifica anche che la larghezza reale copra quasi tutto il monitor e, se non e'
        // cosi', si forza un ripristino+ingrandimento nei primi fotogrammi, anche in secondo
        // piano. La dimensione minima si applica solo a finestra assestata: impostarla alla
        // creazione, insieme a with_maximized, e' una delle cause del rettangolo sbagliato.
        // Su Wayland posizione e stato possono non essere noti (None): in quel caso ci si fida
        // dello stato e decide il compositor.
        if self.boot < 3 {
            self.boot_frames += 1;
            ctx.request_repaint();
            let (maxed, inner_w, monitor_w) = ctx.input(|i| {
                let v = i.viewport();
                (v.maximized, v.inner_rect.map(|r| r.width()), v.monitor_size.map(|s| s.x))
            });
            let really_max = maxed == Some(true) && match (inner_w, monitor_w) {
                (Some(w), Some(m)) if m > 0.0 => w >= m * 0.92,
                _ => true,
            };
            if !self.st.start_max || really_max {
                if self.boot_frames >= 3 {
                    ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(800.0, 500.0)));
                    self.boot = 3;
                }
            } else if self.boot == 0 && self.boot_frames >= 3 {
                if maxed == Some(true) {
                    // dice ingrandita ma il rettangolo e' quello ridotto: Maximized(true) da solo
                    // sarebbe un no-op, serve prima ripristinare
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                    self.boot = 1;
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                    self.boot = 2;
                }
                self.boot_frames = 0;
            } else if self.boot == 1 && self.boot_frames >= 2 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                self.boot = 2;
                self.boot_frames = 0;
            } else if self.boot == 2 && self.boot_frames >= 5 {
                ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(egui::vec2(800.0, 500.0)));
                self.boot = 3;
            }
        }
        // PDF inviati da un secondo avvio del programma: si aprono qui, in nuove schede
        // controllo aggiornamenti: il risultato arriva dal thread che interroga GitHub
        if let Some(rx) = self.upd.take() {
            match rx.try_recv() {
                Ok((m, u)) => { self.upd_msg = m; self.upd_url = u; }
                Err(std::sync::mpsc::TryRecvError::Empty) => { self.upd = Some(rx); ctx.request_repaint_after(Duration::from_millis(250)); }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => { self.upd_msg = "Controllo non riuscito".into(); }
            }
        }
        // installazione diretta dell'ultima release: messaggi di avanzamento dal thread
        if let Some(rx) = self.inst.take() {
            let mut running = true;
            while running {
                match rx.try_recv() {
                    Ok(InstMsg::Step(s)) => self.inst_msg = s.to_string(),
                    Ok(InstMsg::Done(Ok(m))) => { self.inst_msg = m; running = false; }
                    Ok(InstMsg::Done(Err(e))) => { self.inst_msg = e; running = false; }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => { running = false; if self.inst_msg.is_empty() { self.inst_msg = "Installazione non riuscita".into(); } }
                }
            }
            if running { self.inst = Some(rx); ctx.request_repaint_after(Duration::from_millis(250)); }
        }
        let msgs: Vec<Ipc> = self.ipc.as_ref().map(|r| r.try_iter().collect::<Vec<Ipc>>()).unwrap_or_default();
        if !msgs.is_empty() && !self.st.background { // in secondo piano: i file si aprono senza portare la finestra davanti
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        for m in msgs { if let Ipc::Open(p) = m { self.open(p); } }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for p in dropped { self.open(p); }
        let dlg = self.dlg_open(); // con un dialogo aperto le scorciatoie sotto non agiscono
        let (mut o, mut pd, mut q, mut all, mut save_filled) = (false, false, false, false, false);
        ctx.input_mut(|i| {
            o |= i.consume_key(egui::Modifiers::COMMAND, egui::Key::O);
            q |= i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::P);
            pd |= i.consume_key(egui::Modifiers::COMMAND, egui::Key::P);
        });
        if dlg { o = false; pd = false; q = false; }
        if ctx.input(|i| i.key_pressed(egui::Key::F11)) { self.fs = !self.fs; ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fs)); }
        if self.fs && !dlg && self.dlg_focus.frame_focused.is_none() && !ctx.memory(|m| m.any_popup_open())
            && self.quick_wait.is_none()
            && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.fs = false; ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
        }
        if let Tab::Doc(i) = self.tab {
            if !dlg && !ctx.wants_keyboard_input() {
                let step = if self.st.facing { 2 } else { 1 }; // pagine affiancate: due per volta
                let (nx, pv, z) = ctx.input(|i| (i.key_pressed(egui::Key::PageDown) || i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::PageUp) || i.key_pressed(egui::Key::ArrowLeft), i.zoom_delta()));
                if let Some(d) = self.docs.get_mut(i) {
                    if nx && d.cur + step < d.sizes.len() { d.cur += step; }
                    if pv && d.cur > 0 { d.cur = d.cur.saturating_sub(step); }
                    if z != 1.0 { d.zoom = (d.zoom * z).clamp(0.3, 4.0); }
                }
            }
        }

        // ---- UNICA barra = barra del titolo: [icona][File][schede ............][trascina][stampa][- o x] ----
        let (mut ctrl_w, mut next_t, mut prev_t) = (false, false, false);
        ctx.input_mut(|i| {
            prev_t = i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Tab);
            next_t = i.consume_key(egui::Modifiers::COMMAND, egui::Key::Tab);
            ctrl_w = i.consume_key(egui::Modifiers::COMMAND, egui::Key::W);
        });
        if dlg { ctrl_w = false; next_t = false; prev_t = false; }
        let typing = ctx.wants_keyboard_input();
        let mut sel_all = false;
        let mut no_text = false;
        let (mut search_next, mut search_prev) = (false, false);
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F)) { if !dlg { self.search_focus = true; } }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma)) { if !dlg { self.show_cfg = true; self.cfg = self.st.clone(); } }
        if !typing && !dlg {
            ctx.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, egui::Key::H) { self.pan = true; }
                if i.consume_key(egui::Modifiers::NONE, egui::Key::T) { self.pan = false; }
            });
        }
        let mut copy_req = !typing && !dlg && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy)));
        if !typing && !dlg { ctx.input_mut(|i| { sel_all = i.consume_key(egui::Modifiers::COMMAND, egui::Key::A); }); }
        let n_docs = self.docs.len();
        if n_docs > 0 {
            let i = if let Tab::Doc(i) = self.tab { i } else { 0 };
            if next_t { self.tab = Tab::Doc((i + 1) % n_docs); self.scroll_tab = true; }
            if prev_t { self.tab = Tab::Doc((i + n_docs - 1) % n_docs); self.scroll_tab = true; }
        }
        let has_docs = n_docs > 0;
        let cur_doc = if let Tab::Doc(i) = self.tab { Some(i) } else { None };
        let maxed = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let mut close: Option<usize> = None;
        let (mut tabs_w, mut tabs_avail) = (0.0_f32, 0.0_f32);
        let mut reorder: Option<(usize, usize)> = None;
        let (mut close_all, mut show_info, mut quit, mut fs_toggle) = (false, false, false, false);
        let mut share_act: Option<share::Act> = None;
        let want_scroll = std::mem::take(&mut self.scroll_tab);
        // su macOS la finestra ha la barra del titolo e i pulsanti nativi: la barra qui sotto
        // (File, stampa, strumenti e schede) puo' restare fissa oppure a scomparsa, e compare
        // portando il mouse in cima alla finestra. Sulle altre piattaforme resta sempre visibile
        // perche' contiene anche i pulsanti della finestra.
        let macos = cfg!(target_os = "macos");
        let bar_h = if self.tabs_overflow { 52.0 } else { 38.0 };
        // la barra non sparisce appena il mouse se ne va: resta 3 secondi, e se ci si clicca
        // sopra (File, stampa, schede) resta 2 secondi in piu' ed evidenziata
        let hot = ctx.pointer_latest_pos().map_or(false, |p| p.y <= ctx.screen_rect().top() + bar_h + 2.0);
        let now = Instant::now();
        let was_visible = !macos || self.st.tabs_pin || self.docs.is_empty() || self.tab_drag.is_some()
            || hot || now < self.bar_hide;
        // menu di File aperto: la barra non si ritira mentre lo si usa
        let popup = macos && was_visible && ctx.memory(|m| m.any_popup_open());
        if macos && !self.st.tabs_pin && (hot || self.tab_drag.is_some() || popup) {
            self.bar_hide = now + Duration::from_secs(3);
        }
        if macos && !self.st.tabs_pin && hot && ctx.input(|i| i.pointer.any_click()) {
            self.bar_hide = self.bar_hide.max(now + Duration::from_secs(2));
            self.bar_lit = now + Duration::from_secs(2);
        }
        let bar_lit = macos && now < self.bar_lit;
        let bar_visible = was_visible;
        if bar_visible {
        egui::TopBottomPanel::top("top")
            .exact_height(if self.tabs_overflow { 52.0 } else { 38.0 })
            .frame(egui::Frame::none().fill(if bar_lit { BAR_LIT } else { BAR }).inner_margin(egui::Margin::symmetric(6.0, 3.0)))
            .show(ctx, |ui| {
                // tutta la barra e' una maniglia: trascinando negli spazi liberi si sposta la finestra; doppio clic = ingrandisci/ripristina
                let bar = ui.interact(ui.max_rect(), egui::Id::new("titlebar_drag"), sense_no_focus(true, true));
                if bar.drag_started() { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
                if bar.double_clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maxed)); }
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !macos { // su macOS ci sono i pulsanti nativi della barra del titolo
                            if icon_btn(ui, Ic::Close, t("Chiudi", "Close"), true) { quit = true; }
                            if icon_btn(ui, Ic::Max, if maxed { t("Ripristina", "Restore") } else { t("Massimizza", "Maximize") }, true) { ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maxed)); }
                            if icon_btn(ui, Ic::Min, t("Riduci a icona", "Minimize"), true) { ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)); }
                            ui.separator();
                        }
                        all |= icon_btn(ui, Ic::All, t("STAMPA TUTTO / A GRUPPO: scegli le pagine di ogni scheda e stampa tutto insieme", "PRINT ALL / GROUP: choose the pages of every tab and print them together"), has_docs);
                        q |= icon_btn(ui, Ic::Quick, t("Stampa subito: scheda corrente, ultime impostazioni (Ctrl+Maiusc+P)", "Print now: current tab, last settings (Ctrl+Shift+P)"), cur_doc.is_some());
                        pd |= icon_btn(ui, Ic::Preview, t("Stampa… con anteprima (Ctrl+P)", "Print… with preview (Ctrl+P)"), cur_doc.is_some());
                        ui.separator();
                        if icon_btn_a(ui, Ic::Pan, t("Sposta la pagina con il mouse (H)", "Move the page with the mouse (H)"), cur_doc.is_some(), self.pan) { self.pan = true; }
                        if icon_btn_a(ui, Ic::Sel, t("Seleziona testo (T)", "Select text (T)"), cur_doc.is_some(), !self.pan) { self.pan = false; }
                        if icon_btn_a(ui, Ic::Thumbs, t("Mini anteprime delle pagine a sinistra", "Page thumbnails on the left"), cur_doc.is_some(), self.st.thumbs) {
                            self.st.thumbs = !self.st.thumbs;
                            if self.st.thumbs { self.st.facing = false; } // miniature e pagine affiancate non stanno insieme
                        }
                        let (_, drag) = ui.allocate_exact_size(Vec2::new(56.0, 28.0), sense_no_focus(true, true));
                        if drag.drag_started() { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
                        if drag.double_clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maxed)); }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.image(egui::load::SizedTexture::new(self.logo.id(), Vec2::splat(24.0)));
                            ui.menu_button(RichText::new("File").strong().color(ACCENT), |ui| {
                                ui.set_min_width(260.0);
                                if mi(ui, t("Apri…", "Open…"), "Ctrl+O", true) { o = true; }
                                if mi(ui, t("Chiudi scheda", "Close tab"), "Ctrl+W", cur_doc.is_some()) { ctrl_w = true; }
                                if mi(ui, t("Chiudi tutte le schede", "Close all tabs"), "", has_docs) { close_all = true; }
                                ui.separator();
                                if mi(ui, t("Copia testo selezionato", "Copy selected text"), "Ctrl+C", cur_doc.is_some()) { copy_req = true; }
                                if mi(ui, t("Seleziona tutto il testo", "Select all text"), "Ctrl+A", cur_doc.is_some()) { sel_all = true; }
                                ui.separator();
                                if mi(ui, t("Salva copia compilata…", "Save filled copy…"), "", cur_doc.map(|i| !self.docs[i].form.is_empty()).unwrap_or(false)) { save_filled = true; }
                                if mi(ui, t("Stampa…", "Print…"), "Ctrl+P", cur_doc.is_some()) { pd = true; }
                                if mi(ui, t("Stampa subito", "Print now"), if lang::english() { "Ctrl+Shift+P" } else { "Ctrl+Maiusc+P" }, cur_doc.is_some()) { q = true; }
                                if mi(ui, t("STAMPA TUTTO / A GRUPPO…", "PRINT ALL / GROUP…"), "", has_docs) { all = true; }
                                ui.add_enabled_ui(cur_doc.is_some(), |ui| {
                                    ui.menu_button(t("Condividi…", "Share…"), |ui| {
                                        ui.set_min_width(330.0);
                                        if mi(ui, t("Copia file (incollalo in WhatsApp o e-mail)", "Copy file (paste it in WhatsApp or e-mail)"), "", true) { share_act = Some(share::Act::CopyFile); }
                                        if mi(ui, t("Invia via e-mail…", "Send by e-mail…"), "", true) { share_act = Some(share::Act::Mail); }
                                        if mi(ui, t("Apri WhatsApp Web…", "Open WhatsApp Web…"), "", true) { share_act = Some(share::Act::WhatsApp); }
                                        ui.separator();
                                        if mi(ui, t("Copia percorso", "Copy path"), "", true) { share_act = Some(share::Act::CopyPath); }
                                        if mi(ui, t("Mostra nella cartella", "Show in folder"), "", true) { share_act = Some(share::Act::Reveal); }
                                    });
                                });
                                ui.menu_button(t("Stampante", "Printer"), |ui| {
                                    for p in &self.printers {
                                        if ui.selectable_label(self.st.printer == *p, p.as_str()).clicked() { self.st.printer = p.clone(); ui.close_menu(); }
                                    }
                                });
                                ui.menu_button(t("Pagine per foglio", "Pages per sheet"), |ui| {
                                    for k in NUPS {
                                        if ui.selectable_label(self.st.nup == k, if lang::english() { format!("{k} per sheet") } else { format!("{k} su 1") }).clicked() { self.st.nup = k; ui.close_menu(); }
                                    }
                                });
                                ui.separator();
                                if mi(ui, t("Schermo intero", "Full screen"), "F11", true) { fs_toggle = true; }
                                let r = ui.checkbox(&mut self.st.thumbs, t("Mini anteprime delle pagine", "Page thumbnails"))
                                    .on_hover_text(t("Mostra a sinistra le miniature di tutte le pagine: un clic porta a quella pagina", "Show thumbnails of every page on the left: one click goes to that page"));
                                if r.changed() && self.st.thumbs { self.st.facing = false; }
                                let r = ui.checkbox(&mut self.st.facing, t("Pagine affiancate (2 per volta)", "Facing pages (2 at a time)"))
                                    .on_hover_text(t("Mostra due pagine affiancate, come un libro aperto. La scelta viene salvata e resta al prossimo avvio", "Shows two facing pages, like an open book. The choice is saved and stays for the next start"));
                                if r.changed() && self.st.facing { self.st.thumbs = false; }
                                #[cfg(target_os = "macos")]
                                ui.checkbox(&mut self.st.tabs_pin, t("Fissa la barra delle schede", "Pin the tab bar"))
                                    .on_hover_text(t("Se non e' fissata, questa barra compare solo portando il mouse in cima alla finestra", "Unless pinned, this bar only appears when the mouse reaches the top of the window"));
                                ui.checkbox(&mut self.st.background, t("Apri sempre in secondo piano", "Always open in the background"))
                                    .on_hover_text(t("Aprendo altri PDF la finestra del programma non passa davanti: non perdi il focus su quello che stai usando", "Opening other PDFs does not bring the program window to the front, so you keep the focus on what you are using"));
                                ui.separator();
                                if mi(ui, t("Impostazioni…", "Settings…"), "Ctrl+,", true) { self.show_cfg = true; self.cfg = self.st.clone(); }
                                if mi(ui, t("Info", "About"), "", true) { show_info = true; }
                                if mi(ui, t("Esci", "Quit"), "", true) { quit = true; }
                            });
                            { // barra di scorrimento sotto le schede: compare solo quando servono, occupa 6 px e non le copre
                                let mut sc = egui::style::ScrollStyle::solid();
                                sc.bar_width = 5.0; sc.bar_inner_margin = 1.0; sc.bar_outer_margin = 0.0;
                                ui.spacing_mut().scroll = sc;
                                tabs_avail = ui.available_width();
                            }
                            egui::ScrollArea::horizontal().id_salt("tabs").drag_to_scroll(false).auto_shrink([false, false]).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    let mut rects: Vec<egui::Rect> = vec![];
                                    for i in 0..self.docs.len() {
                                        let sel = self.tab == Tab::Doc(i);
                                        let (r, x) = tab_widget(ui, &short(&self.docs[i].name, 24), sel, &self.docs[i].name, if self.tabs_overflow { Some(i + 1) } else { None });
                                        if x || r.middle_clicked() { close = Some(i); } else if r.clicked() { self.tab = Tab::Doc(i); }
                                        rects.push(r.rect);
                                        if r.drag_started() { self.tab_drag = Some(i); }
                                        if sel && want_scroll { r.scroll_to_me(Some(egui::Align::Center)); }
                                    }
                                    // trascinamento di una scheda: segno di inserimento e spostamento al rilascio
                                    if let Some(from) = self.tab_drag {
                                        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                        if let (Some(pp), false) = (ctx.input(|i| i.pointer.hover_pos().or(i.pointer.interact_pos())), rects.is_empty()) {
                                            let ins = rects.iter().filter(|r| r.center().x < pp.x).count();
                                            let x = if ins < rects.len() { rects[ins].left() - 1.0 } else { rects[rects.len() - 1].right() + 1.0 };
                                            let top = rects[0].top();
                                            ui.painter().line_segment([egui::pos2(x, top), egui::pos2(x, top + 26.0)], egui::Stroke::new(2.5_f32, ACCENT));
                                            if !ctx.input(|i| i.pointer.primary_down()) {
                                                let to = if ins > from { ins - 1 } else { ins };
                                                if to != from { reorder = Some((from, to)); }
                                                self.tab_drag = None;
                                            }
                                        } else { self.tab_drag = None; }
                                    }
                                    tabs_w = ui.min_rect().width();
                                });
                            });
                        });
                    });
                });
            });
        }
        // barra a scomparsa: una piccola maniglia in cima segnala dove ripresentarla
        if !bar_visible {
            let r = ctx.screen_rect();
            egui::Area::new(egui::Id::new("bar_hint")).fixed_pos(egui::pos2(r.center().x - 20.0, r.top() + 3.0)).show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(40.0, 4.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 2.0, Color32::from_gray(150));
                resp.on_hover_text(t("Porta il mouse qui per la barra con File, stampa e schede", "Move the mouse here for the bar with File, printing and tabs"));
            });
        }
        if quit { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
        if fs_toggle { self.fs = !self.fs; ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fs)); }
        if show_info { self.show_info = true; }
        if ctrl_w { close = cur_doc; }
        if save_filled { if let Some(i) = cur_doc { self.save_filled_copy(i); } }
        if let Some(act) = share_act { self.share_current(act, ctx); }
        if close_all { self.docs.clear(); self.tab = Tab::Home; self.show_print = false; self.pv = None; self.pv_raw = None; }
        if let Some((from, to)) = reorder { self.move_tab(from, to); }
        if tabs_w > 0.0 { // schede troppe per la barra: compaiono i numeri sotto le schede
            let ov = tabs_w > tabs_avail + 1.0;
            if ov != self.tabs_overflow { self.tabs_overflow = ov; ctx.request_repaint(); }
        }
        if let Some(i) = close.filter(|&i| i < self.docs.len()) {
            self.docs.remove(i);
            self.tab = match self.tab { Tab::Doc(j) if j == i => Tab::Home, Tab::Doc(j) if j > i => Tab::Doc(j - 1), t => t };
            self.show_print = false; self.pv = None; self.pv_raw = None;
        }

        // ---- testo selezionabile: carica i caratteri della pagina e gestisce "seleziona tutto" ----
        if close_all || close.is_some() { self.sel = None; }
        if let Tab::Doc(i) = self.tab {
            if i < self.docs.len() {
                let cur = self.docs[i].cur;
                if self.sel.as_ref().map_or(false, |s| s.doc != i || s.page != cur) { self.sel = None; }
                let searching = !self.search.is_empty();
                if sel_all || searching || ctx.input(|i| i.pointer.primary_pressed()) { self.ensure_chars(i, cur); } // il testo si legge solo quando serve
                if searching { self.ensure_ptext(i, cur); }
                if sel_all {
                    let boxed: Vec<usize> = self.docs[i].text[&cur].iter().enumerate().filter(|(_, c)| c.r[2] - c.r[0] > 0.01 && c.r[3] - c.r[1] > 0.01).map(|(k, _)| k).collect();
                    self.sel = match (boxed.first(), boxed.last()) { (Some(&a), Some(&b)) => Some(Sel { doc: i, page: cur, a, b }), _ => { no_text = true; None } };
                }
            }
        } else { self.sel = None; }

        // ---- mini anteprime: colonna a sinistra con le pagine del documento ----
        if self.st.thumbs && !self.st.facing {
            if let Tab::Doc(i) = self.tab {
                if i < self.docs.len() {
                    let cur = self.docs[i].cur;
                    let mut go = None;
                    egui::SidePanel::left("mini_pagine").exact_width(148.0).resizable(false)
                        .frame(egui::Frame::none().fill(Color32::from_rgb(236, 237, 240)).inner_margin(egui::Margin::symmetric(6.0, 6.0)))
                        .show(ctx, |ui| {
                            let n = self.docs[i].sizes.len();
                            ui.label(RichText::new(if lang::english() { format!("Pages · {n}") } else { format!("Pagine · {n}") }).strong().size(13.0));
                            ui.add_space(4.0);
                            egui::ScrollArea::vertical().id_salt("mini_scroll").auto_shrink([false, false]).show_rows(ui, 166.0, n, |ui, range| {
                                for p in range {
                                    let ratio = { let (pw, ph) = self.docs[i].sizes[p]; (ph / pw).max(0.1) };
                                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 166.0), egui::Sense::click());
                                    if resp.has_focus() { ui.painter().rect_stroke(rect.shrink(2.0), 4.0, egui::Stroke::new(2.5_f32, ACCENT)); }
                                    let ctx2 = ui.ctx().clone();
                                    if let Some(t) = self.thumb(&ctx2, i, p) {
                                        let w = (rect.width() - 20.0).min(104.0);
                                        let h = (w * ratio).min(142.0);
                                        let img = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 4.0 + h / 2.0), Vec2::new(w, h));
                                        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                                        ui.painter().image(t.id(), img, uv, Color32::WHITE);
                                        let col = if p == cur { ACCENT } else { Color32::from_gray(160) };
                                        ui.painter().rect_stroke(img, 2.0, egui::Stroke::new(if p == cur { 2.0 } else { 1.0 }, col));
                                        ui.painter().text(egui::pos2(rect.center().x, img.bottom() + 9.0), egui::Align2::CENTER_CENTER,
                                            format!("{}", p + 1), egui::FontId::proportional(11.0), if p == cur { ACCENT } else { Color32::from_gray(90) });
                                    }
                                    if resp.clicked() { go = Some(p); }
                                    resp.on_hover_text(if lang::english() { format!("Go to page {}", p + 1) } else { format!("Vai a pagina {}", p + 1) });
                                }
                            });
                        });
                    if let Some(p) = go {
                        self.docs[i].cur = p;
                        self.sel = None;
                        self.scroll_reset = Some(false);
                    }
                }
            }
        }

        // ---- area documento: occupa tutto lo spazio rimasto ----
        egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::from_rgb(107, 114, 128))).show(ctx, |ui| match self.tab {
            Tab::Home => {
                egui::Frame::none().fill(Color32::WHITE).show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    ui.vertical_centered(|ui| {
                        ui.add_space(80.0);
                        ui.image(egui::load::SizedTexture::new(self.logo.id(), Vec2::splat(96.0)));
                        ui.heading("PDF Reader CP");
                        ui.label(t("Trascina qui un PDF oppure premi Apri.", "Drag a PDF here or press Open."));
                        if ui.button(t("Apri PDF…", "Open PDF…")).clicked() { o = true; }
                    });
                });
            }
            Tab::Doc(i) => {
                if i >= self.docs.len() { return; }
                let (cur, zoom, fp) = (self.docs[i].cur, self.docs[i].zoom, self.docs[i].fitpage);
                let n_pages = self.docs[i].sizes.len();
                let pair = self.st.facing && cur + 1 < n_pages; // pagine affiancate: due per volta
                let gap = 10.0;
                let av = ui.available_size();
                let mut dims: Vec<(usize, f32, f32)> = Vec::with_capacity(2);
                for k in 0..if pair { 2 } else { 1 } {
                    let p = (cur + k).min(n_pages - 1);
                    let (pw, ph) = self.docs[i].sizes[p];
                    let maxw = if pair { ((av.x - gap - 18.0) / 2.0).max(60.0) } else { (av.x - 16.0).max(60.0) };
                    let maxh = (av.y - 8.0).max(60.0);
                    let base = if fp || pair { maxw.min(maxh * pw / ph) } else { maxw };
                    let w = (base * zoom).max(50.0);
                    dims.push((p, w, w * ph / pw));
                }
                let sz = (dims.iter().map(|d| d.1).sum::<f32>() as i32, dims.iter().map(|d| d.2).fold(0.0_f32, f32::max) as i32);
                if sz != self.last_size { self.last_size = sz; self.last_change = Instant::now(); }
                // salto al risultato della ricerca: lo porta in vista (con le pagine affiancate cambia gia' pagina)
                let target_y = if self.jump && !pair {
                    let (ph, h) = (self.docs[i].sizes[cur].1, dims[0].2);
                    self.docs[i].text.get(&cur).and_then(|c| self.search_hit.filter(|(p, _)| *p == cur).and_then(|(_, st)| c.get(st)).filter(|c| c.r[3] > c.r[1]).map(|c| ((ph - c.r[3]) / ph * h - 100.0).max(0.0)))
                } else { None };
                let mut sa = egui::ScrollArea::both().id_salt((i, cur, pair)).auto_shrink([false; 2]).drag_to_scroll(self.pan);
                if let Some(y) = target_y { sa = sa.vertical_scroll_offset(y); }
                else if let Some(bottom) = self.scroll_reset.take() { sa = sa.vertical_scroll_offset(if bottom { 1.0e9 } else { 0.0 }); }
                let out = sa.show(ui, |ui| {
                    ui.add_space(8.0);
                    if pair {
                        let total = dims[0].1 + gap + dims[1].1;
                        ui.horizontal(|ui| {
                            ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                            for (k, &(p, w, h)) in dims.iter().enumerate() {
                                if k > 0 { ui.add_space(gap); }
                                let (n, c) = self.page_view(ui, ctx, i, p, w, h, false);
                                no_text |= n; copy_req |= c;
                            }
                        });
                    } else {
                        let (p, w, h) = dims[0];
                        let (n, c) = self.page_view(ui, ctx, i, p, w, h, true);
                        no_text |= n; copy_req |= c;
                    }
                });
                if target_y.is_some() { self.jump = false; }
                // scorrendo oltre il fondo (o l'inizio) della pagina con rotella, touchpad o mano si passa alla pagina successiva (o precedente)
                let step = if self.st.facing { 2 } else { 1 };
                let max_off = (out.content_size.y - out.inner_rect.height()).max(0.0);
                let dy = ctx.input(|i| i.raw_scroll_delta.y + if self.pan && i.pointer.primary_down() { i.pointer.delta().y } else { 0.0 });
                if dy != 0.0 {
                    if self.over_at.elapsed() > Duration::from_millis(450) { self.over_acc = 0.0; }
                    self.over_at = Instant::now();
                    if dy < 0.0 && self.edge.1 { self.over_acc += -dy; }
                    else if dy > 0.0 && self.edge.0 { self.over_acc -= dy; }
                    else { self.over_acc = 0.0; }
                }
                self.edge = (out.state.offset.y <= 0.5, out.state.offset.y >= max_off - 0.5);
                if self.over_acc >= 140.0 && cur + step < n_pages {
                    self.docs[i].cur = cur + step; self.over_acc = 0.0; self.edge = (true, false); ctx.request_repaint();
                } else if self.over_acc <= -140.0 && cur > 0 {
                    self.docs[i].cur = cur.saturating_sub(step); self.over_acc = 0.0; self.edge = (false, true); self.scroll_reset = Some(true); ctx.request_repaint();
                } else if self.over_acc.abs() >= 140.0 { self.over_acc = 0.0; }
            }
        });

        if no_text { self.toast(t("Questa pagina non contiene testo selezionabile (immagine scansionata?)", "This page contains no selectable text (scanned image?)").into()); }
        if copy_req {
            match self.selected_text() {
                Some(t) => { ctx.copy_text(t); self.toast(lang::t("Testo copiato negli appunti", "Text copied to the clipboard").into()); }
                None => self.toast(lang::t("Seleziona prima del testo: trascina il mouse sulla pagina", "Select some text first: drag the mouse over the page").into()),
            }
        }

        // ---- comandi pagina/zoom: barra fluttuante in basso (non toglie spazio al documento) ----
        let kstep = if self.st.facing { 2 } else { 1 };
        if let Tab::Doc(i) = self.tab {
            if let Some(d) = self.docs.get_mut(i) {
                egui::Area::new(egui::Id::new("nav")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -14.0]).show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button("<").clicked() && d.cur > 0 { d.cur = d.cur.saturating_sub(kstep); }
                            ui.label(format!("{} / {}", d.cur + 1, d.sizes.len()));
                            if ui.button(">").clicked() && d.cur + kstep < d.sizes.len() { d.cur += kstep; }
                            ui.separator();
                            if ui.button("-").clicked() { d.zoom = (d.zoom - 0.1).max(0.3); }
                            ui.label(format!("{:.0}%", d.zoom * 100.0));
                            if ui.button("+").clicked() { d.zoom = (d.zoom + 0.1).min(4.0); }
                            if ui.button(if d.fitpage { t("Pagina", "Page") } else { t("Larghezza", "Width") }).on_hover_text(t("Adatta a larghezza / pagina intera", "Fit to width / whole page")).clicked() { d.fitpage = !d.fitpage; d.zoom = 1.0; }
                            ui.separator();
                            let r = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(t("Cerca nel PDF…", "Search in the PDF…")).desired_width(170.0));
                            if self.search_focus { r.request_focus(); self.search_focus = false; }
                            if r.changed() { self.search_hit = None; }
                            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !dlg {
                                if ui.input(|i| i.modifiers.shift) { search_prev = true; } else { search_next = true; }
                                r.request_focus();
                            }
                            if ui.button(t("Prec.", "Prev")).clicked() { search_prev = true; }
                            if ui.button(t("Succ.", "Next")).clicked() { search_next = true; }
                            if !self.search.is_empty() {
                                let q: Vec<char> = self.search.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect();
                                match d.ptext.get(&d.cur).map(|t| find_all(t, &q).len()) {
                                    Some(0) => { ui.label(t("nessun risultato in pagina", "no match on this page")); }
                                    Some(k) => { ui.label(if lang::english() { format!("{k} on this page") } else { format!("{k} in pagina") }); }
                                    None => {}
                                }
                            }
                        });
                    });
                });
            }
        }
        if search_next || search_prev {
            if let Tab::Doc(i) = self.tab { if i < self.docs.len() { self.search_step(i, search_next); ctx.request_repaint(); } }
        }
        if let Some(t) = self.msg_at {
            if t.elapsed().as_secs_f32() < 4.0 {
                egui::Area::new(egui::Id::new("toast")).anchor(egui::Align2::LEFT_BOTTOM, [14.0, -14.0]).show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| { ui.label(&self.msg); });
                });
                ctx.request_repaint_after(Duration::from_millis(500));
            } else { self.msg_at = None; }
        }

        // ---- azioni ----
        if o { self.pick(); }
        if let Some(i) = cur_doc.filter(|&i| i < self.docs.len()) {
            if pd { self.show_print = true; self.draft = self.st.clone(); self.drv_seen.clear(); self.sync_duplex_from_printer(true); self.prev = 0; self.pv = None; self.pv_raw = None; }
            // stampa subito: si aspetta 3 secondi con il riepilogo, per poter annullare
            // (con l'avviso disattivato dalle prossime stampe la stampa parte subito)
            if q {
                if self.st.quick_ask {
                    self.quick_wait = Some(QuickWait { at: Instant::now() + Duration::from_secs(3), id: self.docs[i].id });
                } else {
                    self.print_one(i);
                }
            }
        }
        if all { self.print_all(); }
        // ---- stampa subito in attesa: finestrella piccola sotto il tasto, con il riepilogo ----
        let mut q_annulla = false;
        let mut q_nascondi = false;
        if let Some(w) = &self.quick_wait {
            if !self.dlg_open() && !ctx.memory(|m| m.any_popup_open())
                && ctx.input(|i| i.key_pressed(egui::Key::Escape)) { q_annulla = true; }
            let left = w.at.saturating_duration_since(Instant::now()).as_secs_f32();
            egui::Area::new(egui::Id::new("quick_wait")).order(egui::Order::Foreground)
                .anchor(egui::Align2::RIGHT_TOP, [-96.0, bar_h + 8.0])
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).stroke(egui::Stroke::new(1.5_f32, ACCENT)).show(ui, |ui| {
                        ui.set_min_width(370.0);
                        ui.set_max_width(390.0);
                        ui.horizontal(|ui| {
                            ui.add(egui::Spinner::new().size(18.0));
                            ui.label(RichText::new(if lang::english() { format!("Printing in {left:.1} s") } else { format!("Stampa subito tra {left:.1} s") }).size(17.0).strong().color(ACCENT));
                        });
                        ui.add_space(4.0);
                        if let Some(d) = self.docs.iter().find(|d| d.id == w.id) {
                            let st = &self.st;
                            let nup = st.nup.max(1) as usize;
                            let pag = pages_for(st, d.cur, d.sizes.len()).len();
                            let fogli = ((pag + nup - 1) / nup) * st.poster_tiles() * st.copies.max(1) as usize;
                            let colore = match st.color {
                                ColorMode::Gray => t("bianco e nero", "black and white"),
                                ColorMode::Auto => t("automatico", "automatic"),
                                ColorMode::Color => t("colori", "color"),
                            };
                            ui.label(RichText::new(short(&d.name, 34)).small());
                            ui.label(RichText::new(if lang::english() {
                                format!("{} · {pag} pages · {fogli} sheets · {colore}", st.printer)
                            } else {
                                format!("{} · {pag} pagine · {fogli} fogli · {colore}", st.printer)
                            }).small());
                            let mut extra = if lang::english() { format!("{} copies", st.copies.max(1)) } else { format!("{} copie", st.copies.max(1)) };
                            let nup_txt = if nup > 1 { if lang::english() { format!(" · {nup} per sheet") } else { format!(" · {nup} su 1") } } else { String::new() };
                            extra += &nup_txt;
                            if st.poster { let (c, r) = st.poster_grid(); extra += &format!(" · poster {c}x{r}"); }
                            extra += match st.duplex {
                                Duplex::Queue => "",
                                Duplex::Off => if lang::english() { " · front only" } else { " · solo fronte" },
                                Duplex::Long => if lang::english() { " · duplex vertical" } else { " · fronte/retro verticale" },
                                Duplex::Short => if lang::english() { " · duplex horizontal" } else { " · fronte/retro orizzontale" },
                            };
                            ui.label(RichText::new(extra).weak().small());
                        }
                        ui.horizontal(|ui| {
                            if ui.add(Button::new(RichText::new(t("ANNULLA", "CANCEL")).size(15.0)).min_size(Vec2::new(110.0, 30.0))).clicked() { q_annulla = true; }
                            ui.label(RichText::new(t("premuto per sbaglio?", "pressed by mistake?")).weak().small());
                        });
                        ui.add_space(2.0);
                        if ui.add(Button::new(RichText::new(t("NON MOSTRARE PIÙ", "DON'T SHOW AGAIN")).size(14.0)).min_size(Vec2::new(190.0, 28.0)))
                            .on_hover_text(t("Toglie l'attesa e l'avviso dalle prossime stampe: si riattiva in Impostazioni > Stampa", "Removes the wait and the warning from the next prints: turn it back on in Settings > Printing"))
                            .clicked() { q_nascondi = true; }
                    });
                });
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        let q_scaduto = self.quick_wait.as_ref().map_or(false, |w| Instant::now() >= w.at);
        if q_annulla {
            self.quick_wait = None;
            self.toast(t("Stampa subito annullata", "Print now cancelled").into());
        } else if q_nascondi {
            // niente piu' attesa e avviso: la stampa parte subito e la scelta resta salvata
            self.st.quick_ask = false;
            self.st.save();
            if let Some(w) = self.quick_wait.take() {
                if let Some(i) = self.docs.iter().position(|d| d.id == w.id) { self.print_one(i); }
            }
            self.toast(t("Avviso disattivato: le prossime stampe partono subito (Impostazioni > Stampa per riattivarlo)", "Warning off: the next prints start right away (Settings > Printing to turn it back on)").into());
        } else if q_scaduto {
            if let Some(w) = self.quick_wait.take() {
                if let Some(i) = self.docs.iter().position(|d| d.id == w.id) { self.print_one(i); }
            }
        }
        // ---- stampa in corso: cerchio di caricamento finche' il lavoro non e' in coda nella stampante ----
        let mut cancel_print = false;
        if let Some(t) = &self.task {
            let testo = if lang::english() {
                format!("Sending to the printer…  {}/{} sheets · tab {}/{}", t.done.min(t.total), t.total, (t.di + 1).min(t.ids.len()), t.ids.len())
            } else {
                format!("Invio alla stampante…  {}/{} fogli · scheda {}/{}", t.done.min(t.total), t.total, (t.di + 1).min(t.ids.len()), t.ids.len())
            };
            egui::Area::new(egui::Id::new("printing")).order(egui::Order::Foreground).anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -16.0]).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(20.0));
                        ui.label(RichText::new(testo).strong());
                        if ui.small_button(lang::t("Annulla", "Cancel")).clicked() { cancel_print = true; }
                    });
                });
            });
        }
        if cancel_print { if let Some(t) = self.task.as_mut() { t.cancel = true; } }
        if self.task.is_some() { self.print_step(ctx); }
        // ---- stampa a gruppo: stesso cerchio di caricamento, un solo lavoro ----
        let mut cancel_group = false;
        if let Some(g) = &self.gjob {
            let pagine: usize = g.sheets.iter().map(|s| s.items.len()).sum();
            let testo = if lang::english() {
                format!("Group to the printer…  {}/{} sheets · {} pages", g.done.min(g.total), g.total, pagine)
            } else {
                format!("Gruppo alla stampante…  {}/{} fogli · {} pagine", g.done.min(g.total), g.total, pagine)
            };
            egui::Area::new(egui::Id::new("printing_group")).order(egui::Order::Foreground).anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -56.0]).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(20.0));
                        ui.label(RichText::new(testo).strong());
                        if ui.small_button(t("Annulla", "Cancel")).clicked() { cancel_group = true; }
                    });
                });
            });
        }
        if cancel_group { if let Some(g) = self.gjob.as_mut() { g.cancel = true; } }
        if self.gjob.is_some() { self.group_step(ctx); }
        // ---- salvataggio in PDF: stesso cerchio di caricamento, un foglio per volta ----
        let mut cancel_pdf = false;
        if let Some(p) = &self.pdftask {
            let testo = if lang::english() {
                format!("Saving to PDF…  {}/{} pages · {}", p.done.min(p.total), p.total, short(&p.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), 28))
            } else {
                format!("Salvataggio in PDF…  {}/{} pagine · {}", p.done.min(p.total), p.total, short(&p.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), 28))
            };
            egui::Area::new(egui::Id::new("saving_pdf")).order(egui::Order::Foreground).anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -96.0]).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(20.0));
                        ui.label(RichText::new(testo).strong());
                        if ui.small_button(t("Annulla", "Cancel")).clicked() { cancel_pdf = true; }
                    });
                });
            });
        }
        if cancel_pdf { if let Some(p) = self.pdftask.as_mut() { p.cancel = true; } }
        if self.pdftask.is_some() { self.pdf_step(ctx); }
        if self.show_pall { self.pall_window(ctx); }
        if self.show_cfg { self.settings_window(ctx); }
        if !self.show_print { self.pa_mode = false; }
        if self.show_print { if let Tab::Doc(i) = self.tab { self.print_dialog(ctx, i); } else { self.show_print = false; } }
        if self.pwd.is_some() { self.pwd_window(ctx); }
        if self.show_info {
            let keys = self.dlg_keys(ctx, Dlg::Info);
            let mut open = true;
            let mut close_info = keys.enter || keys.esc;
            let (mut id_first, mut id_last) = (None, None);
            egui::Window::new(t("Informazioni", "About")).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.image(egui::load::SizedTexture::new(self.logo.id(), Vec2::splat(72.0)));
                    ui.heading("PDF Reader CP");
                    ui.label(t("Programma opensource progettato da Peppe CP con l'aiuto della IA.", "Open source program designed by Peppe CP with the help of AI."));
                    ui.label(RichText::new(if lang::english() { format!("Version {}", app_version()) } else { format!("Versione {}", app_version()) }).weak());
                    ui.add_space(8.0);
                    ui.separator();
                    ui.scope(|ui| {
                        ui.set_max_width(430.0);
                        ui.label(t("Se vuoi contribuire al mio lavoro ti lascio in basso il pulsante per contribuire anche con una piccola donazione simbolica visto il tempo che ti farò risparmiare per stampare grossi quantitativi di pdf ;-)", "If you want to support my work, the button below is for a small symbolic donation, given the time it saves you when printing large amounts of PDFs ;-)"));
                    });
                    ui.add_space(6.0);
                    let r = ui.add(Button::new(RichText::new(t("Dona con PayPal", "Donate with PayPal")).strong().color(Color32::WHITE)).fill(Color32::from_rgb(0, 112, 186)).min_size(Vec2::new(220.0, 38.0)));
                    id_first = Some(r.id);
                    if r.on_hover_text(DONATE_URL).clicked() {
                        ctx.output_mut(|o| o.open_url = Some(egui::OpenUrl::new_tab(DONATE_URL)));
                    }
                    ui.add_space(4.0);
                    ui.hyperlink_to("github.com/gsepp86/Pdf-Reader-CP", GITHUB_URL);
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);
                    if ui.add_enabled(self.upd.is_none(), Button::new(t("Cerca la versione piu' recente", "Check for the latest version")))
                        .on_hover_text(t("Controlla su GitHub se e' stata pubblicata una versione nuova", "Check on GitHub whether a new version has been published")).clicked() {
                        self.check_update(ctx);
                    }
                    if self.upd.is_some() { ui.spinner(); }
                    if !self.upd_msg.is_empty() { ui.label(RichText::new(&self.upd_msg).weak()); }
                    ui.add_space(6.0);
                    if ui.add_enabled(self.inst.is_none(), Button::new(RichText::new(t("Installa l'ultima versione", "Install the latest version")).strong()).min_size(Vec2::new(220.0, 32.0)))
                        .on_hover_text(t("Scarica e installa l'ultima versione senza aprire il sito GitHub", "Downloads and installs the latest version without opening the GitHub website")).clicked() {
                        self.install_update(ctx);
                    }
                    if self.inst.is_some() { ui.spinner(); }
                    if !self.inst_msg.is_empty() {
                        ui.scope(|ui| { ui.set_max_width(430.0); ui.label(RichText::new(&self.inst_msg).weak()); });
                    }
                    if !self.upd_url.is_empty() { ui.hyperlink_to(t("Apri la pagina delle release", "Open the releases page"), self.upd_url.clone()); }
                    ui.add_space(6.0);
                    let r = ui.add(Button::new(t("Chiudi", "Close")).min_size(Vec2::new(220.0, 34.0)));
                    id_last = Some(r.id);
                    if r.clicked() { close_info = true; }
                });
            });
            self.dlg_finish(ctx, Dlg::Info, &keys, id_first, id_last, id_last);
            if close_info || !open { self.show_info = false; }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        resize_grips(ctx); // senza cornice di sistema: bordi e angoli ridimensionano la finestra
        // su macOS la finestra ha la barra del titolo nativa, quindi il ridimensionamento e' quello di sistema
        if macos && !self.st.tabs_pin && !self.docs.is_empty() {
            // senza input la barra deve ritirarsi da sola: sveglia l'interfaccia allo scadere del tempo
            let till = self.bar_hide.max(self.bar_lit).saturating_duration_since(Instant::now());
            if till > Duration::ZERO { ctx.request_repaint_after(till.min(Duration::from_millis(200))); }
        }
        // contorno nero attorno alla finestra (la finestra non ha la cornice di Windows)
        #[cfg(not(target_os = "macos"))]
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("window_outline")))
            .rect_stroke(ctx.screen_rect().shrink(0.75), 0.0, egui::Stroke::new(1.5, Color32::from_gray(75)));
        if self.st != before { self.st.save(); } // stampante / "N su 1" scelti nella barra restano per "Stampa subito"
        self.protect_window(ctx); // sopra gli altri dialoghi: decide il salvataggio in attesa
        if !self.dlg_open() { self.dlg_focus.seen = None; self.dlg_focus.pending = None; }
    }
}

// ---------- istanza unica: un secondo avvio passa i PDF al programma gia' aperto ----------
const IPC_ADDR: &str = "127.0.0.1:47653"; // solo localhost
const IPC_HELLO: &str = "PDFReaderCP/1";
enum Ipc { Open(PathBuf), Focus }

/// Ok(Some(listener)) = siamo la prima istanza. Err(()) = c'e' gia' un'istanza e le abbiamo passato i file: uscire.
fn single_instance(args: &[PathBuf]) -> Result<Option<std::net::TcpListener>, ()> {
    match std::net::TcpListener::bind(IPC_ADDR) {
        Ok(l) => Ok(Some(l)),
        Err(_) => if forward(args) { Err(()) } else { Ok(None) }, // porta occupata da altro: si parte comunque
    }
}

fn forward(args: &[PathBuf]) -> bool {
    let Ok(addr) = IPC_ADDR.parse::<std::net::SocketAddr>() else { return false };
    let Ok(mut s) = std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(800)) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_millis(2000)));
    #[cfg(windows)]
    unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX); } // permette all'altra finestra di portarsi in primo piano
    let mut msg = format!("{IPC_HELLO}\n");
    if args.is_empty() { msg.push_str("FOCUS\n"); }
    for a in args { msg.push_str(&format!("OPEN\t{}\n", a.to_string_lossy())); }
    msg.push_str("END\n");
    if s.write_all(msg.as_bytes()).is_err() { return false; }
    let mut r = String::new();
    BufReader::new(s).read_line(&mut r).is_ok() && r.trim() == IPC_HELLO
}

fn serve(lst: std::net::TcpListener, tx: std::sync::mpsc::Sender<Ipc>, ctx: egui::Context) {
    std::thread::spawn(move || {
        for s in lst.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
            let mut rd = BufReader::new(&s);
            let mut line = String::new();
            if rd.read_line(&mut line).is_err() || line.trim() != IPC_HELLO { continue; }
            loop {
                line.clear();
                if rd.read_line(&mut line).unwrap_or(0) == 0 { break; }
                let l = line.trim_end_matches(['\r', '\n']);
                if l == "END" { break; }
                if l == "FOCUS" { let _ = tx.send(Ipc::Focus); }
                else if let Some(p) = l.strip_prefix("OPEN\t") {
                    let p = PathBuf::from(p);
                    if p.is_file() { let _ = tx.send(Ipc::Open(p)); }
                }
            }
            let _ = (&s).write_all(format!("{IPC_HELLO}\n").as_bytes());
            ctx.request_repaint();
        }
    });
}

fn main() -> eframe::Result<()> {
    // su macOS il Finder manda i file con un Apple Event (vedi `mac_open`) e sulla riga di
    // comando aggiunge solo -psn_0_...: si tengono gli argomenti che sono davvero file
    let args: Vec<PathBuf> = std::env::args().skip(1)
        .filter(|a| !a.starts_with('-'))
        .map(|a| { let p = PathBuf::from(a); std::path::absolute(&p).unwrap_or(p) })
        .filter(|p| p.is_file())
        .collect();
    #[cfg(target_os = "macos")]
    mac_open::install(); // prima di run_native: l'evento di avvio non deve andare perso
    // se il programma e' gia' aperto, i PDF si aprono li' (in nuove schede) e questo processo termina
    let listener = match single_instance(&args) { Ok(l) => l, Err(()) => return Ok(()) };
    let cfg0 = Settings::load();
    let icon = eframe::icon_data::from_png_bytes(ICON).expect("icona");
    // Avvio finestra (stessa correzione della versione Windows): dimensione iniziale e minima
    // insieme a with_maximized possono far aprire la finestra ridotta e spostata in basso, pur
    // risultando "ingrandita" (peggio con with_active(false) per il secondo piano). Quindi si
    // impostano solo quando NON deve partire ingrandita; la minima viene poi applicata nei
    // primi fotogrammi, a finestra assestata (vedi `boot` in update). Se invece parte ridotta
    // deve nascere centrata: senza `centered` il sistema la mette dove decide lui, piu' in
    // basso (su Wayland la posizione la decide comunque il compositor).
    #[allow(unused_mut)] // `vp` si riassegna solo su macOS/Linux (app_id)
    let mut vp = egui::ViewportBuilder::default().with_maximized(cfg0.start_max).with_active(!cfg0.background)
        // su macOS si usano la barra del titolo e i pulsanti nativi della finestra (traffic lights:
        // chiudi, riduci a icona, ingrandisci/ridimensiona); sulle altre piattaforme la cornice
        // e' disegnata dal programma
        .with_decorations(cfg!(target_os = "macos"))
        .with_icon(icon).with_title("PDF Reader CP");
    if !cfg0.start_max {
        vp = vp.with_inner_size([1200.0, 760.0]).with_min_inner_size([800.0, 500.0]);
    }
    #[cfg(unix)]
    {
        vp = vp.with_app_id("pdf-reader-cp"); // nome usato dal dock/launcher di Linux
    }
    let opts = eframe::NativeOptions {
        viewport: vp,
        // centrata solo da ridotta: con la finestra ingrandita eframe calcolerebbe comunque una
        // posizione (su una dimensione presunta 800x600) che puo' spostare il rettangolo ingrandito
        centered: !cfg0.start_max,
        // se eframe ripristina posizione/dimensione salvate ignora with_maximized e il
        // centraggio: la finestra deve sempre rispettare le scelte di avvio
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native("PDF Reader CP", opts, Box::new(move |cc| Ok(Box::new(App::new(cc, listener, args)))))
}

#[cfg(test)]
mod tests_20261224 {
    use super::*;
    #[test]
    fn spec_pagine_gruppo() {
        assert_eq!(spec_pages("1", 3, 0), vec![0]);
        assert_eq!(spec_pages("4", 5, 0), vec![3]);
        assert_eq!(spec_pages("1-3,5", 5, 0), vec![0, 1, 2, 4]);
        assert_eq!(spec_pages("2x3", 5, 0), vec![1, 1, 1]);
        assert!(spec_pages("", 3, 0).is_empty()); // vuoto = nessuna pagina
    }
    #[test]
    fn blit_scalato_ritaglia_fuori_foglio() {
        let (dw, dh) = (100usize, 140usize);
        let mut dst = vec![255u8; dw * dh * 4];
        let src = vec![200u8; 50 * 70 * 4];
        blit_scaled(&mut dst, dw, dh, &src, 50, 70, -80, -100, 300, 420);
        assert!(dst.iter().any(|&b| b == 200));
        blit_scaled(&mut dst, dw, dh, &src, 50, 70, 500, 500, 300, 420);
    }
    #[test]
    fn anteprima_orientamento_foglio() {
        // foglio composto orizzontale: 2/6 su 1 pagine verticali, pagina orizzontale
        assert!(sheet_landscape((595.0, 842.0), 2, false, true));
        assert!(sheet_landscape((595.0, 842.0), 6, false, true));
        assert!(sheet_landscape((842.0, 595.0), 1, false, true));
        assert!(sheet_landscape((842.0, 595.0), 4, false, true));
        assert!(sheet_landscape((842.0, 595.0), 2, true, true)); // poster orizzontale
        assert!(!sheet_landscape((595.0, 842.0), 1, false, true));
        assert!(!sheet_landscape((595.0, 842.0), 4, false, true));
        assert!(!sheet_landscape((842.0, 595.0), 2, false, true)); // pagine orizzontali impilate
        assert!(!sheet_landscape((595.0, 842.0), 2, false, false)); // Ruota spento
        // anteprima: orizzontale dritta per il foglio orizzontale, verticale altrimenti
        assert_eq!(preview_transform(true, (595.0, 842.0), false), (true, -1));
        assert_eq!(preview_transform(true, (842.0, 595.0), false), (true, 0));
        assert_eq!(preview_transform(false, (842.0, 595.0), false), (true, 0));
        assert_eq!(preview_transform(false, (595.0, 842.0), true), (true, 1));
        assert_eq!(preview_transform(false, (595.0, 842.0), false), (false, 0));
        // trascinamento: diretto sull'anteprima dritta, assi scambiati se ruotata
        assert!(!preview_drag_swapped(true, (595.0, 842.0), false));
        assert!(preview_drag_swapped(false, (595.0, 842.0), true));
        assert!(preview_drag_swapped(false, (842.0, 595.0), false));
        assert!(!preview_drag_swapped(false, (595.0, 842.0), false));
        // rot90_inv annulla esattamente rot90 (foglio dritto senza specchiature)
        let src: Vec<u8> = (0..2 * 3 * 4).collect();
        let (w, h, r) = rot90(2, 3, &src);
        assert_eq!((w, h), (3, 2));
        let (w, h, back) = rot90_inv(w, h, &r);
        assert_eq!((w, h), (2, 3));
        assert_eq!(back, src);
    }
}

#[cfg(test)]
mod tests_dlg_keys {
    use super::*;
    fn key(k: egui::Key, m: egui::Modifiers) -> egui::Event {
        egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: m }
    }
    #[test]
    fn invio_senza_fuoco_conferma() {
        assert_eq!(dlg_decide(&[key(egui::Key::Enter, egui::Modifiers::NONE)], None, false), (true, false, 0));
    }
    #[test]
    fn invio_con_fuoco_non_e_doppio() {
        // fuoco su un pulsante/campo: lo attiva egui, l'azione principale non deve partire anche lei
        let id = egui::Id::new("x");
        assert_eq!(dlg_decide(&[key(egui::Key::Enter, egui::Modifiers::NONE)], Some(id), false), (false, false, 0));
    }
    #[test]
    fn elenco_aperto_inv_e_esc_sono_suoi() {
        assert_eq!(dlg_decide(&[key(egui::Key::Enter, egui::Modifiers::NONE)], None, true), (false, false, 0));
        assert_eq!(dlg_decide(&[key(egui::Key::Escape, egui::Modifiers::NONE)], None, true), (false, false, 0));
        assert_eq!(dlg_decide(&[key(egui::Key::Tab, egui::Modifiers::NONE)], None, true), (false, false, 0));
    }
    #[test]
    fn esc_annulla_e_tab_gira() {
        assert_eq!(dlg_decide(&[key(egui::Key::Escape, egui::Modifiers::NONE)], None, false), (false, true, 0));
        assert_eq!(dlg_decide(&[key(egui::Key::Tab, egui::Modifiers::NONE)], None, false), (false, false, 1));
        assert_eq!(dlg_decide(&[key(egui::Key::Tab, egui::Modifiers::SHIFT)], None, false), (false, false, -1));
    }
    #[test]
    fn modificatori_non_confermano() {
        // Ctrl+Invio (editor multilinea) e Ctrl+Tab (cambia scheda) non sono Invio/Tab del dialogo
        assert_eq!(dlg_decide(&[key(egui::Key::Enter, egui::Modifiers::COMMAND)], None, false), (false, false, 0));
        assert_eq!(dlg_decide(&[key(egui::Key::Enter, egui::Modifiers::SHIFT)], None, false), (false, false, 0));
        assert_eq!(dlg_decide(&[key(egui::Key::Tab, egui::Modifiers::COMMAND)], None, false), (false, false, 0));
    }
}
