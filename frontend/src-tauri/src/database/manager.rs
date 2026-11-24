use crate::keystore;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Result, Sqlite, SqlitePool, Transaction};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::Arc;
use tauri::Manager;
use zeroize::Zeroizing;

pub const DB_FILE: &str = "meeting_minutes.sqlite";
const SQLITE_HEADER: &[u8; 16] = b"SQLite format 3\0";
/// Errore restituito quando il database è cifrato e l'app non è ancora stata sbloccata.
pub const DB_LOCKED: &str = "DB_LOCKED";

/// `true` se il file è un database SQLite in chiaro (un database cifrato non ha questa intestazione).
pub fn is_plaintext_sqlite(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 16];
    fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .map(|_| &head == SQLITE_HEADER)
        .unwrap_or(false)
}

/// Apre (e crea se manca) il pool; con `key` il database è cifrato con SQLCipher.
pub async fn open_pool(path: &Path, key: Option<&str>) -> Result<SqlitePool> {
    let mut opts = SqliteConnectOptions::new().filename(path).create_if_missing(true);
    if let Some(k) = key {
        opts = opts.pragma("key", k.to_string());
    }
    let pool = SqlitePoolOptions::new().connect_with(opts).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

/// Chiave con cui aprire il database in questo momento: `None` = file in chiaro (prima della
/// protezione dei dati), `Some` = cifrato. Errore `DB_LOCKED` se serve la chiave e non è sbloccato.
pub fn key_for(app_data_dir: &Path, db_path: &Path) -> Result<Option<Zeroizing<String>>> {
    let encrypted_on_disk = db_path.exists()
        && fs::metadata(db_path).map(|m| m.len() > 0).unwrap_or(false)
        && !is_plaintext_sqlite(db_path);
    let must_encrypt = encrypted_on_disk
        || (!db_path.exists() && keystore::keyfile_path(app_data_dir).exists());
    if !must_encrypt {
        return Ok(None);
    }
    match keystore::current() {
        Some(keys) => Ok(Some(keys.db_key_pragma())),
        None => Err(sqlx::Error::Configuration(DB_LOCKED.into())),
    }
}

/// Gestore del database. All'avvio può essere un "guscio" bloccato: finché il database non viene
/// agganciato (`attach`) le interrogazioni falliscono con un errore normale, senza panico.
#[derive(Clone)]
pub struct DatabaseManager {
    slot: Arc<AtomicPtr<SqlitePool>>,
    placeholder: Arc<SqlitePool>,
}

impl DatabaseManager {
    /// Guscio senza database (app bloccata o primo avvio).
    pub fn shell() -> Result<Self> {
        let placeholder = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_lazy("sqlite::memory:")?;
        Ok(Self {
            slot: Arc::new(AtomicPtr::new(std::ptr::null_mut())),
            placeholder: Arc::new(placeholder),
        })
    }

    /// Aggancia il pool aperto. Il pool precedente (se c'è) viene lasciato dov'è: chi lo usava ancora
    /// riceve errori normali. Si aggancia al massimo un paio di volte per esecuzione.
    pub fn attach(&self, pool: SqlitePool) {
        let ptr = Box::into_raw(Box::new(pool));
        self.slot.store(ptr, Ordering::Release);
    }

    pub fn is_attached(&self) -> bool {
        !self.slot.load(Ordering::Acquire).is_null()
    }

    /// Sposta il pool di un altro gestore in questo (che resta quello registrato nello stato dell'app).
    pub fn attach_from(&self, other: &DatabaseManager) {
        self.attach(other.pool().clone());
    }

    fn with_pool(pool: SqlitePool) -> Result<Self> {
        let m = Self::shell()?;
        m.attach(pool);
        Ok(m)
    }

    pub async fn new(tauri_db_path: &str, backend_db_path: &str, key: Option<&str>) -> Result<Self> {
        if let Some(parent_dir) = Path::new(tauri_db_path).parent() {
            if !parent_dir.exists() {
                fs::create_dir_all(parent_dir).map_err(|e| sqlx::Error::Io(e))?;
            }
        }

        if !Path::new(tauri_db_path).exists() && Path::new(backend_db_path).exists() {
            log::info!("Copying database from {} to {}", backend_db_path, tauri_db_path);
            fs::copy(backend_db_path, tauri_db_path).map_err(|e| sqlx::Error::Io(e))?;
        } else if !Path::new(tauri_db_path).exists() {
            log::info!("Creating database at {}", tauri_db_path);
        }

        let pool = open_pool(Path::new(tauri_db_path), key).await?;
        Self::with_pool(pool)
    }

    // NOTE: So for the first time users they needs to start the application
    // after they can just delete the existing .sqlite file and then copy the existing .db file to
    // the current app dir, So the system detects legacy db and copy it and starts with that data
    // (Newly created .sqlite with the copied content from .db)
    pub async fn new_from_app_handle(app_handle: &tauri::AppHandle) -> Result<Self> {
        // Resolve the app's data directory
        let app_data_dir = app_handle
            .path()
            .app_data_dir()
            .expect("failed to get app data dir");
        if !app_data_dir.exists() {
            fs::create_dir_all(&app_data_dir).map_err(|e| sqlx::Error::Io(e))?;
        }

        // Define database paths
        let tauri_db_path = app_data_dir
            .join(DB_FILE)
            .to_string_lossy()
            .to_string();
        // Legacy backend DB path (for auto-migration if exists)
        let backend_db_path = app_data_dir
            .join("meeting_minutes.db")
            .to_string_lossy()
            .to_string();

        // WAL file paths for defensive cleanup
        let wal_path = app_data_dir.join("meeting_minutes.sqlite-wal");
        let shm_path = app_data_dir.join("meeting_minutes.sqlite-shm");

        log::info!("Tauri DB path: {}", tauri_db_path);
        log::info!("Legacy backend DB path: {}", backend_db_path);

        let key = key_for(&app_data_dir, Path::new(&tauri_db_path))?;
        let key_ref = key.as_deref().map(|k| k.as_str());

        // Try to open database with defensive WAL handling
        match Self::new(&tauri_db_path, &backend_db_path, key_ref).await {
            Ok(db_manager) => {
                log::info!("Database opened successfully");
                Ok(db_manager)
            }
            Err(e) => {
                // Check if error is due to corrupted WAL file
                let error_msg = e.to_string();
                if error_msg.contains("malformed") || error_msg.contains("corrupt") {
                    log::warn!("Database appears corrupted, likely due to orphaned WAL file. Attempting recovery...");
                    log::warn!("Error details: {}", error_msg);

                    // Delete potentially corrupted WAL/SHM files
                    if wal_path.exists() {
                        match fs::remove_file(&wal_path) {
                            Ok(_) => log::info!("Removed orphaned WAL file: {:?}", wal_path),
                            Err(e) => log::warn!("Failed to remove WAL file: {}", e),
                        }
                    }
                    if shm_path.exists() {
                        match fs::remove_file(&shm_path) {
                            Ok(_) => log::info!("Removed orphaned SHM file: {:?}", shm_path),
                            Err(e) => log::warn!("Failed to remove SHM file: {}", e),
                        }
                    }

                    // Retry connection without WAL files
                    log::info!("Retrying database connection after WAL cleanup...");
                    match Self::new(&tauri_db_path, &backend_db_path, key_ref).await {
                        Ok(db_manager) => {
                            log::info!("Database opened successfully after WAL recovery");
                            Ok(db_manager)
                        }
                        Err(retry_err) => {
                            log::error!("Database connection failed even after WAL cleanup: {}", retry_err);
                            Err(retry_err)
                        }
                    }
                } else {
                    // Not a WAL-related error, propagate original error
                    log::error!("Database connection failed: {}", error_msg);
                    Err(e)
                }
            }
        }
    }

    /// Check if this is the first launch (sqlite database doesn't exist yet)
    pub async fn is_first_launch(app_handle: &tauri::AppHandle) -> Result<bool> {
        let app_data_dir = app_handle
            .path()
            .app_data_dir()
            .expect("failed to get app data dir");

        let tauri_db_path = app_data_dir.join("meeting_minutes.sqlite");

        Ok(!tauri_db_path.exists())
    }

    /// Import a legacy database from the specified path and initialize
    pub async fn import_legacy_database(
        app_handle: &tauri::AppHandle,
        legacy_db_path: &str,
    ) -> Result<Self> {
        let app_data_dir = app_handle
            .path()
            .app_data_dir()
            .expect("failed to get app data dir");

        if !app_data_dir.exists() {
            fs::create_dir_all(&app_data_dir).map_err(|e| sqlx::Error::Io(e))?;
        }

        // Copy legacy database to app data directory as meeting_minutes.db
        let target_legacy_path = app_data_dir.join("meeting_minutes.db");
        log::info!(
            "Copying legacy database from {} to {}",
            legacy_db_path,
            target_legacy_path.display()
        );

        fs::copy(legacy_db_path, &target_legacy_path).map_err(|e| sqlx::Error::Io(e))?;

        // Now use the standard initialization which will detect and migrate the legacy db
        Self::new_from_app_handle(app_handle).await
    }

    pub fn pool(&self) -> &SqlitePool {
        let ptr = self.slot.load(Ordering::Acquire);
        if ptr.is_null() {
            &self.placeholder
        } else {
            // SAFETY: il puntatore viene creato da `Box::into_raw` in `attach` e non viene mai liberato
            // (volutamente), quindi resta valido per tutta la vita del processo.
            unsafe { &*ptr }
        }
    }

    pub async fn with_transaction<T, F, Fut>(&self, f: F) -> Result<T>
    where
        F: FnOnce(&mut Transaction<'_, Sqlite>) -> Fut,
        Fut: std::future::Future<Output = Result<T>>,
    {
        let mut tx = self.pool().begin().await?;
        let result = f(&mut tx).await;

        match result {
            Ok(val) => {
                tx.commit().await?;
                Ok(val)
            }
            Err(err) => {
                tx.rollback().await?;
                Err(err)
            }
        }
    }

    /// Cleanup database connection and checkpoint WAL
    /// This should be called on application shutdown to ensure:
    /// - All WAL changes are written to the main database file
    /// - The .wal and .shm files are deleted
    /// - Connection pool is gracefully closed
    pub async fn cleanup(&self) -> Result<()> {
        log::info!("Starting database cleanup...");

        // Force checkpoint of WAL to main database file and remove WAL file
        // TRUNCATE mode: checkpoints all pages AND deletes the WAL file
        match sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(self.pool())
            .await
        {
            Ok(_) => log::info!("WAL checkpoint completed successfully"),
            Err(e) => log::warn!("WAL checkpoint failed (non-fatal): {}", e),
        }

        // Close the connection pool gracefully
        self.pool().close().await;
        log::info!("Database connection pool closed");

        Ok(())
    }
}
