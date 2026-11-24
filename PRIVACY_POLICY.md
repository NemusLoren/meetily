# Informativa sulla privacy di Trascrivi Seduta

*Ultimo aggiornamento: 16 novembre 2026. Documento tecnico sul funzionamento del software, non un parere legale.*

## In breve

Trascrivi Seduta elabora le sedute **sul tuo computer**. Il progetto non gestisce server che ricevono le tue registrazioni o trascrizioni, e chi lo sviluppa non può vederle.

## Dove stanno i dati

Registrazioni, trascrizioni e riassunti sono salvati in locale. Trascrizione e riassunti con modelli locali non inviano l'audio né il testo online.

## Connessioni di rete

Il software può collegarsi a internet nei casi seguenti:

- **Scaricare i modelli** di trascrizione e di riassunto, la prima volta o quando li scegli.
- **Ollama (facoltativo)**: se lo usi per i riassunti, il testo va al server Ollama indicato nelle impostazioni, di norma sul tuo stesso computer. Non indicare server di altre persone.
- **Avviso di nuove versioni**: all'avvio (al massimo una volta al giorno) l'app chiede a GitHub qual è l'ultima release pubblicata. Si legge solo il numero di versione; nessun dato su di te, sulle sedute o sul computer viene inviato, ma GitHub vede come per ogni richiesta web l'indirizzo IP. Si disattiva in **Impostazioni → Preferenze → Aggiornamenti**.
- **Nessuna statistica d'uso**, nessun provider di riassunto o trascrizione in cloud, nessuna icona scaricata da internet.

L'aggiornamento si scarica e si installa solo se lo confermi, e solo se la firma è valida ([docs/AGGIORNAMENTI.md](docs/AGGIORNAMENTI.md)).

## Cifratura e protezione

Con la password master, **database e registrazioni sono cifrati sul disco** (SQLCipher per il database; XChaCha20-Poly1305 per audio e file delle sedute). La chiave dati è protetta dalla password e dalla risposta segreta, e sta in memoria solo dopo lo sblocco. **Se perdi sia la password sia la risposta segreta i dati non si recuperano.** Alcune copie temporanee esistono in chiaro per pochi secondi durante l'uso e il testo di una trascrizione in corso è tenuto anche dal motore web finché la seduta non è salvata: i dettagli e i limiti sono in [docs/CIFRATURA.md](docs/CIFRATURA.md). Tieni attiva anche la cifratura del disco (FileVault su Mac, BitLocker su Windows) e proteggi l'accesso al computer.

## Pazienti e cartelle

L'app organizza le sedute per paziente (nome o sigla scelti da te) e per giorno. Questi dati restano **solo sul tuo computer**, nel database dell'app, come le sedute. Ogni cartella può avere una password: oggi blocca l'accesso dall'interfaccia ma **non cifra** i dati (vale l'avvertenza qui sopra). Per ridurre i rischi puoi usare una sigla invece del nome. L'app non invia nulla all'esterno.

## Backup

Il backup crea un file `.tsbackup` **cifrato** (XChaCha20-Poly1305, chiave derivata dalla password master con Argon2id). Puoi salvarlo dove vuoi, anche in una cartella sincronizzata con Dropbox o Google Drive: l'app non si collega a quei servizi e il file è illeggibile senza la password. L'intestazione in chiaro contiene solo versione, data e parametri tecnici, nessun dato clinico. Senza la password un backup **non si può recuperare**.

## Le tue responsabilità di professionista

Le sedute sono **dati relativi alla salute** (art. 9 GDPR). Resta a te, come titolare del trattamento, garantire base giuridica, consenso informato del paziente alla registrazione, misure di sicurezza adeguate, tempi di conservazione e cancellazione, e il rispetto del segreto professionale.

## Contatti

info@leandromancino.it

Software derivato da Meetily (Zackriya Solutions), licenza MIT.
