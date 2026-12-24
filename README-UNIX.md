# PDF Reader CP per macOS e Linux

Port della versione Windows 3.12 con in più il fronte/retro nella finestra di stampa: stesso
programma (egui + PDFium), stesso look, con stampa funzionante su macOS e Linux.

## Novità della 3.18

- **Tastiera nelle finestre**: **Invio** conferma l'azione principale (per esempio Stampa), **Esc** annulla o chiude, **Tab** e **Maiusc+Tab** si spostano tra campi e pulsanti con il fuoco ben visibile. Invio non attiva mai da solo azioni distruttive; nei campi di testo su una riga conferma solo il campo, senza stampare.
- Versione del programma portata alla 3.18.

## Novità della 3.17

- **STAMPA TUTTO più semplice**: finestra sobria con caratteri moderati; le copie che stanno per essere stampate sono in una sezione separata a sinistra e il **totale dei fogli** è in grande a destra, così si vede subito quanto verrà stampato.
- **Unione di pagine tra schede nella stampa normale**: nella finestra **Stampa** si scelgono le pagine di ogni scheda aperta (per esempio pagina 1 di un file e pagina 4 di un altro) e si possono stampare insieme (**Stampa gruppo**) oppure unire in un nuovo PDF (**Unisci in PDF**), anche con 2, 4, 6, 9 o 16 pagine per foglio.
- **Finestra di stampa regolata sul foglio**: se il foglio è orizzontale la finestra si allarga e l'anteprima è orizzontale e dritta, con le pagine affiancate; se è verticale resta come prima.
- **Ingrandimento e riduzione personalizzati dal 10% al 400%**, con spostamento della pagina nel foglio anche fuori dai margini: la parte fuori viene tagliata, utile per ingrandire solo la zona che serve. Funziona anche con più pagine per foglio.
- **Condividi nel menu File**: copia il file per incollarlo in WhatsApp o in una e-mail, apre WhatsApp o la posta, copia il percorso e mostra il file nella cartella.
- Versione del programma portata alla 3.17.

## Novità della 3.16

- **Installazione diretta**: nella finestra **Info** il tasto **Installa l'ultima versione**
  cerca l'ultima release, scarica il pacchetto di questo sistema (`.pkg`/`.dmg` su macOS,
  `.deb`, `.pkg.tar.zst` o `.apk` su Linux) e avvia l'installazione: non serve passare dal
  sito GitHub. Su Linux si usa `pkexec` (finestra della password) e, se manca, si apre il
  programma di installazione della distribuzione.
- Versione del programma portata alla 3.16.

## Novità della 3.15

- **Fronte/retro (duplex) automatico**: il riquadro **Fronte/retro (duplex)** ha le scelte
  **Solo fronte**, **Verticale (lato lungo)** e **Orizzontale (lato corto)**. Aprendo la
  finestra il pulsante giusto è già spuntato secondo come è impostata la coda CUPS (`sides`
  con le stampanti IPP Everywhere, `Duplex` con i driver PPD), anche quando il valore non
  compare fra quelli elencati: non serve più scegliere «Come la stampante» a mano.
- **Fronte/retro anche con «Stampa subito»**: se la stampante stampa fronte/retro, la stampa
  subito usa lo stesso fronte/retro verticale o orizzontale, senza forzare una sola facciata.
- **Anteprima ruotata**: con il fronte/retro **Orizzontale** l'anteprima del foglio è ruotata
  di 90° già all'apertura della finestra.
- **Dimensioni reali (100%) predefinite**: la scala di stampa parte da **Dimensioni reali**
  invece di «Adatta alla pagina», per non alterare la formattazione delle pagine.
- La scelta vale per **Stampa…**, **Stampa subito** e **STAMPA TUTTO / A GRUPPO**, si vede
  nel riepilogo della stampa subito e viene ricordata, come le altre impostazioni di stampa.
- Se la stampante non riporta il fronte/retro nella coda, la finestra lo dice e resta il
  tasto **Opzioni stampante (CUPS)…** per le altre opzioni.
- Versione del programma portata alla 3.15.

## Novità della 3.12

- **Regolazione dei colori in stampa**: in **Stampa… > Colore, luminosità, contrasto e
  inversione** c'è il nuovo cursore **Colori** (Tenui/Vivi), accanto a Scuro-Chiaro e
  Contrasto. Vale con **Colori** e **Automatico**: a -100 il foglio diventa in scala di
  grigi, a 0 resta come il PDF, a +100 le tinte sono più vive. Con **Bianco e nero** il
  cursore è disattivato, perché il grigio non ha colori da regolare.
- **Inverti i colori (negativo)**: le pagine vengono stampate come un negativo (il bianco
  diventa nero e viceversa), anche in **Bianco e nero**: utile per risparmiare toner o per
  documenti con lo sfondo scuro.
- Le regolazioni si vedono subito nell'anteprima, valgono per **Stampa subito**, **STAMPA
  TUTTO / A GRUPPO** e per il **PDF immagine** di **Salva in PDF…**; la finestra **STAMPA
  TUTTO** segnala quando i colori sono invertiti, e c'è il tasto **AFFIANCA 2 PAGINE** per
  passare al 2 su 1 senza aprire le impostazioni.
- Il tasto **Azzera** riporta a zero luminosità, contrasto e colori e toglie l'inversione.

## Novità della 3.9

- **Stampa subito** (`Ctrl+Maiusc+P` o `Cmd+Maiusc+P`, tasto della stampa immediata): parte
  dopo **3 secondi**, e in quei 3 secondi compare sotto il tasto una finestrella **più visibile**
  con il riepilogo di come sta stampando (stampante, pagine, fogli, copie, colore, N su 1,
  poster) e i tasti **ANNULLA** e **NON MOSTRARE PIÙ**: il primo ferma una stampa partita per
  sbaglio, il secondo toglie l'attesa e l'avviso dalle prossime stampe, cosi' con tante schede
  la stampa parte subito e il lavoro e' piu' veloce. L'avviso si riattiva in
  **Impostazioni > Stampa**.
- **Stampa… con anteprima** e **STAMPA TUTTO / A GRUPPO** partono subito, senza attesa.

## Cosa cambia rispetto a Windows

Il codice Windows non e' stato toccato: le differenze sono tutte dietro
`#[cfg(windows)]` / `#[cfg(not(windows))]`, e il workflow di build Windows resta com'era.

| | Windows | macOS / Linux |
|---|---|---|
| Stampa | spooler GDI | CUPS (comando `lp`) |
| Interfaccia di stampa | anteprima + finestra del driver | anteprima + opzioni della coda CUPS nella finestra **Stampa** |
| `pdfium.dll` | accanto a `PDFReaderCP.exe` | `libpdfium.dylib` / `libpdfium.so` accanto all'eseguibile |
| Pacchetto | installer Inno Setup | `.app` (macOS), `.deb` + `.pkg.tar.zst` + `.apk` + `.tar.gz` (Linux) |

## Interfaccia di stampa su Linux

La finestra **Stampa…** (Ctrl+P) e' la stessa di Windows: stampante, copie, fascicola,
intervallo pagine, pagine per foglio, scala, rotazione, centratura, colore, chiaro/scuro,
contrasto, regolazione dei colori e inversione, con anteprima del foglio. Si puo' spostare trascinandola per la barra del titolo e comprende
anche la **stampa poster**: una pagina ingrandita e divisa su piu' fogli (fino a 4x4) con
sovrapposizione in millimetri per unirli; nella striscia di sovrapposizione vengono stampati
i segni di taglio e la scritta R<riga>C<colonna> di ogni foglio.

Il tasto **Salva in PDF…** accanto a **Stampa** scrive le stesse pagine in un file PDF invece

di mandarle alla stampante: la composizione (intervallo, "Tutto tranne", N su 1, poster,
colore, chiaro/scuro, contrasto, colori e inversione) e' quella dell'anteprima e la
risoluzione e' 300 dpi, come il lavoro inviato a CUPS. La conversione la fa il programma stesso: non servono `cups-pdf`, un driver
PDF o strumenti esterni come `img2pdf`. Sopra ogni immagine c'e' un livello di testo
invisibile con i caratteri di PDFium nella posizione originale, quindi il testo nel file
salvato si seleziona, si copia e si cerca come in un PDF normale (con la stampa poster il
livello di testo non viene scritto).

Con l'opzione **Testo selezionabile** attiva (predefinita, 1 pagina per foglio e senza
poster) il PDF viene invece scritto in **vettoriale**: le pagine originali vengono copiate
con `copy_page_range_from_document` di PDFium, quindi testo, font e immagini restano quelli
del file di partenza, senza rasterizzare niente, e il PDF e' molto piu' leggero. Togliendo
la spunta si torna al PDF immagine a 300 dpi con il livello di testo invisibile.

La finestra **Info** mostra la versione e il pulsante **Cerca la versione piu' recente**
(release su GitHub), con il link alla pagina quando ce n'e' una nuova.

Al posto della finestra "Proprieta' driver" c'e' il tasto **Opzioni stampante (CUPS)…**:
le opzioni della coda (fronte/retro, vassoio, qualita', colore, finitura...) sono lette da
`lpoptions` e si scelgono da menu a tendina direttamente nel programma. Restano nascoste
finche' non si apre il tasto, cosi' la finestra **Stampa** resta compatta. Le scelte valgono
per il lavoro inviato e vengono ricordate per quella stampante. Nessun comando da digitare.

Il **fronte/retro** ha anche un riquadro suo, **Fronte/retro (duplex)**, con le scelte **Solo
fronte**, **Verticale (lato lungo)** e **Orizzontale (lato corto)**: non serve cercare l'opzione
fra quelle della coda. All'apertura della finestra il pulsante è già spuntato secondo come è
impostata la coda; **Solo fronte** stampa su un lato solo e, se il driver della stampante non
riporta un valore per il lato singolo, resta come e' impostata la coda.

CUPS resta il servizio di stampa del sistema (e' cosi' su Linux e su macOS): il programma
non lo evita, ma non richiede piu' di usare il terminale. Se CUPS non e' installato, la
finestra lo dice all'inizio del lavoro invece di fallire in silenzio.

## Versioni 3.7.0: cosa arriva da Windows

- **Pagine affiancate** (2 per volta, come un libro aperto) con la scelta salvata nelle
  impostazioni: File > *Pagine affiancate (2 per volta)* oppure Impostazioni > Generale.
- **Posizione X/Y in millimetri** con *Proporzione personalizzata*: si scrive nei campi X e Y
  della finestra Stampa o si trascina la pagina nell'anteprima (clic = centra li').
- **PDF vettoriale**: salvataggio che copia le pagine originali senza rasterizzarle (testo,
  font e immagini intatti), accanto al PDF immagine a 300 dpi con testo invisibile.
- **Stampa poster anche con STAMPA A GRUPPO**: ogni pagina scelta viene divisa nei fogli
  della griglia e le pagine dei vari file vengono impaginate insieme nello stesso lavoro,
  con sovrapposizione, segni di taglio e numerazione R<riga>C<colonna> come sempre.

## Requisiti

- **macOS 10.13+** (binario universale arm64 + x86_64), verificato su macOS 12 Monterey
- **Linux x86_64 / arm64**, glibc 2.35+ (Ubuntu 22.04 o successiva), CUPS (`cups-client`),
  OpenGL e librerie X11/Wayland di sistema

## Compilare

```bash
./build-unix.sh              # per il sistema corrente -> dist/
./build-unix.sh --universal  # solo macOS: binario universale
```

Lo script scarica PDFium da `bblanchon/pdfium-binaries`, compila in release e crea:

- Linux (glibc): `dist/PDFReaderCP_3.15_amd64.deb`, `dist/PDFReaderCP-3.15-linux-x64.tar.gz`
  e `dist/PDFReaderCP-3.15-x86_64.pkg.tar.zst` (Arch)
- Linux (musl): `dist/PDFReaderCP_3.15_amd64.apk` (Alpine), compilato con `pdfium-linux-musl-x64`
- macOS: `dist/PDFReaderCP-3.15-macos-universal.dmg` (installer), `dist/PDFReaderCP-3.15-macos-universal.pkg` (installer) e `dist/PDFReaderCP-3.15-macos-universal.zip` (app da scompattare)

Dipendenze per compilare su Linux:

```bash
sudo apt install libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev \
  libxrandr-dev libxi-dev libgl1-mesa-dev libegl1-mesa-dev libcups2-dev
```

`libcups2-dev` serve al link: il crate `printers` (lo stesso di Windows, in versione
Unix) collega la libreria CUPS del sistema. A runtime basta `libcups2`, gia' presente
sui sistemi con CUPS.

## Installare

**macOS (Intel e Apple Silicon, macOS 10.13 o successivo, Monterey compresa)** — in tutti
i modi l'app finisce in *Applicazioni*.

**1. `.pkg` (consigliato)** — doppio clic su `PDFReaderCP-3.15-macos-universal.pkg` e segui
l'installazione. Il pacchetto installa l'app **e toglie la quarantena**, quindi l'app si
apre subito. Se macOS blocca il pacchetto stesso (*sviluppatore non identificato*):
*Impostazioni di Sistema > Privacy e sicurezza > Apri comunque*, una volta sola.

**2. `.dmg`** — apri `PDFReaderCP-3.15-macos-universal.dmg` e trascina `PDFReaderCP` nel
collegamento *Applications* (Applicazioni); poi espelli l'immagine. Al primo avvio:

- **macOS 12 Monterey e precedenti**: clic destro sull'app > **Apri** > **Apri**.
- **macOS 13 o successivi**: doppio clic, poi *Impostazioni di Sistema > Privacy e
  sicurezza* > **Apri comunque**.
- Da Terminale (macOS 12): `xattr -dr com.apple.quarantine /Applications/PDFReaderCP.app`

**3. `.zip` senza nessun avviso** — la quarantena la mette il browser, non il Terminale:

```bash
curl -L -o /tmp/pcrp.zip \
  https://github.com/gsepp86/Pdf-Reader-CP-MacOS-Linux/releases/latest/download/PDFReaderCP-3.15-macos-universal.zip
unzip -q /tmp/pcrp.zip -d /Applications
```

### Perche' compare "Apple non puo' verificare se contiene malware"

Non e' un errore del programma ne' un problema di macOS 12: l'avviso lo mostra macOS per
ogni app scaricata da internet che non sia firmata con un certificato **Developer ID**
Apple e notarizzata. L'app e' firmata ad-hoc (obbligatorio sui Mac Apple Silicon) e
funziona; i tre modi qui sopra servono a superare quell'avviso.

**Linux (.deb)**

```bash
sudo dpkg -i PDFReaderCP_3.15_amd64.deb
sudo apt -f install   # solo se mancano dipendenze
```

**Linux (tar.gz)** — estrai dove preferisci e avvia `./PDFReaderCP` tenendo `libpdfium.so`
nella stessa cartella.

**Arch Linux (.pkg.tar.zst)**

```bash
sudo pacman -U PDFReaderCP_3.15_x86_64.pkg.tar.zst
```

**Alpine Linux (.apk)** — pacchetto compilato contro musl:

```bash
sudo apk add --allow-untrusted ./PDFReaderCP_3.15_amd64.apk
```

Il `.apk` e' senza firma (non c'e' una chiave Alpine pubblicata): `--allow-untrusted` serve
solo la prima volta, poi il programma si avvia come `pdfreadercp` o dal menu.

## Percorsi: differenze tra Windows, macOS e Linux

Sono state evitate le assunzioni tipiche di Windows, che su Linux si rompono:

- **Nessuna unita' o lettera di disco**: tutto passa da `PathBuf`/`Path::join`, quindi
  `/home/utente/file.pdf` e `/Users/utente/file.pdf` funzionano senza modifiche.
- **Maiuscole/minuscole**: Linux distingue `Documento.PDF` da `documento.pdf`. Il filtro
  "Apri PDF" accetta sia `.pdf` sia `.PDF`; due file con nome che differisce solo per le
  maiuscole restano due schede distinte (su Windows sarebbero lo stesso file).
- **Separatori**: nessun `\` nel codice o negli script; i pacchetti usano percorsi `/`
  (`Contents/MacOS`, `usr/lib/pdfreadercp`, `share/applications`).
- **Cartella dei dati**: `dirs` sceglie da solo `~/.config/PDFReaderCP` su Linux e
  `~/Library/Application Support/PDFReaderCP` su macOS.
- **File temporanei**: `std::env::temp_dir()` rispetta `TMPDIR`.
- **Libreria PDFium**: cercata accanto all'eseguibile (dentro `PDFReaderCP.app/Contents/MacOS`
  su macOS), con ricaduta sulla libreria di sistema.

## Firma e notarizzazione (opzionale)

Per togliere del tutto l'avviso di Gatekeeper servono un account **Apple Developer** a
pagamento, il certificato *Developer ID Application* e la notarizzazione con `notarytool`
(macOS 10.15+):

```bash
export MACOS_SIGN_IDENTITY="Developer ID Application: Nome Cognome (TEAMID)"
xcrun notarytool store-credentials PDFReaderCP \
  --apple-id utente@example.com --team-id TEAMID --password parola-app
./build-unix.sh --universal        # firma, notarizza e applica il biglietto
```

Con `MACOS_SIGN_IDENTITY` impostata la firma usa `--options runtime` e un timestamp
(serve alla notarizzazione); con `MACOS_NOTARY_PROFILE` (il nome dato a
`store-credentials`) lo zip viene notarizzato e il biglietto applicato all'app con
`stapler` prima di creare DMG e PKG. Senza queste variabili resta la firma ad-hoc, che
funziona ma richiede uno dei tre sblocchi descritti sopra.

## Release automatica

`.github/workflows/rust.yml` (macOS e Linux; l'installer Windows ha il suo workflow):

- trigger: push su `main`, su un ramo `release/v*` o un tag `v*`;
- job **Linux x86_64** su `ubuntu-22.04` (glibc compatibile con le distro recenti);
- job **Alpine** in un container `alpine:3.20`, per il pacchetto `.apk` (musl);
- job **macOS universale** su `macos-15` (arm64 + x86_64 con `lipo`);
- artefatti in *Artifacts*; con `release/v*` o un tag finiscono anche nella Release.

## Note

- Istanza unica sulla porta locale `127.0.0.1:47653`, come su Windows.
- I PDF protetti da password chiedono la password in una finestra di dialogo solo quando il
  file e' davvero protetto (stesso comportamento di Windows).
- Cmd/Ctrl sono gestiti da egui (`Modifiers::COMMAND`): su macOS valgono Cmd+O, Cmd+P, ecc.
- La finestra e' senza cornice di sistema: su macOS/Linux bordi e angoli sono trascinabili
  per ridimensionarla; su Windows il comportamento resta quello originale.
