//! File cifrati sul disco (registrazioni audio e file di supporto delle sedute).
//!
//! Un file cifrato mantiene il **suo nome** (`audio.mp4`, `transcripts.json`...): lo si riconosce dalla
//! firma `TSFILE01` all'inizio. Chi deve leggerlo passa da qui e riceve il contenuto in chiaro (o,
//! per i programmi esterni come FFmpeg, un file temporaneo cancellato subito dopo l'uso).
//!
//! Formato: `"TSFILE01" | blocco (u32 BE) | nonce (19 byte) | blocchi XChaCha20-Poly1305 (STREAM)`.
//! L'intestazione è autenticata: un file troncato, riordinato o alterato viene rifiutato.
//!
//! Finché la cifratura non è attiva (utente non ancora migrato) i file restano in chiaro come prima.

use crate::keystore;
use chacha20poly1305::aead::stream::{DecryptorBE32, EncryptorBE32};
use chacha20poly1305::aead::{KeyInit, Payload};
use chacha20poly1305::XChaCha20Poly1305;
use rand::rngs::OsRng;
use rand::RngCore;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

pub const MAGIC: &[u8; 8] = b"TSFILE01";
const NONCE_LEN: usize = 19;
const TAG_LEN: usize = 16;
const CHUNK: u32 = 1024 * 1024;
const HEADER_LEN: usize = 8 + 4 + NONCE_LEN;

fn bad(msg: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

fn cipher(key: &[u8; 32]) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(key.into())
}

fn header(chunk: u32, nonce: &[u8; NONCE_LEN]) -> [u8; HEADER_LEN] {
    let mut h = [0u8; HEADER_LEN];
    h[..8].copy_from_slice(MAGIC);
    h[8..12].copy_from_slice(&chunk.to_be_bytes());
    h[12..].copy_from_slice(nonce);
    h
}

/// Scrive in modo cifrato tutto ciò che riceve.
pub struct FileEncryptor<W: Write> {
    inner: W,
    enc: Option<EncryptorBE32<XChaCha20Poly1305>>,
    buf: Vec<u8>,
    aad: [u8; HEADER_LEN],
}

impl<W: Write> FileEncryptor<W> {
    pub fn new(mut inner: W, key: &[u8; 32]) -> io::Result<Self> {
        let mut nonce = [0u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce);
        let aad = header(CHUNK, &nonce);
        inner.write_all(&aad)?;
        Ok(Self {
            inner,
            enc: Some(EncryptorBE32::from_aead(cipher(key), (&nonce).into())),
            buf: Vec::with_capacity(CHUNK as usize),
            aad,
        })
    }

    /// Sigilla l'ultimo blocco e restituisce il writer.
    pub fn finish(mut self) -> io::Result<W> {
        let enc = self.enc.take().expect("cifratore attivo");
        let ct = enc
            .encrypt_last(Payload { msg: &self.buf, aad: &self.aad })
            .map_err(|_| bad("cifratura non riuscita"))?;
        self.inner.write_all(&ct)?;
        self.inner.flush()?;
        Ok(self.inner)
    }
}

impl<W: Write> Write for FileEncryptor<W> {
    fn write(&mut self, mut data: &[u8]) -> io::Result<usize> {
        let total = data.len();
        while !data.is_empty() {
            if self.buf.len() == CHUNK as usize {
                let enc = self.enc.as_mut().expect("cifratore attivo");
                let ct = enc
                    .encrypt_next(Payload { msg: &self.buf, aad: &self.aad })
                    .map_err(|_| bad("cifratura non riuscita"))?;
                self.inner.write_all(&ct)?;
                self.buf.clear();
            }
            let take = (CHUNK as usize - self.buf.len()).min(data.len());
            self.buf.extend_from_slice(&data[..take]);
            data = &data[take..];
        }
        Ok(total)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn read_block<R: Read>(r: &mut R, len: usize) -> io::Result<Vec<u8>> {
    let mut buf = vec![0u8; len];
    let mut got = 0;
    while got < len {
        let n = r.read(&mut buf[got..])?;
        if n == 0 {
            break;
        }
        got += n;
    }
    buf.truncate(got);
    Ok(buf)
}

/// Legge un file cifrato e restituisce il contenuto in chiaro.
pub struct FileDecryptor<R: Read> {
    inner: R,
    dec: Option<DecryptorBE32<XChaCha20Poly1305>>,
    aad: [u8; HEADER_LEN],
    block_len: usize,
    next_ct: Vec<u8>,
    cur: Vec<u8>,
    pos: usize,
    finished: bool,
}

impl<R: Read> FileDecryptor<R> {
    pub fn new(mut inner: R, key: &[u8; 32]) -> io::Result<Self> {
        let mut aad = [0u8; HEADER_LEN];
        inner.read_exact(&mut aad).map_err(|_| bad("file cifrato non valido"))?;
        if &aad[..8] != MAGIC {
            return Err(bad("il file non è cifrato"));
        }
        let chunk = u32::from_be_bytes(aad[8..12].try_into().unwrap());
        if chunk == 0 || chunk > 16 * 1024 * 1024 {
            return Err(bad("file cifrato non valido"));
        }
        let nonce: [u8; NONCE_LEN] = aad[12..].try_into().unwrap();
        let block_len = chunk as usize + TAG_LEN;
        let next_ct = read_block(&mut inner, block_len)?;
        Ok(Self {
            inner,
            dec: Some(DecryptorBE32::from_aead(cipher(key), (&nonce).into())),
            aad,
            block_len,
            next_ct,
            cur: Vec::new(),
            pos: 0,
            finished: false,
        })
    }

    fn fill(&mut self) -> io::Result<bool> {
        if self.finished {
            return Ok(false);
        }
        let ct = std::mem::take(&mut self.next_ct);
        if ct.is_empty() {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "file cifrato troncato"));
        }
        let lookahead = read_block(&mut self.inner, self.block_len)?;
        if lookahead.is_empty() {
            let dec = self.dec.take().expect("decifratore attivo");
            self.cur = dec
                .decrypt_last(Payload { msg: &ct, aad: &self.aad })
                .map_err(|_| bad("chiave errata o file danneggiato"))?;
            self.finished = true;
        } else {
            let dec = self.dec.as_mut().expect("decifratore attivo");
            self.cur = dec
                .decrypt_next(Payload { msg: &ct, aad: &self.aad })
                .map_err(|_| bad("chiave errata o file danneggiato"))?;
            self.next_ct = lookahead;
        }
        self.pos = 0;
        Ok(true)
    }
}

impl<R: Read> Read for FileDecryptor<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        while self.pos >= self.cur.len() {
            if !self.fill()? {
                return Ok(0);
            }
        }
        let n = (self.cur.len() - self.pos).min(out.len());
        out[..n].copy_from_slice(&self.cur[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// `true` se il file inizia con la firma dei file cifrati.
pub fn is_encrypted(path: &Path) -> bool {
    let mut magic = [0u8; 8];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .map(|_| &magic == MAGIC)
        .unwrap_or(false)
}

fn session_file_key() -> Option<zeroize::Zeroizing<[u8; 32]>> {
    keystore::current().map(|k| k.file_key())
}

/// La cifratura dei file è attiva (utente sbloccato con chiave dati).
pub fn encryption_active() -> bool {
    keystore::is_unlocked()
}

fn sibling_tmp(path: &Path, tag: &str) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    path.with_file_name(format!(".{name}.{tag}"))
}

/// Cifra un file esistente sul posto (stesso nome). Già cifrato = nessuna operazione.
pub fn encrypt_file_in_place(path: &Path) -> io::Result<()> {
    if is_encrypted(path) {
        return Ok(());
    }
    let key = session_file_key().ok_or_else(|| bad("chiavi non disponibili"))?;
    encrypt_file_with_key(path, &key)
}

fn encrypt_file_with_key(path: &Path, key: &[u8; 32]) -> io::Result<()> {
    let tmp = sibling_tmp(path, "enc.tmp");
    let result = (|| {
        let mut src = File::open(path)?;
        let mut enc = FileEncryptor::new(File::create(&tmp)?, key)?;
        io::copy(&mut src, &mut enc)?;
        let out = enc.finish()?;
        out.sync_all()?;
        Ok(())
    })();
    match result {
        Ok(()) => fs::rename(&tmp, path),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Legge un file: lo decifra se serve, altrimenti lo restituisce com'è (file creati prima della cifratura).
pub fn read_all(path: &Path) -> io::Result<Vec<u8>> {
    if !is_encrypted(path) {
        return fs::read(path);
    }
    let key = session_file_key().ok_or_else(|| bad("chiavi non disponibili"))?;
    let mut out = Vec::new();
    FileDecryptor::new(File::open(path)?, &key)?.read_to_end(&mut out)?;
    Ok(out)
}

/// Apre un file in lettura (decifrando al volo se serve).
pub fn open_reader(path: &Path) -> io::Result<Box<dyn Read + Send>> {
    if !is_encrypted(path) {
        return Ok(Box::new(File::open(path)?));
    }
    let key = session_file_key().ok_or_else(|| bad("chiavi non disponibili"))?;
    Ok(Box::new(FileDecryptor::new(File::open(path)?, &key)?))
}

/// Lunghezza del contenuto in chiaro (per i file cifrati si ricava dalla struttura a blocchi).
pub fn plain_len(path: &Path) -> io::Result<u64> {
    let len = fs::metadata(path)?.len();
    if !is_encrypted(path) {
        return Ok(len);
    }
    let body = len.checked_sub(HEADER_LEN as u64).ok_or_else(|| bad("file cifrato non valido"))?;
    let block = CHUNK as u64 + TAG_LEN as u64;
    let (full, rem) = (body / block, body % block);
    if rem > 0 && rem < TAG_LEN as u64 {
        return Err(bad("file cifrato non valido"));
    }
    let blocks = full + u64::from(rem > 0);
    if blocks == 0 {
        return Err(bad("file cifrato non valido"));
    }
    Ok(body - blocks * TAG_LEN as u64)
}

/// Scrive un file in modo atomico: cifrato se la cifratura è attiva, altrimenti in chiaro come prima.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = sibling_tmp(path, "write.tmp");
    let result = (|| {
        let file = File::create(&tmp)?;
        if let Some(key) = session_file_key() {
            let mut enc = FileEncryptor::new(file, &key)?;
            enc.write_all(bytes)?;
            enc.finish()?.sync_all()
        } else {
            let mut file = file;
            file.write_all(bytes)?;
            file.sync_all()
        }
    })();
    match result {
        Ok(()) => fs::rename(&tmp, path),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

// --- File temporanei in chiaro per i programmi esterni (FFmpeg, decoder) ---

static TEMP_DIR: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Cartella dei file temporanei in chiaro (nella cartella dati dell'app). Si svuota all'avvio.
pub fn set_temp_dir(dir: PathBuf) {
    let _ = fs::create_dir_all(&dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    *TEMP_DIR.write().unwrap_or_else(|e| e.into_inner()) = Some(dir);
}

/// Cancella i file temporanei rimasti (arresto anomalo): da chiamare all'avvio.
pub fn sweep_temp_dir() {
    if let Some(dir) = TEMP_DIR.read().unwrap_or_else(|e| e.into_inner()).clone() {
        if let Ok(entries) = fs::read_dir(dir) {
            for e in entries.flatten() {
                let _ = fs::remove_file(e.path());
            }
        }
    }
}

/// Percorso leggibile da programmi esterni. Se il file era cifrato, è una copia in chiaro
/// che viene cancellata quando questo oggetto viene rilasciato.
pub struct PlainFile {
    path: PathBuf,
    temp: bool,
}

impl PlainFile {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for PlainFile {
    fn drop(&mut self) {
        if self.temp {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Restituisce un percorso con il contenuto in chiaro del file (decifrato in un temporaneo se serve).
pub fn plain_for_read(path: &Path) -> io::Result<PlainFile> {
    if !is_encrypted(path) {
        return Ok(PlainFile { path: path.to_path_buf(), temp: false });
    }
    let key = session_file_key().ok_or_else(|| bad("chiavi non disponibili"))?;
    let dir = TEMP_DIR
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| bad("cartella temporanea non configurata"))?;
    let mut id = [0u8; 8];
    OsRng.fill_bytes(&mut id);
    let id: String = id.iter().map(|b| format!("{b:02x}")).collect();
    // l'estensione resta: i programmi che leggono l'audio la usano per riconoscere il formato
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let tmp = dir.join(format!("{id}{ext}"));
    let result = (|| {
        let mut out = File::create(&tmp)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = out.set_permissions(fs::Permissions::from_mode(0o600));
        }
        io::copy(&mut FileDecryptor::new(File::open(path)?, &key)?, &mut out)?;
        out.sync_all()
    })();
    match result {
        Ok(()) => Ok(PlainFile { path: tmp, temp: true }),
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> [u8; 32] {
        let mut k = [0u8; 32];
        OsRng.fill_bytes(&mut k);
        k
    }

    fn roundtrip(data: &[u8]) -> Vec<u8> {
        let k = key();
        let mut enc = FileEncryptor::new(Vec::new(), &k).unwrap();
        enc.write_all(data).unwrap();
        let blob = enc.finish().unwrap();
        assert!(blob.starts_with(MAGIC));
        let mut out = Vec::new();
        FileDecryptor::new(io::Cursor::new(blob), &k).unwrap().read_to_end(&mut out).unwrap();
        out
    }

    #[test]
    fn roundtrip_sizes_around_chunk_boundary() {
        for len in [0usize, 1, 100, CHUNK as usize - 1, CHUNK as usize, CHUNK as usize + 1, 2 * CHUNK as usize + 7] {
            let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            assert_eq!(roundtrip(&data), data, "len={len}");
        }
    }

    #[test]
    fn wrong_key_truncation_and_tampering_are_rejected() {
        let k = key();
        let data = vec![7u8; 3 * CHUNK as usize / 2];
        let mut enc = FileEncryptor::new(Vec::new(), &k).unwrap();
        enc.write_all(&data).unwrap();
        let blob = enc.finish().unwrap();
        let read = |b: Vec<u8>, key: &[u8; 32]| -> io::Result<Vec<u8>> {
            let mut out = Vec::new();
            FileDecryptor::new(io::Cursor::new(b), key)?.read_to_end(&mut out)?;
            Ok(out)
        };
        assert!(read(blob.clone(), &key()).is_err());
        assert!(read(blob[..blob.len() - 1].to_vec(), &k).is_err());
        assert!(read(blob[..HEADER_LEN + CHUNK as usize + TAG_LEN].to_vec(), &k).is_err());
        let mut t = blob.clone();
        let mid = HEADER_LEN + 100;
        t[mid] ^= 1;
        assert!(read(t, &k).is_err());
        let mut t = blob.clone();
        t[9] ^= 1; // intestazione alterata
        assert!(read(t, &k).is_err());
    }

    #[test]
    fn ciphertext_hides_plaintext() {
        let k = key();
        let mut enc = FileEncryptor::new(Vec::new(), &k).unwrap();
        enc.write_all(b"testo-molto-riservato-del-paziente").unwrap();
        let blob = enc.finish().unwrap();
        assert!(!blob.windows(12).any(|w| w == b"molto-riserv"));
    }

    #[test]
    fn encrypt_in_place_keeps_name_and_content_is_recoverable() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("audio.mp4");
        let data: Vec<u8> = (0..(CHUNK as usize + 500)).map(|i| (i % 253) as u8).collect();
        fs::write(&p, &data).unwrap();
        let k = key();
        encrypt_file_with_key(&p, &k).unwrap();
        assert!(is_encrypted(&p));
        assert!(!fs::read(&p).unwrap().windows(64).any(|w| w == &data[1000..1064]));
        let mut out = Vec::new();
        FileDecryptor::new(File::open(&p).unwrap(), &k).unwrap().read_to_end(&mut out).unwrap();
        assert_eq!(out, data);
        assert_eq!(plain_len(&p).unwrap(), data.len() as u64);
        // nessun file temporaneo rimasto accanto
        let leftovers: Vec<_> = fs::read_dir(dir.path()).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(leftovers.len(), 1, "{leftovers:?}");
    }

    #[test]
    fn plain_len_matches_content_for_all_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let k = key();
        for len in [0usize, 1, 100, CHUNK as usize - 1, CHUNK as usize, CHUNK as usize + 1, 2 * CHUNK as usize] {
            let p = dir.path().join(format!("f{len}.bin"));
            let mut enc = FileEncryptor::new(File::create(&p).unwrap(), &k).unwrap();
            enc.write_all(&vec![3u8; len]).unwrap();
            enc.finish().unwrap();
            assert_eq!(plain_len(&p).unwrap(), len as u64, "len={len}");
        }
        let plain = dir.path().join("plain.bin");
        fs::write(&plain, b"abc").unwrap();
        assert_eq!(plain_len(&plain).unwrap(), 3);
    }

    #[test]
    fn legacy_plain_files_pass_through() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("vecchio.json");
        fs::write(&p, b"{\"a\":1}").unwrap();
        assert!(!is_encrypted(&p));
        assert_eq!(read_all(&p).unwrap(), b"{\"a\":1}");
        let plain = plain_for_read(&p).unwrap();
        assert_eq!(plain.path(), p.as_path());
        drop(plain);
        assert!(p.exists(), "un file in chiaro non va cancellato");
    }
}
