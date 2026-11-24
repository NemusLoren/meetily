//! Chiavi di cifratura dei dati (database e file).
//!
//! Schema:
//! - Una **chiave dati** casuale da 64 byte (32 per il database SQLCipher, 32 per i file) viene
//!   generata una sola volta e non cambia mai: così cambiare password non obbliga a ricifrare tutto.
//! - La chiave dati sta su disco (`data-key.json`) solo **avvolta**: una copia protetta da una chiave
//!   derivata dalla password master (Argon2id) e una copia protetta dalla risposta segreta (serve alla
//!   reimpostazione della password). Nessuna delle due copie contiene la chiave in chiaro.
//! - Dopo lo sblocco la chiave dati vive solo in memoria (azzerata alla chiusura).
//!
//! Se si perdono sia la password sia la risposta segreta i dati non sono recuperabili: è voluto.
//! La risposta segreta è più debole di una password: chi la indovina può sbloccare i dati.

use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use zeroize::{Zeroize, Zeroizing};

pub const KEYFILE_NAME: &str = "data-key.json";
const KEY_LEN: usize = 64;
const KEYFILE_VERSION: u8 = 1;

#[derive(Debug, PartialEq, Eq)]
pub enum KeyError {
    /// Password o risposta non corretta (o file alterato).
    Wrong,
    /// File delle chiavi non valido.
    Invalid,
}

/// Chiavi in chiaro (solo in memoria). Si azzerano quando l'ultima copia viene rilasciata.
pub struct DataKeys {
    bytes: Zeroizing<[u8; KEY_LEN]>,
}

impl DataKeys {
    pub fn generate() -> Self {
        let mut bytes = Zeroizing::new([0u8; KEY_LEN]);
        OsRng.fill_bytes(bytes.as_mut());
        Self { bytes }
    }

    fn from_slice(raw: &[u8]) -> Result<Self, KeyError> {
        if raw.len() != KEY_LEN {
            return Err(KeyError::Invalid);
        }
        let mut bytes = Zeroizing::new([0u8; KEY_LEN]);
        bytes.copy_from_slice(raw);
        Ok(Self { bytes })
    }

    /// Valore per `PRAGMA key` di SQLCipher: chiave grezza esadecimale tra virgolette doppie.
    pub fn db_key_pragma(&self) -> Zeroizing<String> {
        let mut s = String::with_capacity(2 * 32 + 6);
        s.push_str("\"x'");
        for b in &self.bytes[..32] {
            s.push_str(&format!("{b:02x}"));
        }
        s.push_str("'\"");
        Zeroizing::new(s)
    }

    /// Chiave per la cifratura dei file (registrazioni e file di supporto).
    pub fn file_key(&self) -> Zeroizing<[u8; 32]> {
        let mut k = Zeroizing::new([0u8; 32]);
        k.copy_from_slice(&self.bytes[32..]);
        k
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Wrapped {
    salt: String,
    nonce: String,
    ct: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyFile {
    version: u8,
    m_kib: u32,
    t: u32,
    p: u32,
    password: Wrapped,
    /// Assente per chi aveva già una password prima della cifratura: si aggiunge confermando la risposta.
    answer: Option<Wrapped>,
}

fn params(kf_m: u32, kf_t: u32, kf_p: u32) -> Result<Params, KeyError> {
    // limiti: un file alterato non deve poter chiedere quantità assurde di memoria o tempo
    if kf_m > 512 * 1024 || kf_t == 0 || kf_t > 10 || kf_p == 0 || kf_p > 8 {
        return Err(KeyError::Invalid);
    }
    Params::new(kf_m, kf_t, kf_p, Some(32)).map_err(|_| KeyError::Invalid)
}

fn kek(secret: &str, salt: &[u8], p: &Params) -> Result<Zeroizing<[u8; 32]>, KeyError> {
    let mut out = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, p.clone())
        .hash_password_into(secret.as_bytes(), salt, out.as_mut())
        .map_err(|_| KeyError::Invalid)?;
    Ok(out)
}

fn aad(purpose: &str) -> Vec<u8> {
    format!("TS-DATAKEY-{KEYFILE_VERSION}|{purpose}").into_bytes()
}

fn wrap(keys: &DataKeys, secret: &str, purpose: &str, p: &Params) -> Result<Wrapped, KeyError> {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut salt);
    OsRng.fill_bytes(&mut nonce);
    let key = kek(secret, &salt, p)?;
    let cipher = XChaCha20Poly1305::new(key.as_ref().into());
    let ct = cipher
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: keys.bytes.as_ref(), aad: &aad(purpose) })
        .map_err(|_| KeyError::Invalid)?;
    Ok(Wrapped { salt: B64.encode(salt), nonce: B64.encode(nonce), ct: B64.encode(ct) })
}

fn unwrap(w: &Wrapped, secret: &str, purpose: &str, p: &Params) -> Result<DataKeys, KeyError> {
    let salt = B64.decode(&w.salt).map_err(|_| KeyError::Invalid)?;
    let nonce = B64.decode(&w.nonce).map_err(|_| KeyError::Invalid)?;
    let ct = B64.decode(&w.ct).map_err(|_| KeyError::Invalid)?;
    if nonce.len() != 24 {
        return Err(KeyError::Invalid);
    }
    let key = kek(secret, &salt, p)?;
    let cipher = XChaCha20Poly1305::new(key.as_ref().into());
    let mut plain = cipher
        .decrypt(XNonce::from_slice(&nonce), Payload { msg: &ct, aad: &aad(purpose) })
        .map_err(|_| KeyError::Wrong)?;
    let keys = DataKeys::from_slice(&plain);
    plain.zeroize();
    keys
}

fn default_params() -> (u32, u32, u32) {
    // nei test parametri leggeri; in produzione 64 MiB e 3 passate (come i backup)
    if cfg!(test) { (1024, 1, 1) } else { (64 * 1024, 3, 1) }
}

/// Crea il file delle chiavi: `answer` è la risposta segreta già normalizzata.
pub fn create_keyfile(keys: &DataKeys, password: &str, answer: Option<&str>) -> Result<KeyFile, KeyError> {
    let (m, t, p) = default_params();
    let prm = params(m, t, p)?;
    Ok(KeyFile {
        version: KEYFILE_VERSION,
        m_kib: m,
        t,
        p,
        password: wrap(keys, password, "password", &prm)?,
        answer: answer.map(|a| wrap(keys, a, "answer", &prm)).transpose()?,
    })
}

pub fn unlock_with_password(kf: &KeyFile, password: &str) -> Result<DataKeys, KeyError> {
    if kf.version != KEYFILE_VERSION {
        return Err(KeyError::Invalid);
    }
    unwrap(&kf.password, password, "password", &params(kf.m_kib, kf.t, kf.p)?)
}

pub fn unlock_with_answer(kf: &KeyFile, answer: &str) -> Result<DataKeys, KeyError> {
    if kf.version != KEYFILE_VERSION {
        return Err(KeyError::Invalid);
    }
    let wrapped = kf.answer.as_ref().ok_or(KeyError::Invalid)?;
    unwrap(wrapped, answer, "answer", &params(kf.m_kib, kf.t, kf.p)?)
}

/// `true` se la reimpostazione con la risposta segreta è disponibile.
pub fn has_answer(kf: &KeyFile) -> bool {
    kf.answer.is_some()
}

/// Aggiunge (o sostituisce) la copia protetta dalla risposta segreta (già normalizzata).
pub fn set_answer(kf: &KeyFile, keys: &DataKeys, answer: &str) -> Result<KeyFile, KeyError> {
    let prm = params(kf.m_kib, kf.t, kf.p)?;
    let mut next = kf.clone();
    next.answer = Some(wrap(keys, answer, "answer", &prm)?);
    Ok(next)
}

/// Cambia la password (dopo reimpostazione o cambio): la chiave dati resta la stessa.
pub fn rewrap_password(kf: &KeyFile, keys: &DataKeys, new_password: &str) -> Result<KeyFile, KeyError> {
    let prm = params(kf.m_kib, kf.t, kf.p)?;
    let mut next = kf.clone();
    next.password = wrap(keys, new_password, "password", &prm)?;
    Ok(next)
}

pub fn keyfile_path(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join(KEYFILE_NAME)
}

pub fn read_keyfile(app_data_dir: &Path) -> Result<Option<KeyFile>, KeyError> {
    match std::fs::read_to_string(keyfile_path(app_data_dir)) {
        Ok(text) => serde_json::from_str(&text).map(Some).map_err(|_| KeyError::Invalid),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(KeyError::Invalid),
    }
}

/// Scrittura atomica (file temporaneo + rinomina) con permessi riservati al proprietario.
pub fn write_keyfile(app_data_dir: &Path, kf: &KeyFile) -> Result<(), KeyError> {
    std::fs::create_dir_all(app_data_dir).map_err(|_| KeyError::Invalid)?;
    let path = keyfile_path(app_data_dir);
    let tmp = path.with_extension("json.tmp");
    let json = serde_json::to_string_pretty(kf).map_err(|_| KeyError::Invalid)?;
    std::fs::write(&tmp, json).map_err(|_| KeyError::Invalid)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, &path).map_err(|_| KeyError::Invalid)
}

// --- Chiavi della sessione corrente (solo memoria) ---

static SESSION_KEYS: RwLock<Option<Arc<DataKeys>>> = RwLock::new(None);

/// Rende disponibili le chiavi al resto dell'app dopo lo sblocco.
pub fn install(keys: DataKeys) -> Arc<DataKeys> {
    let arc = Arc::new(keys);
    *SESSION_KEYS.write().unwrap_or_else(|e| e.into_inner()) = Some(arc.clone());
    arc
}

/// Dimentica le chiavi della sessione (non serve in uso normale: l'app le tiene fino alla chiusura).
pub fn clear() {
    *SESSION_KEYS.write().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn current() -> Option<Arc<DataKeys>> {
    SESSION_KEYS.read().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn is_unlocked() -> bool {
    current().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_and_answer_unlock_the_same_keys() {
        let keys = DataKeys::generate();
        let kf = create_keyfile(&keys, "password lunga", Some("roma termini")).unwrap();
        let a = unlock_with_password(&kf, "password lunga").unwrap();
        let b = unlock_with_answer(&kf, "roma termini").unwrap();
        assert_eq!(a.bytes.as_ref(), keys.bytes.as_ref());
        assert_eq!(b.bytes.as_ref(), keys.bytes.as_ref());
    }

    #[test]
    fn wrong_secret_is_rejected() {
        let keys = DataKeys::generate();
        let kf = create_keyfile(&keys, "password lunga", Some("roma termini")).unwrap();
        assert_eq!(unlock_with_password(&kf, "altra password").err(), Some(KeyError::Wrong));
        assert_eq!(unlock_with_answer(&kf, "milano").err(), Some(KeyError::Wrong));
        // la password non apre la copia della risposta e viceversa
        assert_eq!(unlock_with_password(&kf, "roma termini").err(), Some(KeyError::Wrong));
    }

    #[test]
    fn rewrap_changes_password_but_not_keys() {
        let keys = DataKeys::generate();
        let kf = create_keyfile(&keys, "vecchia password", Some("risposta")).unwrap();
        let kf2 = rewrap_password(&kf, &keys, "nuova password").unwrap();
        assert!(unlock_with_password(&kf2, "vecchia password").is_err());
        let k = unlock_with_password(&kf2, "nuova password").unwrap();
        assert_eq!(k.bytes.as_ref(), keys.bytes.as_ref());
        assert!(unlock_with_answer(&kf2, "risposta").is_ok());
    }

    #[test]
    fn keyfile_holds_no_plain_key_and_resists_tampering() {
        let keys = DataKeys::generate();
        let kf = create_keyfile(&keys, "password lunga", Some("risposta")).unwrap();
        let json = serde_json::to_string(&kf).unwrap();
        let hex = keys.db_key_pragma();
        assert!(!json.contains(&hex[3..hex.len() - 2]));
        let mut bad = kf.clone();
        bad.password.ct = B64.encode(b"alterato-alterato-alterato-alterato-alterato-alterato-alterato");
        assert!(unlock_with_password(&bad, "password lunga").is_err());
        let mut huge = kf.clone();
        huge.m_kib = u32::MAX;
        assert_eq!(unlock_with_password(&huge, "password lunga").err(), Some(KeyError::Invalid));
    }

    #[test]
    fn keyfile_roundtrip_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        assert!(read_keyfile(dir.path()).unwrap().is_none());
        let keys = DataKeys::generate();
        let kf = create_keyfile(&keys, "password lunga", Some("risposta")).unwrap();
        write_keyfile(dir.path(), &kf).unwrap();
        let back = read_keyfile(dir.path()).unwrap().unwrap();
        assert!(unlock_with_password(&back, "password lunga").is_ok());
    }

    #[test]
    fn answer_can_be_added_later() {
        let keys = DataKeys::generate();
        let kf = create_keyfile(&keys, "password lunga", None).unwrap();
        assert!(!has_answer(&kf));
        assert_eq!(unlock_with_answer(&kf, "x").err(), Some(KeyError::Invalid));
        let kf = set_answer(&kf, &keys, "roma").unwrap();
        assert!(has_answer(&kf));
        assert!(unlock_with_answer(&kf, "roma").is_ok());
        assert!(unlock_with_password(&kf, "password lunga").is_ok());
    }

    #[test]
    fn db_pragma_format() {
        let keys = DataKeys::generate();
        let p = keys.db_key_pragma();
        assert!(p.starts_with("\"x'") && p.ends_with("'\""));
        assert_eq!(p.len(), 3 + 64 + 2);
    }
}
