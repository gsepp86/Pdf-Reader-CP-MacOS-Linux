# PDF Reader CP 3.18

🇬🇧 [English version](README.en.md)

## Anteprima

![Finestra di stampa compatta con impostazioni extra a tendina](docs/screenshots/stampa-impostazioni-extra.png)

![Compilazione di un modulo PDF](docs/screenshots/modulo-pdf.png)


**Lettore PDF avanzato per Linux e macOS, con gestione multi-scheda e strumenti professionali di stampa.**
Programma open source sviluppato da **Peppe CP con l'aiuto dell'intelligenza artificiale**, realizzato in **Rust** con interfaccia egui e motore PDFium.

## ❤️ Supporta il progetto

#### Se vuoi contribuire al mio lavoro visto il tempo che ti farò risparmiare quando stampi tanti file ti lascio in basso il pulsante per contribuire anche con una piccola donazione simbolica visto che una app così utile gratis per sempre non la trovi ovunque apprezzo il gesto ;-)

<a href="https://paypal.me/PeppeCP"><img src="https://img.shields.io/badge/Donate-PayPal-blue.svg?logo=paypal&style=for-the-badge" alt="Donate via PayPal" width="220"></a>

## Arch Linux (AUR)

Su Arch Linux e derivate puoi installarlo da AUR:

```bash
yay -S pdf-reader-cp
# oppure, senza helper:
git clone https://aur.archlinux.org/pdf-reader-cp.git
cd pdf-reader-cp
makepkg -si
```

Pacchetto AUR: https://aur.archlinux.org/packages/pdf-reader-cp

## 🆕 Novità della versione 3.18
- **Tastiera nelle finestre**: **Invio** conferma l'azione principale (per esempio Stampa), **Esc** annulla o chiude, **Tab** e **Maiusc+Tab** si spostano tra campi e pulsanti con il fuoco ben visibile. Invio non attiva mai da solo azioni distruttive; nei campi di testo su una riga conferma solo il campo, senza stampare.
- Versione del programma portata alla 3.18.

## 🆕 Novità della versione 3.17
- **STAMPA TUTTO più semplice**: finestra sobria con caratteri moderati; le copie che stanno per essere stampate sono in una sezione separata a sinistra e il **totale dei fogli** è in grande a destra, così si vede subito quanto verrà stampato.
- **Unione di pagine tra schede nella stampa normale**: nella finestra **Stampa** si scelgono le pagine di ogni scheda aperta (per esempio pagina 1 di un file e pagina 4 di un altro) e si possono stampare insieme (**Stampa gruppo**) oppure unire in un nuovo PDF (**Unisci in PDF**), anche con 2, 4, 6, 9 o 16 pagine per foglio.
- **Finestra di stampa regolata sul foglio**: se il foglio è orizzontale la finestra si allarga e l'anteprima è orizzontale e dritta, con le pagine affiancate; se è verticale resta come prima.
- **Ingrandimento e riduzione personalizzati dal 10% al 400%**, con spostamento della pagina nel foglio anche fuori dai margini: la parte fuori viene tagliata, utile per ingrandire solo la zona che serve. Funziona anche con più pagine per foglio.
- **Condividi nel menu File**: copia il file per incollarlo in WhatsApp o in una e-mail, apre WhatsApp o la posta, copia il percorso e mostra il file nella cartella.
- Versione del programma portata alla 3.17.

## 🆕 Novità della versione 3.16
- **Installazione diretta dall'app**: nella finestra **Info** c'è il nuovo tasto **Installa l'ultima versione**. Scarica il pacchetto giusto per il sistema (`.pkg` o `.dmg` su macOS, `.deb`, `.pkg.tar.zst` o `.apk` su Linux) e avvia l'installazione senza aprire il sito GitHub.

## Novità della versione 3.15
- **Fronte/retro automatico anche con «Stampa subito»**: la scelta segue la coda CUPS come nella finestra Stampa (fronte/retro verticale, orizzontale o solo fronte), senza forzare più una sola facciata.
- **Lettura del fronte/retro più affidabile**: rileva il lato di rilegatura dalla coda (`sides` per IPP Everywhere, `Duplex` per i driver PPD) anche quando non compare tra i valori elencati nel pannello delle opzioni.
- **Anteprima in orizzontale già all'apertura**: se la stampante è impostata su fronte/retro orizzontale, aprendo la finestra Stampa il pulsante **Orizzontale** è già selezionato e l'anteprima è già ruotata. La scelta si aggiorna a ogni apertura, al cambio stampante o alla modifica delle opzioni della coda.

---

## ✨ Tutte le funzioni del programma

### 📚 Lettura e gestione dei PDF
- Apertura di più documenti PDF contemporaneamente tramite schede.
- Interfaccia compatta con barra superiore dedicata ai documenti e ai comandi principali.
- Apertura dei PDF tramite trascinamento direttamente nella finestra.
- Supporto per documenti protetti da password, con richiesta della password all'apertura e gestione degli errori di autenticazione.
- Chiusura delle singole schede o di tutti i documenti.
- Riordino delle schede tramite trascinamento.
- Numerazione delle schede quando i documenti aperti sono numerosi.
- Apertura dei PDF in una nuova scheda anche tramite doppio clic, comando Apri con o riga di comando.
- Gestione a istanza unica: i nuovi documenti vengono inseriti nella finestra già aperta.
- Possibilità di aprire i documenti in secondo piano senza interrompere il lavoro corrente.

### 🔎 Navigazione e strumenti di visualizzazione
- Miniature di tutte le pagine nella colonna laterale, con navigazione diretta tramite clic.
- Aggiornamento automatico delle anteprime durante lo scorrimento.
- Visualizzazione di due pagine affiancate.
- Ricerca del testo all'interno del PDF con evidenziazione dei risultati e navigazione tra i risultati, anche tra pagine differenti.
- Selezione e copia del testo contenuto nei PDF, tramite mouse e tastiera.
- Strumento mano per spostare liberamente la pagina.
- Zoom tramite rotellina del mouse e navigazione tramite frecce direzionali, PagSu e PagGiu.
- Scorrimento continuo tra le pagine con mouse e touchpad.
- Modalità schermo intero.

### 🖨️ Stampa avanzata
- Stampa del documento corrente.
- Stampa immediata con le ultime impostazioni utilizzate (**Stampa subito**).
- Stampa di tutti i PDF aperti con un unico comando (**STAMPA TUTTO**).
- Anteprima dettagliata prima della stampa, con impostazioni e anteprima affiancate.
- Numero di copie personalizzabile.
- **Fronte/retro (duplex)** su lato lungo (**Verticale**, come un libro), lato corto (**Orizzontale**, come un calendario) o **Solo fronte**: selezione automatica in base alla coda CUPS sia nella finestra Stampa sia con **Stampa subito**, con rotazione dell'anteprima per il fronte/retro orizzontale.
- Stampa fascicolata o non fascicolata.
- Intervallo di pagine personalizzato.
- Modalità **Escludi**, per stampare tutte le pagine tranne quelle selezionate.
- Possibilità di ripetere le pagine all'interno dello stesso intervallo, con espressioni come `1,1`, `2x3` e `1-3x2`.
- Disposizione di 1, 2, 4, 6, 9 o 16 pagine per foglio, con bordo attorno alle pagine.
- Stampa di poster con suddivisione in 2×2, 3×3 o 4×4 fogli e sovrapposizione regolabile dei bordi per ritaglio e assemblaggio.
- Adattamento automatico alla pagina, stampa a **dimensioni reali (100%)** come impostazione predefinita e proporzione personalizzata dal 25% al 200%.
- Rotazione e centratura della pagina.
- Spostamento personalizzato sull'asse X e Y in millimetri, con posizionamento tramite trascinamento o clic direttamente sull'anteprima e pulsante per ripristinare il centraggio.

### 🗂️ STAMPA TUTTO e stampa a gruppo
- Stampa sequenziale di tutti i PDF aperti, rispettando l'ordine delle schede.
- Riepilogo immediato di schede, pagine totali, fogli per copia, numero di copie e totale fogli.
- Visualizzazione delle informazioni su stampante e modalità colore.
- Possibilità di modificare le impostazioni prima di avviare il lavoro.
- Opzione per utilizzare una copia per ciascun documento.
- **Stampa a gruppo**: pagine specifiche da documenti differenti unite nello stesso lavoro di stampa, anche affiancate due per foglio (con tasto **AFFIANCA 2 PAGINE**).
- Gestione delle stampe fascicolate e non fascicolate.

### ⚡ Stampa in background
- La finestra di stampa si chiude automaticamente dopo l'avvio e i lavori proseguono in background.
- Possibilità di continuare a utilizzare il programma durante la stampa.
- Indicatore di avanzamento con informazioni su fogli e documenti.
- Attesa di **3 secondi** per **Stampa subito**, con riepilogo e pulsante **ANNULLA** ben visibili vicino al tasto.
- Pulsante **Non mostrare più** nell'avviso (o opzione in *Impostazioni > Stampa*): senza avviso la stampa parte subito.
- Possibilità di annullare un lavoro ancora in elaborazione e di avviare più lavori senza attendere il completamento del precedente.

### 📄 Salva in PDF
- Esportazione in PDF senza stampanti virtuali, in due modalità.
- **Testo selezionabile – pagine originali**: copia le pagine originali conservando testo selezionabile e ricercabile, font e immagini, senza rasterizzazione e con file più leggeri; rispetta intervalli, esclusioni, ordine e copie.
- **PDF identico alla stampa**: esporta le pagine come immagine rispettando pagine per foglio, poster, scala, rotazione, colore, luminosità, contrasto, colori e inversione, con avanzamento e possibilità di annullare.

### 🎨 Colore, luminosità, contrasto e inversione
- Stampa a colori, modalità automatica e bianco e nero in scala di grigi.
- Regolazione della luminosità (Scuro/Chiaro) e del contrasto.
- Regolazione dei colori (Tenui/Vivi) con **Colori** e **Automatico**: a -100 scala di grigi, a +100 tinte più vive (disattivato in bianco e nero).
- Pulsante **Inverti i colori (negativo)** per stampare in negativo, valido anche per il bianco e nero; segnalato anche in **STAMPA TUTTO**.
- Anteprima aggiornata in tempo reale e pulsante **Azzera** per reimpostare luminosità, contrasto, colori e inversione.

### ⚙️ Gestione delle stampanti
- Elenco delle stampanti installate, ordinato alfabeticamente, con selezione di quella da usare.
- Accesso alle proprietà e alle impostazioni avanzate / opzioni della coda di stampa (fronte/retro, vassoi, qualità, colore, finitura).
- Lettura delle preferenze del driver/coda con riepilogo delle principali opzioni (colore, fronte/retro, orientamento).
- Memorizzazione delle preferenze per ciascuna stampante.

### 🔧 Impostazioni personalizzabili
- **Generale**: lingua italiana o inglese, avvio della finestra ingrandita, apertura in secondo piano, strumento iniziale, visualizzazione iniziale (miniature, pagine affiancate o ultima usata) e salvataggio automatico delle preferenze.
- **Stampa**: stampante predefinita, numero di copie, pagine per foglio, modalità colore, conferma per **Stampa subito** / più copie, scelta tra ultime impostazioni usate e impostazioni predefinite personali, ripristino delle impostazioni standard all'avvio.
- Preferenze salvate in `settings.json`.

### ⌨️ Scorciatoie da tastiera
- `Ctrl + O` apri PDF, `Ctrl + P` stampa con anteprima, `Ctrl + Shift + P` stampa subito.
- `Ctrl + F` cerca nel PDF, `Ctrl + C` copia il testo, `Ctrl + A` seleziona tutto il testo della pagina.
- `Ctrl + Tab` / `Ctrl + Shift + Tab` scheda successiva e precedente, `Ctrl + W` chiudi scheda, `Ctrl + ,` impostazioni.
- `F11` schermo intero, frecce / PagSu / PagGiu per navigare tra le pagine, `Ctrl + rotellina` per lo zoom.

### 🚀 Prestazioni e usabilità
- PDF mantenuti in memoria per una navigazione più fluida.
- Ridisegno delle pagine ottimizzato durante zoom e ridimensionamento, anteprima di stampa ottimizzata per evitare ricalcoli inutili.
- Finestre di dialogo spostabili, barra delle schede con scorrimento automatico, interfaccia compatta e finestra principale avviata ingrandita.

### 💻 Requisiti
- Linux o macOS (con sistema di stampa CUPS per le funzioni di stampa).
- Libreria PDFium.
- Una stampante configurata nel sistema per la stampa.

Programma open source — repository: https://github.com/gsepp86/Pdf-Reader-CP


## Novità 3.18.4

- **Protezione con password al salvataggio**: quando salvi un PDF compare una piccola finestra con la spunta «Proteggi con password» (non attiva di partenza). Se la attivi, il file salvato si apre solo con la password scelta (cifratura AES-256); dopo l'apertura stampa, copia e modifica restano consentite.

## Novità 3.18.3

- Stampa allineata a PDF Pro CP: numeri fogli tutti visibili con totale grande, «Impostazioni extra» a tendina, anteprima orizzontale più piccola.

## Novità 3.18.5

- **Arch Linux (AUR)**: aggiunto il supporto AUR con pacchetto `pdf-reader-cp` (stessa versione 3.18.5).
