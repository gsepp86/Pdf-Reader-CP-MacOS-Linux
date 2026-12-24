//! Salvataggio in PDF dei fogli composti per la stampa.
//!
//! La finestra **Stampa** puo' scrivere quello che stamperebbe in un file PDF invece di
//! mandarlo alla stampante. I fogli vengono composti dal programma esattamente come per la
//! stampa (intervallo pagine, N su 1, poster, colore, luminosita', contrasto) e qui
//! diventano le pagine di un unico PDF: ogni foglio e' un'immagine a 300 dpi, quindi il
//! file e' identico a quello che uscirebbe dalla stampante.
//!
//! Sopra l'immagine c'e' un **livello di testo invisibile** (modalita' di rendering 3, la
//! stessa che usano i PDF con OCR): i caratteri sono nella posizione in cui si vedono
//! nell'immagine, quindi nel file salvato il testo si puo' selezionare, copiare e cercare
//! come in un PDF normale, pur restando identico l'aspetto della pagina.
//!
//! La conversione la fa il programma stesso (nessun driver PDF, nessun `cups-pdf`, nessuno
//! strumento esterno da installare): funziona uguale su macOS, Linux e Windows.
use std::io::{BufWriter, Write};
use std::path::Path;

/// Un carattere del livello di testo: posizione del basamento in punti (origine in basso a
/// sinistra della pagina), corpo del carattere, rotazione del foglio e byte WinAnsi.
pub struct Glyph {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub rot: bool, // il foglio e' ruotato di 90°: anche il testo lo e'
    pub ch: u8,
}

/// Un foglio pronto per il PDF: immagine RGB compressa (FlateDecode), misura della pagina
/// in punti (1/72 di pollice) e livello di testo invisibile.
pub struct Sheet {
    pub w: usize,
    pub h: usize,
    pub wpt: f32,
    pub hpt: f32,
    pub data: Vec<u8>, // RGB (senza trasparenza) compresso con zlib
    pub text: Vec<Glyph>,
}

/// Da RGBA (quello che il programma compone per la stampa) a RGB compresso per il PDF.
pub fn encode(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let px = w.saturating_mul(h).min(rgba.len() / 4);
    let mut rgb = Vec::with_capacity(px * 3);
    for p in rgba.chunks_exact(4).take(px) {
        rgb.extend_from_slice(&p[..3]);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    if z.write_all(&rgb).is_err() {
        return Vec::new();
    }
    z.finish().unwrap_or_default()
}

/// Byte WinAnsi (il font Helvetica del PDF) per il carattere, se rappresentabile.
/// Restano fuori i caratteri che WinAnsi non ha (per esempio quelli giapponesi): per quelli
/// il livello di testo semplicemente non viene scritto.
pub fn winansi(c: char) -> Option<u8> {
    let cp = c as u32;
    match cp {
        0x20..=0x7e => Some(cp as u8),
        0xa0..=0xff => Some(cp as u8),
        0x20ac => Some(0x80), 0x201a => Some(0x82), 0x0192 => Some(0x83), 0x201e => Some(0x84),
        0x2026 => Some(0x85), 0x2020 => Some(0x86), 0x2021 => Some(0x87), 0x02c6 => Some(0x88),
        0x2030 => Some(0x89), 0x0160 => Some(0x8a), 0x2039 => Some(0x8b), 0x0152 => Some(0x8c),
        0x017d => Some(0x8e), 0x2018 => Some(0x91), 0x2019 => Some(0x92), 0x201c => Some(0x93),
        0x201d => Some(0x94), 0x2022 => Some(0x95), 0x2013 => Some(0x96), 0x2014 => Some(0x97),
        0x02dc => Some(0x98), 0x2122 => Some(0x99), 0x0161 => Some(0x9a), 0x203a => Some(0x9b),
        0x0153 => Some(0x9c), 0x017e => Some(0x9e), 0x0178 => Some(0x9f),
        _ => None,
    }
}

/// Testo sicuro dentro una stringa PDF `(...)`: niente caratteri fuori da ASCII stampabile.
fn pdf_string(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '(' | ')' | '\\' => { o.push('\\'); o.push(c); }
            ' '..='~' => o.push(c),
            _ => o.push('-'),
        }
    }
    o
}

fn io_err(e: std::io::Error) -> String {
    if crate::lang::english() { format!("Cannot write the PDF file: {e}") }
    else { format!("Impossibile scrivere il file PDF: {e}") }
}

/// Scrive `data` tenendo traccia della posizione nel file (serve alla tabella xref).
fn put(w: &mut impl Write, pos: &mut usize, data: &[u8]) -> std::io::Result<()> {
    w.write_all(data)?;
    *pos += data.len();
    Ok(())
}

/// Contenuto della pagina: l'immagine a tutta pagina e, sopra, il testo invisibile.
fn page_content(s: &Sheet) -> Vec<u8> {
    let (pw, ph) = (s.wpt.max(1.0), s.hpt.max(1.0));
    let mut c: Vec<u8> = Vec::new();
    c.extend_from_slice(format!("q\n{pw:.2} 0 0 {ph:.2} 0 0 cm\n/Im0 Do\nQ\n").as_bytes());
    if s.text.is_empty() {
        return c;
    }
    // 3 Tr = testo invisibile: si vede l'immagine, ma il testo c'e' e si seleziona
    c.extend_from_slice(b"BT\n3 Tr\n/F1 1 Tf\n");
    for g in &s.text {
        let sz = g.size.max(0.5);
        if g.rot {
            c.extend_from_slice(format!("0 -{sz:.3} {sz:.3} 0 {:.3} {:.3} Tm ", g.x, g.y).as_bytes());
        } else {
            c.extend_from_slice(format!("{sz:.3} 0 0 {sz:.3} {:.3} {:.3} Tm ", g.x, g.y).as_bytes());
        }
        c.push(b'(');
        match g.ch {
            b'(' | b')' | b'\\' => { c.push(b'\\'); c.push(g.ch); }
            0x20..=0x7e => c.push(g.ch),
            _ => c.extend_from_slice(format!("\\{:03o}", g.ch).as_bytes()),
        }
        c.extend_from_slice(b")Tj\n");
    }
    c.extend_from_slice(b"ET\n");
    c
}

/// Scrive le pagine in `path`. Ogni foglio e' una pagina con l'immagine a tutta pagina e il
/// livello di testo invisibile. Il file si scrive man mano (niente doppia copia in memoria).
pub fn write(path: &Path, title: &str, sheets: &[Sheet]) -> Result<(), String> {
    if sheets.is_empty() {
        return Err(if crate::lang::english() { "No sheet to save".into() } else { "Nessun foglio da salvare".into() });
    }
    // scrittura atomica: temporaneo nella stessa cartella, poi rinomina
    let tmp = path.with_extension("pdf.tmp");
    let file = std::fs::File::create(&tmp).map_err(io_err)?;
    let mut w = BufWriter::new(file);
    let n = sheets.len();
    let font_id = 3 * n + 3; // catalogo 1, pagine 2, poi 3 oggetti per pagina
    let info_id = font_id + 1;
    let count = info_id + 1; // voci della tabella xref (0 = oggetto libero)
    let mut offs = vec![0usize; count]; // offset di ogni oggetto, indice = numero
    let mut pos = 0usize;

    put(&mut w, &mut pos, b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n").map_err(io_err)?; // marcatore binario
    offs[1] = pos;
    put(&mut w, &mut pos, b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n").map_err(io_err)?;
    let kids = (0..n).map(|i| format!("{} 0 R", 3 + i * 3)).collect::<Vec<_>>().join(" ");
    offs[2] = pos;
    put(&mut w, &mut pos, format!("2 0 obj\n<< /Type /Pages /Count {n} /Kids [{kids}] >>\nendobj\n").as_bytes()).map_err(io_err)?;

    for (i, s) in sheets.iter().enumerate() {
        let page = 3 + i * 3;
        let (pw, ph) = (s.wpt.max(1.0), s.hpt.max(1.0));
        offs[page] = pos;
        put(&mut w, &mut pos, format!(
            "{page} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] \
             /Resources << /XObject << /Im0 {} 0 R >> /Font << /F1 {font_id} 0 R >> >> /Contents {} 0 R >>\nendobj\n",
            page + 2,
            page + 1
        ).as_bytes()).map_err(io_err)?;
        let content = page_content(s);
        offs[page + 1] = pos;
        put(&mut w, &mut pos, format!("{} 0 obj\n<< /Length {} >>\nstream\n", page + 1, content.len()).as_bytes()).map_err(io_err)?;
        put(&mut w, &mut pos, &content).map_err(io_err)?;
        put(&mut w, &mut pos, b"endstream\nendobj\n").map_err(io_err)?;
        offs[page + 2] = pos;
        put(&mut w, &mut pos, format!(
            "{} 0 obj\n<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB \
             /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n",
            page + 2, s.w, s.h, s.data.len()
        ).as_bytes()).map_err(io_err)?;
        put(&mut w, &mut pos, &s.data).map_err(io_err)?;
        put(&mut w, &mut pos, b"\nendstream\nendobj\n").map_err(io_err)?;
    }

    // font del livello di testo: Helvetica con la codifica WinAnsi (latino e accenti)
    offs[font_id] = pos;
    put(&mut w, &mut pos, format!(
        "{font_id} 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>\nendobj\n"
    ).as_bytes()).map_err(io_err)?;

    offs[info_id] = pos;
    put(&mut w, &mut pos, format!(
        "{info_id} 0 obj\n<< /Producer (PDF Reader CP {}) /Title ({}) >>\nendobj\n",
        env!("CARGO_PKG_VERSION"),
        pdf_string(title)
    ).as_bytes()).map_err(io_err)?;

    let xref = pos;
    put(&mut w, &mut pos, format!("xref\n0 {count}\n0000000000 65535 f \n").as_bytes()).map_err(io_err)?;
    for o in offs.iter().skip(1) {
        put(&mut w, &mut pos, format!("{o:010} 00000 n \n").as_bytes()).map_err(io_err)?;
    }
    put(&mut w, &mut pos, format!(
        "trailer\n<< /Size {count} /Root 1 0 R /Info {info_id} 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    ).as_bytes()).map_err(io_err)?;
    w.flush().map_err(io_err)?;
    drop(w);
    if path.exists() { let _ = std::fs::remove_file(path); }
    std::fs::rename(&tmp, path).map_err(io_err)?;
    Ok(())
}
