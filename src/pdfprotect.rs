//! Protezione con password al salvataggio di un PDF (stesso comportamento nelle tre varianti).
//!
//! Il PDF viene sempre scritto prima su un file temporaneo nella stessa cartella
//! della destinazione. Solo dopo compare la piccola finestra con la spunta
//! «Proteggi con password» (non spuntata di partenza): con «Salva» il temporaneo
//! viene spostato sulla destinazione, cifrato prima se la spunta e' attiva;
//! con «Annulla» il temporaneo viene rimosso e un eventuale file gia' presente
//! alla destinazione non viene toccato. La password non viene mai salvata nelle
//! impostazioni ne' scritta nei log.
//!
//! Cifratura: handler standard V5/R6, AES-256 (crate lopdf). Password utente e
//! proprietario coincidono con quella inserita; dopo l'apertura stampa, copia e
//! modifica restano consentite (permessi completi). La chiave del file e' casuale
//! crittografica (getrandom) e diversa a ogni salvataggio.

use eframe::egui::{self, Button, Color32, RichText, Vec2};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Cosa fare dopo un salvataggio riuscito (lo decide chi ha chiesto di salvare).
#[derive(Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // ogni variante usa solo i casi che la riguardano
pub enum AfterSave {
    None,
    /// PDF Pro CP: copia con modifiche salvata, il documento non e' piu' «sporco».
    EditedCopy(usize),
    /// PDF Reader CP: copia compilata salvata, i moduli non sono piu' «sporchi».
    FilledCopy(usize),
}

/// Un PDF gia' scritto sul temporaneo, in attesa della finestra con la spunta.
pub struct PendingSave {
    pub tmp: PathBuf,
    pub dest: PathBuf,
    /// Messaggio di successo esistente (la protezione viene aggiunta in coda).
    pub success: String,
    pub after: AfterSave,
    pub english: bool,
    pub(crate) protect: bool,
    pub(crate) pwd: String,
    pub(crate) confirm: String,
    pub error: Option<String>,
    focus_pwd: bool,
}

impl PendingSave {
    pub fn new(tmp: PathBuf, dest: PathBuf, success: String, after: AfterSave, english: bool) -> Self {
        Self { tmp, dest, success, after, english, protect: false, pwd: String::new(), confirm: String::new(), error: None, focus_pwd: false }
    }
    fn t(&self, it: &'static str, en: &'static str) -> &'static str { if self.english { en } else { it } }
    /// Rimuove il temporaneo e azzera le password in memoria (annullamento).
    pub fn discard(&mut self) {
        let _ = std::fs::remove_file(&self.tmp);
        self.pwd.clear();
        self.confirm.clear();
    }
}

/// Percorso temporaneo unico nella stessa cartella della destinazione (cosi' la
/// rinomina finale resta sullo stesso disco e puo' essere atomica).
pub fn tmp_path(dest: &Path) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let dir = dest.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let name = dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "documento.pdf".into());
    loop {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let p = dir.join(format!(".{name}.cp-save-{}-{n}.tmp.pdf", std::process::id()));
        if !p.exists() { return p; }
    }
}

/// Sposta `src` su `dest` sostituendo un eventuale file esistente senza distruggerlo
/// prima che il nuovo sia al suo posto: su Unix la rinomina sostituisce in modo
/// atomico; su Windows si passa da una copia di riserva, ripristinata se la
/// sostituzione fallisce.
fn replace_file(src: &Path, dest: &Path, english: bool) -> Result<(), String> {
    let fail = |e: std::io::Error| if english {
        format!("Could not finish saving «{}»: {e}", dest.display())
    } else {
        format!("Non riesco a completare il salvataggio di «{}»: {e}", dest.display())
    };
    if cfg!(windows) && dest.exists() {
        let backup = tmp_path(dest);
        std::fs::rename(dest, &backup).map_err(fail)?;
        match std::fs::rename(src, dest) {
            Ok(()) => { let _ = std::fs::remove_file(&backup); Ok(()) }
            Err(e) => { let _ = std::fs::rename(&backup, dest); Err(fail(e)) }
        }
    } else {
        std::fs::rename(src, dest).map_err(fail)
    }
}

/// Cifra il PDF `src` in `dst` con la password data (V5/R6, AES-256).
fn encrypt_file(src: &Path, dst: &Path, password: &str, english: bool) -> Result<(), String> {
    use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
    use lopdf::{Document, EncryptionState, EncryptionVersion, Permissions};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    let fail = |e: String| if english {
        format!("Password protection failed, the file was not saved: {e}")
    } else {
        format!("Protezione con password non riuscita, il file non e' stato salvato: {e}")
    };
    let mut doc = Document::load(src).map_err(|e| fail(e.to_string()))?;
    if doc.is_encrypted() {
        return Err(if english { "The PDF is already password protected.".into() }
                   else { "Il PDF e' gia' protetto con password.".into() });
    }
    let mut key = [0u8; 32];
    getrandom::fill(&mut key).map_err(|e| fail(e.to_string()))?;
    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let version = EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filter)]),
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: password,
        user_password: password,
        permissions: Permissions::all(),
    };
    let state = EncryptionState::try_from(version).map_err(|e| fail(e.to_string()))?;
    doc.encrypt(&state).map_err(|e| fail(e.to_string()))?;
    doc.save(dst).map_err(|e| fail(e.to_string()))?;
    Ok(())
}

impl PendingSave {
    /// Controlla password e conferma; restituisce l'errore da mostrare in finestra.
    fn validate(&self) -> Option<String> {
        if !self.protect { return None; }
        if self.pwd.is_empty() {
            return Some(self.t("Inserisci la password.", "Enter the password.").into());
        }
        // L'handler V5 usa al massimo 127 byte di password (UTF-8).
        if self.pwd.len() > 127 {
            return Some(self.t("Password troppo lunga (massimo 127 caratteri).",
                               "Password too long (127 characters maximum).").into());
        }
        if self.pwd != self.confirm {
            return Some(self.t("Le due password non coincidono.", "The two passwords do not match.").into());
        }
        None
    }

    /// Salva davvero: cifra se richiesto, poi sostituisce la destinazione.
    /// In caso di errore il temporaneo resta (si puo' riprovare) e la destinazione
    /// precedente non viene toccata. Restituisce true se il file e' protetto.
    pub fn finalize(&mut self) -> Result<bool, String> {
        if let Some(e) = self.validate() { return Err(e); }
        if self.protect {
            let enc = tmp_path(&self.dest);
            if let Err(e) = encrypt_file(&self.tmp, &enc, &self.pwd, self.english) {
                let _ = std::fs::remove_file(&enc);
                return Err(e);
            }
            if let Err(e) = replace_file(&enc, &self.dest, self.english) {
                let _ = std::fs::remove_file(&enc);
                return Err(e);
            }
            let _ = std::fs::remove_file(&self.tmp);
            self.pwd.clear();
            self.confirm.clear();
            Ok(true)
        } else {
            replace_file(&self.tmp, &self.dest, self.english)?;
            Ok(false)
        }
    }
}

/// Esito della finestra per un fotogramma.
pub enum ProtectAction { None, Save, Cancel }

/// Disegna la piccola finestra con la spunta. `enter`/`esc` sono i tasti gia'
/// decisi dal sistema dialoghi dell'app (Invio senza fuoco su un controllo,
/// Esc annulla); Invio dentro un campo password conferma come «Salva», ma la
/// validazione in `finalize` impedisce di salvare con password non valide.
/// Restituisce azione e id del primo/ultimo controllo e di quello iniziale
/// (pulsante Salva) per il giro Tab dell'app.
pub fn draw(ctx: &egui::Context, p: &mut PendingSave, enter: bool, esc: bool, accent: Color32)
    -> (ProtectAction, Option<egui::Id>, Option<egui::Id>, Option<egui::Id>)
{
    let (mut save, mut cancel, mut open) = (enter, esc, true);
    let (mut id_first, mut id_last, mut id_save) = (None, None, None);
    let name = p.dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let en = p.english;
    let t = |it: &'static str, en_s: &'static str| if en { en_s } else { it };
    let title = t("Salva PDF", "Save PDF");
    egui::Window::new(title).open(&mut open).collapsible(false).resizable(false)
        .pivot(egui::Align2::CENTER_CENTER).default_pos(ctx.screen_rect().center()).show(ctx, |ui| {
        ui.set_min_width(360.0);
        ui.label(name);
        let chk = ui.checkbox(&mut p.protect, t("Proteggi con password", "Protect with password"));
        id_first = Some(chk.id);
        if chk.changed() {
            p.error = None;
            if p.protect { p.focus_pwd = true; } else { p.pwd.clear(); p.confirm.clear(); }
        }
        if p.protect {
            ui.add_space(4.0);
            let r = ui.add(egui::TextEdit::singleline(&mut p.pwd).password(true)
                .hint_text(t("Password", "Password")).desired_width(320.0));
            if p.focus_pwd { r.request_focus(); p.focus_pwd = false; }
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { save = true; }
            let r = ui.add(egui::TextEdit::singleline(&mut p.confirm).password(true)
                .hint_text(t("Conferma password", "Confirm password")).desired_width(320.0));
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { save = true; }
            ui.label(RichText::new(t("Dopo l'apertura, stampa, copia e modifica restano consentite.",
                                       "Once opened, printing, copying and editing stay allowed.")).weak().small());
        }
        if let Some(e) = &p.error {
            ui.label(RichText::new(e.clone()).strong().color(accent));
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let r = ui.add(Button::new(RichText::new(t("Salva", "Save")).strong().color(Color32::WHITE))
                .fill(accent).min_size(Vec2::new(100.0, 32.0)));
            id_save = Some(r.id);
            if r.clicked() { save = true; }
            let r = ui.add(Button::new(t("Annulla", "Cancel")).min_size(Vec2::new(100.0, 32.0)));
            id_last = Some(r.id);
            if r.clicked() { cancel = true; }
        });
    });
    let action = if cancel || !open { ProtectAction::Cancel }
        else if save { ProtectAction::Save }
        else { ProtectAction::None };
    (action, id_first, id_last, id_save)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pdf(dir: &Path) -> PathBuf {
        // PDF minimo di una pagina con testo, costruito con lopdf.
        use lopdf::{dictionary, Document, Object, Stream};
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        });
        let content = Stream::new(dictionary! {}, b"BT /F1 24 Tf 72 720 Td (Prova password CP) Tj ET".to_vec());
        let content_id = doc.add_object(content);
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages_id, "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Contents" => content_id,
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font_id } },
        });
        doc.objects.insert(pages_id, Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![page_id.into()], "Count" => 1,
        }));
        let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
        doc.trailer.set("Root", catalog_id);
        let path = dir.join("campione.pdf");
        doc.save(&path).unwrap();
        path
    }

    #[test]
    fn encrypt_roundtrip_and_validation() {
        let dir = std::env::temp_dir().join(format!("cp-pdfprotect-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = sample_pdf(&dir);
        let dest = dir.join("protetto.pdf");
        std::fs::write(&dest, b"vecchio contenuto").unwrap();

        // validazione: vuota e conferma diversa non salvano
        let tmp = tmp_path(&dest);
        std::fs::copy(&src, &tmp).unwrap();
        let mut p = PendingSave::new(tmp.clone(), dest.clone(), "ok".into(), AfterSave::None, false);
        p.protect = true;
        assert!(p.finalize().is_err());
        p.pwd = "segreta".into();
        p.confirm = "diversa".into();
        assert!(p.finalize().is_err());
        assert_eq!(std::fs::read(&dest).unwrap(), b"vecchio contenuto");

        // salvataggio protetto: sostituisce la destinazione
        p.confirm = "segreta".into();
        assert_eq!(p.finalize().unwrap(), true);
        assert!(!tmp.exists());
        let doc = lopdf::Document::load(&dest).unwrap();
        assert!(doc.is_encrypted());
        assert!(doc.authenticate_password("sbagliata").is_err());
        assert!(doc.authenticate_password("segreta").is_ok());
        let doc = lopdf::Document::load_with_password(&dest, "segreta").unwrap();
        assert_eq!(doc.get_pages().len(), 1);

        // annullamento: temporaneo rimosso, destinazione intatta
        let before = std::fs::read(&dest).unwrap();
        let tmp2 = tmp_path(&dest);
        std::fs::copy(&src, &tmp2).unwrap();
        let mut p2 = PendingSave::new(tmp2.clone(), dest.clone(), "ok".into(), AfterSave::None, false);
        p2.discard();
        assert!(!tmp2.exists());
        assert_eq!(std::fs::read(&dest).unwrap(), before);

        // senza spunta: salva normale, non protetto
        let tmp3 = tmp_path(&dest);
        std::fs::copy(&src, &tmp3).unwrap();
        let mut p3 = PendingSave::new(tmp3, dest.clone(), "ok".into(), AfterSave::None, false);
        assert_eq!(p3.finalize().unwrap(), false);
        assert!(!lopdf::Document::load(&dest).unwrap().was_encrypted());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
