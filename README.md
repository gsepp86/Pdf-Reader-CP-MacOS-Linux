# PDF Reader CP 3.15

**Lettore PDF avanzato con gestione multi-scheda e strumenti professionali di stampa.**

PDF Reader CP è un programma open source sviluppato da **Peppe CP con l'aiuto dell'intelligenza artificiale**, progettato per rendere la lettura, la gestione e soprattutto la stampa di documenti PDF più semplice, veloce e flessibile.

Realizzato in **Rust**, con interfaccia grafica egui e motore PDFium, offre un ambiente di lavoro intuitivo, con documenti organizzati in schede e strumenti di stampa avanzati.

La sua caratteristica principale è la possibilità di gestire e stampare grandi quantitativi di PDF, anche contemporaneamente, con controllo dettagliato su pagine, copie, disposizione, dimensioni e impostazioni della stampante.

## ❤️ Supporta il progetto

Se vuoi contribuire al mio lavoro ti lascio in basso il pulsante per contribuire anche con una piccola donazione simbolica visto il tempo che ti farò risparmiare per stampare grossi quantitativi di pdf ;-)

[![Donate via PayPal](https://img.shields.io/badge/Donate-PayPal-blue.svg?logo=paypal)](https://paypal.me/PeppeCP)


## ✨ Funzionalità principali

### 📚 Lettura e gestione dei PDF
- Apertura di più documenti PDF contemporaneamente tramite schede.
- Interfaccia compatta con barra superiore dedicata ai documenti e ai comandi principali.
- Apertura dei PDF tramite trascinamento direttamente nella finestra.
- Supporto per documenti protetti da password.
- Richiesta della password all'apertura e gestione degli errori di autenticazione.
- Chiusura delle singole schede o di tutti i documenti.
- Riordino delle schede tramite trascinamento.
- Numerazione delle schede quando i documenti aperti sono numerosi.
- Apertura dei PDF in una nuova scheda anche tramite doppio clic, comando Apri con o riga di comando.
- Gestione a istanza unica: i nuovi documenti vengono inseriti nella finestra già aperta.
- Possibilità di aprire i documenti in secondo piano senza interrompere il lavoro corrente.

### 🔎 Navigazione e strumenti di visualizzazione
- Miniature di tutte le pagine nella colonna laterale.
- Navigazione diretta tramite clic sulle miniature.
- Aggiornamento automatico delle anteprime durante lo scorrimento.
- Visualizzazione di due pagine affiancate.
- Ricerca del testo all'interno del PDF con evidenziazione dei risultati.
- Navigazione tra i risultati di ricerca, anche tra pagine differenti.
- Selezione e copia del testo contenuto nei PDF.
- Supporto alla selezione tramite mouse e tastiera.
- Strumento mano per spostare liberamente la pagina.
- Zoom tramite rotellina del mouse.
- Navigazione tramite frecce direzionali, PagSu e PagGiu.
- Scorrimento continuo tra le pagine con mouse e touchpad.
- Modalità schermo intero.

### 🖨️ Stampa avanzata
Una delle caratteristiche più complete di PDF Reader CP è il sistema di stampa, pensato anche per chi deve elaborare numerosi documenti ogni giorno.

- Stampa del documento corrente.
- Stampa immediata con le ultime impostazioni utilizzate.
- Stampa di tutti i PDF aperti con un unico comando (**STAMPA TUTTO**).
- Anteprima dettagliata prima della stampa.
- Numero di copie personalizzabile.
- Stampa fascicolata o non fascicolata.
- **Fronte/retro (duplex)** sul lato lungo (**verticale**, come un libro), sul lato corto (**orizzontale**, come un calendario) o **solo fronte**: la scelta segue da sola le impostazioni della stampante (coda CUPS), sia nella finestra Stampa sia con **Stampa subito**, e con il fronte/retro orizzontale l'anteprima si ruota.
- Intervallo di pagine personalizzato.
- Modalità **Escludi**, per stampare tutte le pagine tranne quelle selezionate.
- Possibilità di ripetere le pagine all'interno dello stesso intervallo.
- Supporto a espressioni come `1,1`, `2x3` e `1-3x2`.
- Disposizione di 1, 2, 4, 6, 9 o 16 pagine per foglio.
- Stampa di poster con suddivisione in 2×2, 3×3 o 4×4 fogli.
- Sovrapposizione regolabile dei bordi per facilitare il ritaglio e l'assemblaggio dei poster.
- Adattamento automatico alla pagina.
- Stampa a dimensioni reali (100%).
- Proporzione personalizzata dal 25% al 200%.
- Rotazione e centratura della pagina.
- Spostamento personalizzato sull'asse X e Y, con valori espressi in millimetri.
- Posizionamento tramite trascinamento o clic direttamente sull'anteprima.
- Pulsante per ripristinare il centraggio.

### 🗂️ STAMPA TUTTO e stampa a gruppo
Una funzione particolarmente utile per chi deve stampare grandi quantitativi di documenti differenti.

- Stampa sequenziale di tutti i PDF aperti.
- Riepilogo immediato di schede, pagine totali, fogli per copia, numero di copie e totale fogli.
- Visualizzazione delle informazioni relative alla stampante e alla modalità colore.
- Stampa rispettando l'ordine delle schede.
- Possibilità di modificare le impostazioni prima di avviare il lavoro.
- Opzione per utilizzare una copia per ciascun documento.
- **Stampa a gruppo:** possibilità di selezionare pagine specifiche da documenti differenti e unirle nello stesso lavoro di stampa.
- Possibilità di affiancare due pagine provenienti anche da PDF differenti sullo stesso foglio.
- Gestione delle stampe fascicolate e non fascicolate.

### ⚡ Stampa in background
- La finestra di stampa si chiude automaticamente dopo l'avvio.
- I lavori vengono avviati in background.
- Possibilità di continuare a utilizzare il programma durante la stampa.
- Indicatore di avanzamento con informazioni su fogli e documenti.
- Pulsante per annullare un lavoro ancora in elaborazione.
- Possibilità di avviare più lavori senza dover attendere il completamento di quello precedente.

### 📄 Salva in PDF
PDF Reader CP integra una funzione di esportazione PDF senza necessità di utilizzare stampanti virtuali.

Sono disponibili due modalità:

**1. Testo selezionabile – pagine originali**
- Crea un nuovo PDF copiando le pagine originali.
- Mantiene il testo selezionabile e ricercabile.
- Conserva font e immagini originali.
- Evita la rasterizzazione delle pagine.
- Genera normalmente file più leggeri.
- Rispetta intervalli, esclusioni, ordine e copie.

**2. PDF identico alla stampa**
- Esporta il risultato come immagine delle pagine stampate.
- Rispetta pagine per foglio e modalità poster.
- Applica scala, rotazione, colore, luminosità, contrasto, colori e inversione.
- Mostra l'avanzamento durante le elaborazioni più lunghe.
- Consente di annullare l'operazione.

Non è necessario installare Microsoft Print to PDF o altre stampanti virtuali.

### 🎨 Colore, luminosità, contrasto e inversione
- Stampa a colori.
- Modalità automatica.
- Bianco e nero (scala di grigi).
- Regolazione della luminosità tramite cursore Scuro/Chiaro.
- Regolazione indipendente del contrasto.
- **Regolazione dei colori** (Tenui/Vivi) con **Colori** e **Automatico**: a -100 la stampa è in scala di grigi, a +100 le tinte sono più vive.
- **Inverti i colori (negativo)**, valido anche per il bianco e nero: utile per risparmiare toner o per documenti con lo sfondo scuro.
- Anteprima aggiornata con le impostazioni selezionate.
- Pulsante per azzerare luminosità, contrasto, colori e inversione.

Particolarmente utile per migliorare la leggibilità delle scansioni sbiadite o con contrasto insufficiente.

### ⚙️ Gestione delle stampanti
- Elenco delle stampanti installate nel sistema, ordinato alfabeticamente.
- Selezione della stampante da utilizzare.
- Accesso alle proprietà e alle impostazioni avanzate del driver.
- Supporto alle preferenze del driver, tra cui fronte/retro, vassoi, qualità, colore e finitura.
- Utilizzo delle impostazioni predefinite della stampante.
- Riepilogo delle principali opzioni, come colore e fronte/retro.
- Memorizzazione delle preferenze per ciascuna stampante.

### 🔧 Impostazioni personalizzabili
La finestra Impostazioni consente di configurare il comportamento del programma.

**Generale**
- Lingua italiana o inglese.
- Avvio della finestra ingrandita.
- Apertura in secondo piano.
- Scelta dello strumento iniziale.
- Scelta della visualizzazione iniziale.
- Miniature, pagine affiancate o ripristino dell'ultima visualizzazione utilizzata.
- Salvataggio automatico delle preferenze.

**Stampa**
- Stampante predefinita.
- Numero di copie.
- Pagine per foglio.
- Modalità colore.
- Conferma prima della stampa di più copie.
- Scelta tra ultime impostazioni utilizzate e impostazioni predefinite personali.
- Ripristino delle impostazioni standard all'avvio, con possibilità di disattivarlo.

Le preferenze vengono salvate nel file `settings.json`.

### ⌨️ Scorciatoie da tastiera

| Combinazione | Funzione |
|---|---|
| `Ctrl + O` | Apri PDF |
| `Ctrl + P` | Stampa con anteprima |
| `Ctrl + Shift + P` | Stampa subito |
| `Ctrl + F` | Cerca nel PDF |
| `Ctrl + Tab` | Scheda successiva |
| `Ctrl + Shift + Tab` | Scheda precedente |
| `Ctrl + W` | Chiudi scheda |
| `Ctrl + ,` | Impostazioni |
| `Ctrl + C` | Copia testo selezionato |
| `Ctrl + A` | Seleziona tutto il testo della pagina |
| `F11` | Schermo intero |
| `Frecce / PagSu / PagGiu` | Navigazione tra le pagine |
| `Ctrl + rotellina` | Zoom |

Altri comandi sono disponibili direttamente nei menu e nelle barre degli strumenti.

### 🚀 Prestazioni e usabilità
- PDF mantenuti in memoria per una navigazione più fluida.
- Ridisegno delle pagine ottimizzato durante zoom e ridimensionamento.
- Anteprima di stampa ottimizzata per evitare ricalcoli inutili.
- Finestre di dialogo spostabili liberamente.
- Barra delle schede con scorrimento automatico quando necessario.
- Interfaccia compatta e organizzata.
- Finestra principale avviata ingrandita.

## 🆕 Novità della versione 3.15
- **Fronte/retro automatico anche con «Stampa subito»**: come nella finestra Stampa, la scelta segue le impostazioni della stampante e il programma non forza più una sola facciata. Se la coda CUPS stampa fronte/retro, **Stampa subito** stampa fronte/retro verticale o orizzontale secondo la stampante.
- **Lettura del fronte/retro più affidabile**: il lato di rilegatura viene letto dall'opzione che la coda riporta (`sides` con le stampanti IPP Everywhere, `Duplex` con i driver PPD) anche quando il valore non compare fra quelli elencati nel pannello delle opzioni, così il pulsante giusto viene spuntato più spesso.
- **Anteprima orizzontale già all'apertura**: se la stampante è impostata su fronte/retro orizzontale, aprendo la finestra Stampa il pulsante **Orizzontale** è già selezionato e l'anteprima è subito ruotata, senza doverlo scegliere a mano. La scelta si aggiorna a ogni apertura della finestra, cambiando stampante o modificando le opzioni della coda.
- Versione del programma portata alla **3.15**, la stessa della versione Windows.

## 🆕 Novità della versione 3.14
- **Fronte/retro più semplice**: in **Stampa…**, nel riquadro **Fronte/retro (duplex)**, l'opzione **Come la stampante** è stata tolta. Restano **Solo fronte** (una sola facciata), **Verticale (lato lungo)** (come un libro) e **Orizzontale (lato corto)** (come un calendario).
- **Scelta automatica dalla stampante**: aprendo la finestra di stampa il pulsante giusto è già spuntato in base a come è impostata la coda (fronte/retro orizzontale → **Orizzontale**, verticale → **Verticale**, una sola facciata → **Solo fronte**). Cambiando stampante o le opzioni della coda la scelta si aggiorna da sola; resta comunque modificabile a mano.
- **Anteprima ruotata**: con il fronte/retro **Orizzontale** l'anteprima del foglio viene ruotata di 90°, così si vede subito come la pagina si presenta sul foglio.
- **Dimensioni reali (100%) predefinite**: la scala di stampa parte da **Dimensioni reali (100%)** invece di «Adatta alla pagina», per mantenere invariata la formattazione delle pagine. Resta possibile scegliere «Adatta alla pagina» o «Proporzione personalizzata».
- Versione del programma portata alla 3.14.

## 🆕 Novità della versione 3.13
- **Fronte/retro (duplex) in orizzontale o verticale**: nella finestra **Stampa…** c'è il nuovo riquadro **Fronte/retro (duplex)** con le scelte **Come la stampante**, **Solo fronte**, **Verticale (lato lungo)** e **Orizzontale (lato corto)**. Verticale gira il foglio sul lato lungo, come un libro; orizzontale sul lato corto, come un calendario.
- La scelta vale per **Stampa…**, **Stampa subito** e **STAMPA TUTTO / A GRUPPO**, compare nel riepilogo della stampa subito e viene ricordata insieme alle altre impostazioni di stampa.
- Su macOS e Linux il programma usa l'opzione che la coda CUPS riporta (`sides` o `Duplex`), quindi il fronte/retro si imposta senza aprire il pannello della stampante; se la coda non la riporta, la finestra lo dice.
- Versione del programma portata alla 3.13.

## 🆕 Novità della versione 3.12
- **Regolazione dei colori in stampa**: in **Stampa… > Colore, luminosità, contrasto e inversione** c'è il nuovo cursore **Colori** (Tenui/Vivi) accanto a Scuro-Chiaro e Contrasto. Vale con **Colori** e **Automatico**: a -100 la stampa diventa in scala di grigi, a 0 resta come il PDF, a +100 le tinte sono più vive. Con **Bianco e nero** il cursore è disattivato, perché il grigio non ha colori da regolare.
- **Inverti i colori**: nuovo tasto **Inverti i colori (negativo)**, valido in tutte le modalità, compreso il bianco e nero: le pagine vengono stampate come un negativo (il bianco diventa nero e viceversa), utile per risparmiare toner o per documenti dallo sfondo scuro.
- Le nuove regolazioni si vedono subito nell'anteprima e valgono per la stampa e per il **PDF immagine** di **Salva in PDF…**; la finestra **STAMPA TUTTO** segnala quando i colori sono invertiti e c'è il tasto **AFFIANCA 2 PAGINE** per passare al 2 su 1 senza aprire le impostazioni.
- Il tasto **Azzera** ora riporta a zero luminosità, contrasto e colori e toglie l'inversione.
- Versione del programma portata alla 3.12, allineata alla versione per Windows.

## 🆕 Novità della versione 3.9
- **Stampa subito con 3 secondi di attesa**: con `Ctrl + Maiusc + P` (o il tasto della stampa immediata) compare sotto il tasto una finestrella **più visibile** con il riepilogo di come sta stampando (stampante, pagine, fogli, copie, colore, N su 1, poster), il tasto **ANNULLA** per fermare una stampa partita per sbaglio e il tasto **NON MOSTRARE PIÙ** che toglie attesa e avviso dalle prossime stampe (utile con tante schede: la stampa parte subito e il lavoro è più veloce). L'avviso si riattiva in Impostazioni > Stampa.
- Le altre due stampe (**Stampa… con anteprima** e **STAMPA TUTTO / A GRUPPO**) partono subito, senza attendere.

## 🆕 Novità della versione 3.7
- Salvataggio in PDF con mantenimento del testo selezionabile e ricercabile.
- Copia delle pagine originali senza rasterizzazione.
- Esportazione alternativa come immagine identica alla stampa.
- Miglioramenti alla gestione della stampa multipla.
- Supporto ai PDF protetti da password.
- Miglioramenti alla gestione delle finestre e delle operazioni in background.

## 💻 Requisiti
- Windows 10 / Windows 11 a 64 bit.
- Libreria PDFium, scaricata automaticamente durante la compilazione.
- Stampante installata nel sistema per utilizzare le funzioni di stampa.

## 📥 Installazione e compilazione

**Metodo 1 – Creazione dell'installer direttamente su Windows**

1. Installa Rust da https://rustup.rs
2. Scarica o clona il repository.
3. Esegui `build.bat`.
4. Lo script scarica automaticamente PDFium e Inno Setup, se necessari.
5. Al termine troverai l'installer nella cartella `dist`.

**Metodo 2 – Compilazione tramite GitHub Actions**

1. Carica il progetto su GitHub.
2. Apri la sezione Actions.
3. Seleziona il workflow **Crea installer**.
4. Avvia Run workflow.
5. Scarica l'installer dagli Artifacts al termine della compilazione.

Il workflow può anche allegare automaticamente l'installer alla release quando viene indicato un tag di versione.

## 🌍 Open Source
PDF Reader CP è un progetto sviluppato da Peppe CP con il supporto dell'intelligenza artificiale.

Il progetto nasce con l'obiettivo di mettere a disposizione uno strumento pratico e completo per la lettura e soprattutto la gestione della stampa di documenti PDF, riducendo i tempi di lavoro e semplificando le operazioni ripetitive.

Repository GitHub:
https://github.com/gsepp86/Pdf-Reader-CP-MacOS-Linux/
