# Aggiornamenti dell'app

L'app controlla su **GitHub Releases** (`NemusLoren/meetily`) se esiste una versione più nuova e, se vuoi, la **scarica, controlla la firma, installa e si riavvia da sola**. I dati (database, registrazioni, impostazioni) stanno fuori dall'app e non si toccano.

- All'avvio, al massimo una volta al giorno, compare l'avviso con **Installa e riavvia** o **Non ora**.
- In **Impostazioni → Preferenze → Aggiornamenti** c'è «Controlla ora» e l'interruttore per spegnere il controllo automatico.
- L'aggiornamento non parte mentre registri.
- La richiesta contiene solo la versione e il tipo di computer; GitHub vede l'indirizzo IP come per ogni richiesta web.
- Ogni aggiornamento è **firmato con una chiave privata tua**: l'app lo installa solo se la firma è valida (la chiave pubblica sta in `tauri.conf.json`).

## Pubblicare una versione nuova (per chi sviluppa)

1. Alza il numero di versione in `frontend/src-tauri/tauri.conf.json`, `frontend/src-tauri/Cargo.toml` e `frontend/package.json` (stesso numero). Senza questo l'app non vede differenze.
2. Da `frontend/`: `scripts/release-macos.sh "cosa cambia in questa versione"`. Fa la build firmata con il Developer ID, crea il `.dmg`, lo notarizza e applica lo staple, firma l'archivio di aggiornamento e prepara i file in `target/release/bundle/release/v<versione>/`.
3. Su GitHub: **Releases → Draft a new release**, tag `v<versione>` (stesso numero), poi trascina **tutti e quattro i file** della cartella (`.dmg`, `.app.tar.gz`, `.app.tar.gz.sig`, `latest.json`) e **Publish release**.
4. Le app già installate vedono la versione al prossimo controllo. Il file `latest.json` deve chiamarsi esattamente così: l'app lo cerca in `releases/latest/download/latest.json`.

La release deve essere **pubblica** e non una bozza né una pre-release, altrimenti `latest` non la trova.

## La chiave degli aggiornamenti: da custodire

- La chiave privata è `~/.tauri/trascrivi-updater.key`; la sua password sta nel Portachiavi («trascrivi-updater-key»).
- **Falle un backup** (file e password) in un posto sicuro. Se la perdi, le app già installate non potranno più essere aggiornate da sole: andranno reinstallate a mano con una nuova chiave.
- Chi ha la chiave può pubblicare aggiornamenti che le app accettano: non condividerla e non metterla nel repository.

## Limiti attuali

- Solo **macOS Apple Silicon**: per Windows o Mac Intel servono altri file nella stessa release (`latest.json` con più piattaforme) e un build su quel sistema.
- La **prima installazione** di una versione con aggiornamento automatico va fatta a mano (dal `.dmg`); le successive no.
- Le versioni precedenti a questa funzione non si aggiornano da sole.
