# Cifratura dei dati

Con la password master, **database e registrazioni sono cifrati sul disco**. Chi apre direttamente la cartella dei dati
(senza passare dall'app) vede solo dati illeggibili.

## Cosa è cifrato

| Dato | Come |
| --- | --- |
| Database (sedute, trascrizioni, riassunti, pazienti, note, riepiloghi AI) | SQLCipher (AES-256), compilato dentro l'app: identico su macOS e Windows |
| Audio delle sedute (`audio.mp4` e simili) | XChaCha20-Poly1305 a blocchi da 1 MiB, **stesso nome del file** (si riconosce da una firma all'inizio) |
| `metadata.json` e `transcripts.json` nelle cartelle delle sedute | come l'audio |
| Pezzi audio di una registrazione in corso (`.checkpoints`) | come l'audio, appena scritti |
| Backup `.tsbackup` | già cifrati (vedi [Backup](BACKUP.md)); i file audio entrano decifrati nel backup, che è cifrato a sua volta |

## Come funziona la chiave

- All'impostazione della password si crea una **chiave dati casuale** (64 byte), che non cambia mai.
- Su disco (`data-key.json`) la chiave sta solo **avvolta**: una copia protetta dalla password (Argon2id, 64 MiB, 3 passate)
  e una protetta dalla **risposta segreta**, usata per reimpostare la password.
- Dopo lo sblocco la chiave vive solo in memoria. Cambiare password non ricifra i dati.
- Le password delle **cartelle paziente** restano un blocco di interfaccia: non sono una seconda cifratura.

## Cosa NON è protetto

- **Se perdi la password e dimentichi la risposta segreta, i dati non si recuperano.** Non esiste una chiave di riserva.
- **La risposta segreta è più debole di una password**: chi la indovina può sbloccare i dati. Scegli una risposta che altri non possono indovinare.
- Con l'app aperta e sbloccata, chi usa il computer vede i dati come te. Il blocco serve a protezione dell'archivio chiuso.
- Durante l'uso alcuni file esistono **in chiaro per pochi secondi**: la copia temporanea usata da FFmpeg per riascoltare o ritrascrivere,
  il file audio finale appena prodotto dall'unione dei pezzi, e le registrazioni importate prima di essere cifrate. Le copie temporanee
  stanno in `tmp/` nella cartella dati e vengono cancellate subito e a ogni avvio dell'app.
- Una **registrazione interrotta da un arresto improvviso** può lasciare pezzi non ancora cifrati finché non riapri l'app (poi vengono cifrati).
- Il **testo della trascrizione in corso** è tenuto anche dal motore web dell'app (IndexedDB) per il recupero dopo un arresto, ed è in chiaro
  finché la seduta non viene salvata.
- La cancellazione dei vecchi file in chiaro sovrascrive il contenuto, ma su dischi SSD non dà garanzie assolute. Con **FileVault** (Mac) o
  **BitLocker** (Windows) attivi si copre anche questo: la cifratura dell'app non lo sostituisce.
- I **nomi delle cartelle** delle sedute e la loro data di creazione sono visibili nel file system.
- I **modelli** scaricati non sono dati clinici e non sono cifrati.

## Primo avvio dopo l'aggiornamento

- **Installazione nuova**: la password si sceglie nella configurazione; il database nasce già cifrato.
- **Hai già una password**: al primo sblocco l'app crea la chiave, converte il database (con verifica prima di togliere il vecchio file)
  e cifra le registrazioni in background, con un indicatore di avanzamento. Poi chiede **una volta** di riscrivere la risposta segreta,
  per poter reimpostare la password in futuro senza perdere i dati.
- **Non hai ancora una password**: l'app propone di sceglierla per cifrare i dati.
- Se l'app si chiude durante la conversione, riprende da dove era arrivata al prossimo sblocco.
- **Fai prima un backup** (Impostazioni → Backup) e verifica che si riapra: la conversione tocca tutti i tuoi dati.

## Per chi sviluppa

- Moduli: `keystore.rs` (chiavi), `secure_file.rs` (file cifrati e file temporanei), `data_protection.rs` (conversione),
  `database/manager.rs` (database bloccato/aperto), `app_lock.rs` (sblocco).
- Il gestore del database parte come «guscio» bloccato: finché non si sblocca, le interrogazioni falliscono con errori normali.
- Per scrivere o leggere file di una seduta usa sempre `secure_file` (`write_atomic`, `read_all`, `open_reader`, `plain_for_read`),
  mai `std::fs` direttamente.
- Compilare richiede **Perl** e **make** (per OpenSSL incluso nell'app). Su Windows installa [Strawberry Perl](https://strawberryperl.com/) e NASM.
