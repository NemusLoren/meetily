//! Attivazione della cifratura dei dati e conversione di quelli esistenti.
//!
//! - **Database**: convertito in un database SQLCipher con `sqlcipher_export` verso un file nuovo; il
//!   vecchio file in chiaro viene tolto solo dopo aver controllato che il nuovo contenga gli stessi dati.
//! - **File delle sedute** (audio e file di supporto): cifrati sul posto, uno alla volta, in modo
//!   ripetibile: se l'app si chiude a metà, al prossimo sblocco si riprende da dove era arrivata.
//!
//! La chiave dati viene scritta su disco (avvolta dalla password) **prima** di toccare i dati, così
//! un arresto durante la conversione non può lasciare dati cifrati senza la chiave.

use crate::database::manager::{is_plaintext_sqlite, open_pool, DatabaseManager, DB_FILE};
use crate::keystore::{self, DataKeys};
use crate::secure_file;
use crate::state::AppState;
use log::{error, info, warn};
use serde::Serialize;
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, Connection, Row};
use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// Estensioni dei file delle sedute da cifrare.
const PROTECTED_EXTENSIONS: &[&str] = &["mp4", "m4a", "wav", "mp3", "flac", "ogg", "opus", "json"];

static SWEEP_RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtectionStatus {
    /// Esiste la chiave dati (la cifratura è attiva).
    pub enabled: bool,
    /// Il database è ancora in chiaro (conversione da completare).
    pub database_plain: bool,
    /// Manca la copia della chiave protetta dalla risposta segreta (reimpostazione password non disponibile).
    pub needs_answer: bool,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProtectionProgress {
    pub done: usize,
    pub total: usize,
}

fn app_dir<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|_| "Impossibile trovare la cartella dei dati dell'app.".to_string())
}

/// Cancella un file sovrascrivendolo prima (meglio che niente; su SSD non dà garanzie assolute).
pub fn secure_delete(path: &Path) {
    if let Ok(meta) = fs::metadata(path) {
        if let Ok(mut f) = fs::OpenOptions::new().write(true).open(path) {
            let zeros = vec![0u8; 64 * 1024];
            let mut left = meta.len();
            let _ = f.seek(SeekFrom::Start(0));
            while left > 0 {
                let n = left.min(zeros.len() as u64) as usize;
                if f.write_all(&zeros[..n]).is_err() {
                    break;
                }
                left -= n as u64;
            }
            let _ = f.sync_all();
        }
    }
    let _ = fs::remove_file(path);
}

fn sqlite_quote(path: &Path) -> String {
    path.to_string_lossy().replace('\'', "''")
}

async fn count_rows(conn: &mut sqlx::SqliteConnection, table: &str) -> i64 {
    sqlx::query(&format!("SELECT count(*) FROM {table}"))
        .fetch_one(conn)
        .await
        .map(|r| r.get::<i64, _>(0))
        .unwrap_or(-1)
}

/// Converte il file del database in chiaro in uno cifrato (stessa posizione). Il vecchio file viene
/// tolto solo dopo aver verificato che il nuovo contenga le stesse tabelle e gli stessi dati.
/// In caso di errore il database in chiaro resta com'era. Nessuna connessione deve essere aperta.
pub(crate) async fn convert_database_file(db_path: &Path, key: &str) -> Result<(), String> {
    let tmp = db_path.with_extension("sqlite.encrypting");
    let backup = db_path.with_extension("sqlite.plain-bak");
    let _ = fs::remove_file(&tmp);

    let export = async {
        // create_if_missing: il file attaccato eredita i permessi di apertura e deve poter essere creato
        let mut conn = SqliteConnectOptions::new()
            .filename(db_path)
            .create_if_missing(true)
            .connect()
            .await
            .map_err(|e| format!("Impossibile aprire il database: {e}"))?;
        let version: i64 = sqlx::query("PRAGMA user_version")
            .fetch_one(&mut conn)
            .await
            .map(|r| r.get(0))
            .unwrap_or(0);
        sqlx::query(&format!("ATTACH DATABASE '{}' AS enc KEY {}", sqlite_quote(&tmp), key))
            .execute(&mut conn)
            .await
            .map_err(|e| format!("Impossibile creare il database cifrato: {e}"))?;
        sqlx::query("SELECT sqlcipher_export('enc')")
            .execute(&mut conn)
            .await
            .map_err(|e| format!("Conversione del database non riuscita: {e}"))?;
        sqlx::query(&format!("PRAGMA enc.user_version = {version}"))
            .execute(&mut conn)
            .await
            .map_err(|e| format!("Conversione del database non riuscita: {e}"))?;
        sqlx::query("DETACH DATABASE enc")
            .execute(&mut conn)
            .await
            .map_err(|e| format!("Conversione del database non riuscita: {e}"))?;
        conn.close().await.map_err(|e| e.to_string())?;
        Ok::<(), String>(())
    }
    .await;

    let verified = match export {
        Ok(()) => verify_conversion(db_path, &tmp, key).await,
        Err(e) => Err(e),
    };
    if let Err(e) = verified {
        error!("Conversione del database annullata: {e}");
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }

    // scambio: vecchio → backup, nuovo → database; i file WAL/SHM del vecchio non servono più
    let swap = (|| -> std::io::Result<()> {
        fs::rename(db_path, &backup)?;
        for ext in ["sqlite-wal", "sqlite-shm"] {
            let _ = fs::remove_file(db_path.with_extension(ext));
        }
        fs::rename(&tmp, db_path)
    })();
    if let Err(e) = swap {
        error!("Scambio del database non riuscito: {e}");
        if backup.exists() && !db_path.exists() {
            let _ = fs::rename(&backup, db_path);
        }
        return Err("Non è stato possibile sostituire il database. I tuoi dati non sono stati toccati.".to_string());
    }
    secure_delete(&backup);
    Ok(())
}

/// Converte il database in uso e aggancia quello cifrato (o, se la conversione fallisce, riapre quello in chiaro).
async fn convert_database(app: &AppHandle<impl Runtime>, keys: &DataKeys) -> Result<(), String> {
    let dir = app_dir(app)?;
    let db_path = dir.join(DB_FILE);
    let state = app.state::<AppState>();
    let manager: &DatabaseManager = &state.db_manager;
    let key = keys.db_key_pragma();

    // porta tutto nel file principale e libera le connessioni
    if manager.is_attached() {
        let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)").execute(manager.pool()).await;
        manager.pool().close().await;
    }

    match convert_database_file(&db_path, key.as_str()).await {
        Ok(()) => {
            let pool = open_pool(&db_path, Some(key.as_str()))
                .await
                .map_err(|e| format!("Impossibile aprire il database cifrato: {e}"))?;
            manager.attach(pool);
            info!("Database convertito in formato cifrato");
            Ok(())
        }
        Err(e) => {
            if let Ok(pool) = open_pool(&db_path, None).await {
                manager.attach(pool);
            }
            Err(e)
        }
    }
}

async fn verify_conversion(plain: &Path, enc: &Path, key: &str) -> Result<(), String> {
    let mut a = SqliteConnectOptions::new()
        .filename(plain)
        .create_if_missing(false)
        .connect()
        .await
        .map_err(|e| e.to_string())?;
    let mut b = SqliteConnectOptions::new()
        .filename(enc)
        .create_if_missing(false)
        .pragma("key", key.to_string())
        .connect()
        .await
        .map_err(|e| format!("Il database cifrato non si apre: {e}"))?;
    let tables: Vec<String> = sqlx::query("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
        .fetch_all(&mut a)
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|r| r.get::<String, _>(0))
        .collect();
    for t in &tables {
        let quoted = format!("\"{}\"", t.replace('"', "\"\""));
        let (ca, cb) = (count_rows(&mut a, &quoted).await, count_rows(&mut b, &quoted).await);
        if ca < 0 || ca != cb {
            return Err(format!("Verifica non riuscita sulla tabella {t}."));
        }
    }
    let _ = a.close().await;
    let _ = b.close().await;
    Ok(())
}

/// Cifra i file delle sedute rimasti in chiaro. In background, ripetibile, con avanzamento.
pub fn spawn_file_sweep<R: Runtime>(app: AppHandle<R>) {
    if SWEEP_RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let result = sweep_files(&app).await;
        SWEEP_RUNNING.store(false, Ordering::Release);
        if let Err(e) = result {
            warn!("Cifratura dei file delle sedute interrotta: {e}");
        }
    });
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            // la cartella dei checkpoint di una registrazione interrotta contiene altri pezzi audio
            if name == ".checkpoints" {
                collect_files(&p, out);
            }
        } else if !name.starts_with('.') {
            let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if PROTECTED_EXTENSIONS.contains(&ext.as_str()) {
                out.push(p);
            }
        }
    }
}

async fn sweep_files<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    if !secure_file::encryption_active() {
        return Ok(());
    }
    let state = app.state::<AppState>();
    let rows = sqlx::query("SELECT folder_path FROM meetings WHERE folder_path IS NOT NULL AND folder_path != ''")
        .fetch_all(state.db_manager.pool())
        .await
        .map_err(|e| e.to_string())?;
    let folders: Vec<PathBuf> = rows.into_iter().map(|r| PathBuf::from(r.get::<String, _>(0))).collect();

    let app2 = app.clone();
    tokio::task::spawn_blocking(move || {
        let mut files = Vec::new();
        for f in &folders {
            collect_files(f, &mut files);
        }
        let todo: Vec<&PathBuf> = files.iter().filter(|p| !secure_file::is_encrypted(p)).collect();
        let total = todo.len();
        if total == 0 {
            return;
        }
        info!("Cifratura di {total} file delle sedute");
        for (i, p) in todo.iter().enumerate() {
            if let Err(e) = secure_file::encrypt_file_in_place(p) {
                warn!("File non cifrato ({}): {e}", p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default());
            }
            let _ = app2.emit("data-protection-progress", ProtectionProgress { done: i + 1, total });
        }
        info!("Cifratura dei file delle sedute completata");
    })
    .await
    .map_err(|_| "Errore interno durante la cifratura dei file.".to_string())
}

/// Dopo lo sblocco: apre il database (convertendolo se era ancora in chiaro) e avvia la cifratura dei file.
pub async fn finish_unlock<R: Runtime>(app: &AppHandle<R>, keys: &DataKeys) -> Result<(), String> {
    let dir = app_dir(app)?;
    let db_path = dir.join(DB_FILE);
    let state = app.state::<AppState>();

    if db_path.exists() && fs::metadata(&db_path).map(|m| m.len() > 0).unwrap_or(false) {
        if is_plaintext_sqlite(&db_path) {
            convert_database(app, keys).await?;
        } else if !state.db_manager.is_attached() {
            let key = keys.db_key_pragma();
            let pool = open_pool(&db_path, Some(key.as_str()))
                .await
                .map_err(|_| "Impossibile aprire il database: la chiave non corrisponde o il file è danneggiato.".to_string())?;
            state.db_manager.attach(pool);
        }
    }
    spawn_file_sweep(app.clone());
    Ok(())
}

#[tauri::command]
pub async fn data_protection_status<R: Runtime>(app: AppHandle<R>) -> Result<ProtectionStatus, String> {
    let dir = app_dir(&app)?;
    let kf = keystore::read_keyfile(&dir).map_err(|_| "Il file delle chiavi non è valido.".to_string())?;
    let db_path = dir.join(DB_FILE);
    Ok(ProtectionStatus {
        enabled: kf.is_some(),
        database_plain: db_path.exists() && is_plaintext_sqlite(&db_path),
        needs_answer: kf.as_ref().map(|k| !keystore::has_answer(k)).unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secure_delete_removes_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.bin");
        fs::write(&p, vec![9u8; 200_000]).unwrap();
        secure_delete(&p);
        assert!(!p.exists());
        secure_delete(&p); // file già assente: nessun errore
    }

    #[test]
    fn collects_only_session_files() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        for n in ["audio.mp4", "transcripts.json", "metadata.json", "note.txt", ".hidden.json", "x.MP3"] {
            fs::write(d.join(n), b"x").unwrap();
        }
        fs::create_dir(d.join(".checkpoints")).unwrap();
        fs::write(d.join(".checkpoints").join("audio_chunk_000.mp4"), b"x").unwrap();
        fs::create_dir(d.join("altro")).unwrap();
        fs::write(d.join("altro").join("a.mp4"), b"x").unwrap();
        let mut out = Vec::new();
        collect_files(d, &mut out);
        let mut names: Vec<String> = out.iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
        names.sort();
        assert_eq!(names, vec!["audio.mp4", "audio_chunk_000.mp4", "metadata.json", "transcripts.json", "x.MP3"]);
    }

    #[tokio::test]
    async fn converts_plain_database_to_encrypted_and_keeps_data() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("meeting_minutes.sqlite");
        let pool = open_pool(&db, None).await.unwrap();
        sqlx::query("INSERT INTO meetings (id, title, created_at, updated_at) VALUES ('m1', 'Appuntamento segreto-clinico', 'x', 'x')")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)").execute(&pool).await.unwrap();
        pool.close().await;
        assert!(is_plaintext_sqlite(&db));

        let keys = DataKeys::generate();
        let key = keys.db_key_pragma();
        convert_database_file(&db, key.as_str()).await.unwrap();

        assert!(!is_plaintext_sqlite(&db), "il database è ancora in chiaro");
        let bytes = fs::read(&db).unwrap();
        assert!(!bytes.windows(14).any(|w| w == b"segreto-clinic"));
        assert!(!db.with_extension("sqlite.plain-bak").exists());
        assert!(!db.with_extension("sqlite.encrypting").exists());

        // si riapre con la chiave e i dati ci sono (le migrazioni già applicate non si ripetono)
        let pool = open_pool(&db, Some(key.as_str())).await.unwrap();
        let row = sqlx::query("SELECT title FROM meetings WHERE id = 'm1'").fetch_one(&pool).await.unwrap();
        assert_eq!(row.get::<String, _>(0), "Appuntamento segreto-clinico");
        pool.close().await;

        // con un'altra chiave non si apre
        let other = DataKeys::generate().db_key_pragma();
        assert!(open_pool(&db, Some(other.as_str())).await.is_err());
    }

    #[tokio::test]
    async fn failed_conversion_leaves_plain_database_intact() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("meeting_minutes.sqlite");
        let pool = open_pool(&db, None).await.unwrap();
        pool.close().await;
        // chiave non valida: l'attach fallisce, il database in chiaro deve restare com'è
        assert!(convert_database_file(&db, "not-a-valid-key-literal").await.is_err());
        assert!(is_plaintext_sqlite(&db));
        assert!(!db.with_extension("sqlite.encrypting").exists());
        let pool = open_pool(&db, None).await.unwrap();
        pool.close().await;
    }

    #[test]
    fn quoting_handles_apostrophes() {
        assert_eq!(sqlite_quote(Path::new("/a/it's/db")), "/a/it''s/db");
    }
}
