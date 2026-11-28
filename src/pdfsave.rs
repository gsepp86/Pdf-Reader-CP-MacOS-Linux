//! Salvataggio in PDF dei fogli composti per la stampa.
//!
//! La finestra **Stampa** puo' scrivere quello che stamperebbe in un file PDF invece di
//! mandarlo alla stampante. I fogli vengono composti dal programma esattamente come per la
//! stampa (intervallo pagine, N su 1, poster, colore, luminosita', contrasto) e qui
//! diventano le pagine di un unico PDF: ogni foglio e' un'immagine a 300 dpi, quindi il
//! file e' identico a quello che uscirebbe dalla stampante.
//!
//! La conversione la fa il programma stesso (nessun driver PDF, nessun `cups-pdf`, nessuno
//! strumento esterno da installare): funziona uguale su macOS, Linux e Windows.
use std::io::{BufWriter, Write};
use std::path::Path;

/// Un foglio pronto per il PDF: immagine RGB compressa (FlateDecode) e misura della pagina
/// in punti (1/72 di pollice), cioe' la stessa carta usata per la stampa.
pub struct Sheet {
    pub w: usize,
    pub h: usize,
    pub wpt: f32,
    pub hpt: f32,
    pub data: Vec<u8>, // RGB (senza trasparenza) compresso con zlib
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

/// Scrive le pagine in `path`. Ogni foglio e' una pagina con l'immagine a tutta pagina.
/// Il file si scrive man mano (niente doppia copia in memoria delle immagini).
pub fn write(path: &Path, title: &str, sheets: &[Sheet]) -> Result<(), String> {
    if sheets.is_empty() {
        return Err(if crate::lang::english() { "No sheet to save".into() } else { "Nessun foglio da salvare".into() });
    }
    let file = std::fs::File::create(path).map_err(io_err)?;
    let mut w = BufWriter::new(file);
    let n = sheets.len();
    let info_id = 3 * n + 3; // catalogo 1, pagine 2, poi 3 oggetti per pagina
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
             /Resources << /XObject << /Im0 {} 0 R >> >> /Contents {} 0 R >>\nendobj\n",
            page + 2,
            page + 1
        ).as_bytes()).map_err(io_err)?;
        let content = format!("q\n{pw:.2} 0 0 {ph:.2} 0 0 cm\n/Im0 Do\nQ\n");
        offs[page + 1] = pos;
        put(&mut w, &mut pos, format!("{} 0 obj\n<< /Length {} >>\nstream\n", page + 1, content.len()).as_bytes()).map_err(io_err)?;
        put(&mut w, &mut pos, content.as_bytes()).map_err(io_err)?;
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
    Ok(())
}
