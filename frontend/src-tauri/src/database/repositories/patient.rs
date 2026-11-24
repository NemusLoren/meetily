//! Repository dei pazienti e delle loro cartelle (giorni di seduta).
//!
//! Una seduta appartiene a un paziente tramite `meetings.patient_id` (NULL = "Senza paziente")
//! e a un giorno tramite `meetings.session_date` (testo ISO `AAAA-MM-GG`).

use chrono::{NaiveDate, Utc};
use serde::Serialize;
use sqlx::{Error as SqlxError, FromRow, SqlitePool};
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

pub const MAX_NAME_CHARS: usize = 120;
pub const MAX_NOTES_CHARS: usize = 2000;

#[derive(Debug, Clone, FromRow)]
pub struct PatientRow {
    pub id: String,
    pub name: String,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub password_hash: Option<String>,
    pub archived: bool,
}

/// Scheda completa del paziente (si legge solo a cartella aperta).
#[derive(Debug, Clone, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct PatientProfile {
    pub id: String,
    pub name: String,
    pub notes: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    /// Testo libero delle versioni precedenti: serve solo a proporre i nuovi valori
    pub usual_schedule: Option<String>,
    /// Giorno abituale: 1 = lunedì ... 7 = domenica
    pub usual_weekday: Option<i64>,
    /// Ora abituale `HH:MM`
    pub usual_time: Option<String>,
    /// Prezzo predefinito di una seduta, in centesimi
    pub default_price_cents: Option<i64>,
    pub clinical_notes: Option<String>,
    pub ai_prompt: Option<String>,
    pub ai_recap: Option<String>,
    pub ai_recap_at: Option<String>,
    pub ai_recap_count: Option<i64>,
    /// Riassunto automatico a fine seduta: None = predefinito (acceso)
    pub ai_auto_summary: Option<bool>,
    pub ai_summary_provider: Option<String>,
    pub ai_summary_model: Option<String>,
    /// `max`, `medium` o `realtime`; None = scelta generale
    pub transcription_quality: Option<String>,
    /// Modello di riassunto predefinito per questo paziente (identificatore del modello)
    pub ai_template: Option<String>,
    /// Approccio clinico del paziente: `none`, un identificatore, oppure vuoto = quello delle impostazioni generali
    pub ai_approach: Option<String>,
}

/// Seduta recente di un paziente (per il riepilogo AI).
#[derive(Debug, Clone, FromRow)]
pub struct RecentSession {
    pub id: String,
    pub title: String,
    pub day: String,
}

pub const MAX_FIELD_CHARS: usize = 200;
pub const MAX_CLINICAL_NOTES_CHARS: usize = 500_000;
pub const MAX_AI_PROMPT_CHARS: usize = 4000;
pub const MAX_TEXT_SESSION_CHARS: usize = 200_000;

/// Testo breve facoltativo: spazi ripuliti, vuoto = None.
pub fn validate_short_text(value: Option<String>, label: &str) -> Result<Option<String>, String> {
    let Some(v) = value else { return Ok(None) };
    let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
    if v.is_empty() {
        return Ok(None);
    }
    if v.chars().count() > MAX_FIELD_CHARS {
        return Err(format!("{label}: massimo {MAX_FIELD_CHARS} caratteri."));
    }
    Ok(Some(v))
}

/// Giorno della settimana 1..=7 (1 = lunedì).
pub fn validate_weekday(value: Option<i64>) -> Result<Option<i64>, String> {
    match value {
        None => Ok(None),
        Some(d) if (1..=7).contains(&d) => Ok(Some(d)),
        Some(_) => Err("Il giorno della settimana non è valido.".to_string()),
    }
}

/// Ora `HH:MM` (00:00-23:59).
pub fn validate_time(value: Option<String>) -> Result<Option<String>, String> {
    let Some(v) = value else { return Ok(None) };
    let v = v.trim().to_string();
    if v.is_empty() {
        return Ok(None);
    }
    let ok = v.len() == 5
        && v.as_bytes()[2] == b':'
        && v[..2].parse::<u32>().map(|h| h < 24).unwrap_or(false)
        && v[3..].parse::<u32>().map(|m| m < 60).unwrap_or(false);
    if ok { Ok(Some(v)) } else { Err("L'ora non è valida.".to_string()) }
}

/// Prezzo in centesimi: da 0 a 100.000 euro.
pub fn validate_price(value: Option<i64>) -> Result<Option<i64>, String> {
    match value {
        None => Ok(None),
        Some(c) if (0..=10_000_000).contains(&c) => Ok(Some(c)),
        Some(_) => Err("Il prezzo non è valido.".to_string()),
    }
}

/// Interpreta il vecchio testo libero ("Mercoledì, ore 13.00") per proporre giorno e ora.
pub fn parse_legacy_schedule(text: &str) -> (Option<i64>, Option<String>) {
    let lower = text.to_lowercase();
    const DAYS: [(&str, i64); 14] = [
        ("lunedì", 1), ("lunedi", 1), ("martedì", 2), ("martedi", 2), ("mercoledì", 3), ("mercoledi", 3),
        ("giovedì", 4), ("giovedi", 4), ("venerdì", 5), ("venerdi", 5), ("sabato", 6), ("domenica", 7),
        ("lun", 1), ("mer", 3),
    ];
    let weekday = DAYS.iter().find(|(n, _)| lower.contains(n)).map(|(_, d)| *d);
    // prima occorrenza di "H", "HH", "H.MM", "HH:MM"
    let chars: Vec<char> = lower.chars().collect();
    let mut time = None;
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && chars[j].is_ascii_digit() && j - i < 2 {
            j += 1;
        }
        let hours: u32 = chars[i..j].iter().collect::<String>().parse().unwrap_or(99);
        let mut minutes = 0u32;
        if matches!(chars.get(j), Some('.') | Some(':')) {
            if let (Some(a), Some(b)) = (chars.get(j + 1), chars.get(j + 2)) {
                if a.is_ascii_digit() && b.is_ascii_digit() {
                    minutes = format!("{a}{b}").parse().unwrap_or(99);
                }
            }
        }
        if hours < 24 && minutes < 60 {
            time = Some(format!("{hours:02}:{minutes:02}"));
            break;
        }
        i = j.max(i + 1);
    }
    (weekday, time)
}

pub fn validate_email(value: Option<String>) -> Result<Option<String>, String> {
    let v = validate_short_text(value, "E-mail")?;
    if let Some(e) = &v {
        let ok = e.contains('@') && !e.starts_with('@') && !e.ends_with('@') && !e.contains(' ');
        if !ok {
            return Err("L'indirizzo e-mail non sembra valido.".to_string());
        }
    }
    Ok(v)
}

/// Appunti: testo semplice; vuoto = nessun appunto. (Le versioni precedenti salvavano i blocchi
/// dell'editor in JSON: il frontend li converte in testo alla lettura.)
pub fn validate_clinical_notes(value: Option<String>) -> Result<Option<String>, String> {
    let Some(v) = value else { return Ok(None) };
    if v.trim().is_empty() {
        return Ok(None);
    }
    if v.chars().count() > MAX_CLINICAL_NOTES_CHARS {
        return Err("Gli appunti sono troppo lunghi.".to_string());
    }
    Ok(Some(v))
}

/// Identificatore di un modello di riassunto: lettere minuscole, cifre, `_` e `-`.
pub fn validate_template_id(value: Option<String>) -> Result<Option<String>, String> {
    match value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) if v.len() <= 64 && v.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') => Ok(Some(v)),
        Some(_) => Err("Il modello di riassunto non è valido.".to_string()),
    }
}

pub const TRANSCRIPTION_QUALITIES: [&str; 3] = ["max", "medium", "realtime"];

pub fn validate_transcription_quality(value: Option<String>) -> Result<Option<String>, String> {
    match value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) if TRANSCRIPTION_QUALITIES.contains(&v.as_str()) => Ok(Some(v)),
        Some(_) => Err("La precisione di trascrizione non è valida.".to_string()),
    }
}

/// Modello di riassunto: o entrambi (motore e nome) o nessuno.
pub fn validate_summary_model(provider: Option<String>, model: Option<String>) -> Result<(Option<String>, Option<String>), String> {
    let clean = |v: Option<String>| v.map(|x| x.trim().to_string()).filter(|x| !x.is_empty());
    match (clean(provider), clean(model)) {
        (Some(p), Some(m)) => {
            if p.chars().count() > MAX_FIELD_CHARS || m.chars().count() > MAX_FIELD_CHARS {
                Err("Il nome del modello è troppo lungo.".to_string())
            } else {
                Ok((Some(p), Some(m)))
            }
        }
        (None, None) => Ok((None, None)),
        _ => Err("Il modello di riassunto non è valido.".to_string()),
    }
}

pub fn validate_ai_prompt(value: Option<String>) -> Result<Option<String>, String> {
    let Some(v) = value else { return Ok(None) };
    let v = v.trim().to_string();
    if v.is_empty() {
        return Ok(None);
    }
    if v.chars().count() > MAX_AI_PROMPT_CHARS {
        return Err(format!("Le istruzioni per l'AI possono avere al massimo {MAX_AI_PROMPT_CHARS} caratteri."));
    }
    Ok(Some(v))
}

#[derive(Debug, Clone, FromRow)]
struct SessionRow {
    id: String,
    title: String,
    created_at: String,
    patient_id: Option<String>,
    day: String,
    duration_seconds: Option<f64>,
    price_cents: Option<i64>,
    effective_price_cents: Option<i64>,
    paid: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionItem {
    pub id: String,
    pub title: String,
    pub created_at: String,
    /// Durata ricavata dalla trascrizione (None se non disponibile)
    pub duration_seconds: Option<f64>,
    /// Prezzo scelto per questa seduta (centesimi); None = vale quello predefinito
    pub price_cents: Option<i64>,
    /// Prezzo che conta: quello della seduta, altrimenti il predefinito del paziente
    pub effective_price_cents: Option<i64>,
    /// Seduta segnata come pagata
    pub paid: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionDay {
    /// Giorno ISO `AAAA-MM-GG`
    pub date: String,
    pub sessions: Vec<SessionItem>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatientFolder {
    pub id: String,
    pub name: String,
    pub notes: Option<String>,
    pub archived: bool,
    /// Ha una password propria.
    pub protected: bool,
    /// Protetta e non ancora sbloccata in questa sessione: giorni e sedute non vengono restituiti.
    pub locked: bool,
    pub session_count: usize,
    pub days: Vec<SessionDay>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatientsTree {
    pub patients: Vec<PatientFolder>,
    /// Voce virtuale "Senza paziente": sedute con `patient_id` NULL.
    pub unassigned: Vec<SessionDay>,
    pub unassigned_count: usize,
}

pub fn validate_name(name: &str) -> Result<String, String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("Il nome del paziente non può essere vuoto.".to_string());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err("Il nome del paziente è troppo lungo.".to_string());
    }
    Ok(name)
}

pub fn validate_notes(notes: Option<String>) -> Result<Option<String>, String> {
    match notes.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
        Some(n) if n.chars().count() > MAX_NOTES_CHARS => {
            Err("Le note sono troppo lunghe.".to_string())
        }
        other => Ok(other),
    }
}

/// Accetta solo giorni ISO validi (`AAAA-MM-GG`).
pub fn validate_session_date(date: &str) -> Result<String, String> {
    let d = date.trim();
    NaiveDate::parse_from_str(d, "%Y-%m-%d")
        .ok()
        .filter(|parsed| parsed.format("%Y-%m-%d").to_string() == d)
        .map(|_| d.to_string())
        .ok_or_else(|| "La data della seduta non è valida (usa AAAA-MM-GG).".to_string())
}

/// Raggruppa le sedute per giorno: giorni dal più recente, sedute in ordine cronologico nel giorno.
fn group_by_day(rows: Vec<SessionRow>) -> Vec<SessionDay> {
    let mut map: BTreeMap<String, Vec<SessionItem>> = BTreeMap::new();
    for r in rows {
        map.entry(r.day).or_default().push(SessionItem {
            id: r.id,
            title: r.title,
            created_at: r.created_at,
            duration_seconds: r.duration_seconds,
            price_cents: r.price_cents,
            effective_price_cents: r.effective_price_cents,
            paid: r.paid,
        });
    }
    map.into_iter()
        .rev()
        .map(|(date, mut sessions)| {
            sessions.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
            SessionDay { date, sessions }
        })
        .collect()
}

pub struct PatientsRepository;

impl PatientsRepository {
    pub async fn get(pool: &SqlitePool, id: &str) -> Result<Option<PatientRow>, SqlxError> {
        sqlx::query_as::<_, PatientRow>("SELECT * FROM patients WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await
    }

    async fn name_taken(pool: &SqlitePool, name: &str, except_id: Option<&str>) -> Result<bool, SqlxError> {
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT id FROM patients WHERE lower(name) = lower(?) AND archived = 0 AND id != ? LIMIT 1",
        )
        .bind(name)
        .bind(except_id.unwrap_or(""))
        .fetch_optional(pool)
        .await?;
        Ok(row.is_some())
    }

    pub async fn create(pool: &SqlitePool, name: &str, notes: Option<String>) -> Result<PatientRow, String> {
        let name = validate_name(name)?;
        let notes = validate_notes(notes)?;
        if Self::name_taken(pool, &name, None).await.map_err(db_err)? {
            return Err("Esiste già un paziente con questo nome.".to_string());
        }
        let id = format!("patient-{}", Uuid::new_v4());
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO patients (id, name, notes, created_at, updated_at, password_hash, archived)
             VALUES (?, ?, ?, ?, ?, NULL, 0)",
        )
        .bind(&id)
        .bind(&name)
        .bind(&notes)
        .bind(&now)
        .bind(&now)
        .execute(pool)
        .await
        .map_err(db_err)?;
        Ok(PatientRow {
            id,
            name,
            notes,
            created_at: now.clone(),
            updated_at: now,
            password_hash: None,
            archived: false,
        })
    }

    pub async fn update(
        pool: &SqlitePool,
        id: &str,
        name: &str,
        notes: Option<String>,
    ) -> Result<(), String> {
        let name = validate_name(name)?;
        let notes = validate_notes(notes)?;
        if Self::name_taken(pool, &name, Some(id)).await.map_err(db_err)? {
            return Err("Esiste già un paziente con questo nome.".to_string());
        }
        let res = sqlx::query("UPDATE patients SET name = ?, notes = ?, updated_at = ? WHERE id = ?")
            .bind(&name)
            .bind(&notes)
            .bind(Utc::now().to_rfc3339())
            .bind(id)
            .execute(pool)
            .await
            .map_err(db_err)?;
        if res.rows_affected() == 0 {
            return Err("Paziente non trovato.".to_string());
        }
        Ok(())
    }

    pub async fn set_archived(pool: &SqlitePool, id: &str, archived: bool) -> Result<(), String> {
        let res = sqlx::query("UPDATE patients SET archived = ?, updated_at = ? WHERE id = ?")
            .bind(archived)
            .bind(Utc::now().to_rfc3339())
            .bind(id)
            .execute(pool)
            .await
            .map_err(db_err)?;
        if res.rows_affected() == 0 {
            return Err("Paziente non trovato.".to_string());
        }
        Ok(())
    }

    /// Elimina la cartella del paziente. Comportamento sicuro: le sedute NON vengono cancellate,
    /// tornano in "Senza paziente". Restituisce quante sedute sono state spostate.
    pub async fn delete(pool: &SqlitePool, id: &str) -> Result<usize, String> {
        let mut tx = pool.begin().await.map_err(db_err)?;
        let moved = sqlx::query("UPDATE meetings SET patient_id = NULL WHERE patient_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?
            .rows_affected() as usize;
        let res = sqlx::query("DELETE FROM patients WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        if res.rows_affected() == 0 {
            return Err("Paziente non trovato.".to_string());
        }
        tx.commit().await.map_err(db_err)?;
        Ok(moved)
    }

    pub async fn set_password_hash(pool: &SqlitePool, id: &str, hash: Option<&str>) -> Result<(), String> {
        let res = sqlx::query("UPDATE patients SET password_hash = ?, updated_at = ? WHERE id = ?")
            .bind(hash)
            .bind(Utc::now().to_rfc3339())
            .bind(id)
            .execute(pool)
            .await
            .map_err(db_err)?;
        if res.rows_affected() == 0 {
            return Err("Paziente non trovato.".to_string());
        }
        Ok(())
    }

    /// Assegna una seduta a un paziente (o a nessuno) e a un giorno.
    /// `session_date = None` lascia il giorno com'è.
    pub async fn assign_meeting(
        pool: &SqlitePool,
        meeting_id: &str,
        patient_id: Option<&str>,
        session_date: Option<&str>,
    ) -> Result<(), String> {
        let date = session_date.map(validate_session_date).transpose()?;
        if let Some(pid) = patient_id {
            if Self::get(pool, pid).await.map_err(db_err)?.is_none() {
                return Err("Paziente non trovato.".to_string());
            }
        }
        let res = sqlx::query(
            "UPDATE meetings SET patient_id = ?, session_date = COALESCE(?, session_date, substr(created_at, 1, 10))
             WHERE id = ?",
        )
        .bind(patient_id)
        .bind(date)
        .bind(meeting_id)
        .execute(pool)
        .await
        .map_err(db_err)?;
        if res.rows_affected() == 0 {
            return Err("Seduta non trovata.".to_string());
        }
        Ok(())
    }

    /// Paziente a cui appartiene una seduta, se ne ha uno.
    pub async fn patient_of_meeting(pool: &SqlitePool, meeting_id: &str) -> Result<Option<String>, SqlxError> {
        let row: Option<(Option<String>,)> = sqlx::query_as("SELECT patient_id FROM meetings WHERE id = ?")
            .bind(meeting_id)
            .fetch_optional(pool)
            .await?;
        Ok(row.and_then(|r| r.0))
    }

    /// Scheda completa del paziente.
    pub async fn get_profile(pool: &SqlitePool, id: &str) -> Result<Option<PatientProfile>, SqlxError> {
        let mut profile = Self::get_profile_raw(pool, id).await?;
        // chi aveva scritto il giorno come testo libero riceve giorno e ora proposti (si salvano al primo "Salva")
        if let Some(p) = profile.as_mut() {
            if p.usual_weekday.is_none() && p.usual_time.is_none() {
                if let Some(text) = p.usual_schedule.as_deref() {
                    let (day, time) = parse_legacy_schedule(text);
                    p.usual_weekday = day;
                    p.usual_time = time;
                }
            }
        }
        Ok(profile)
    }

    async fn get_profile_raw(pool: &SqlitePool, id: &str) -> Result<Option<PatientProfile>, SqlxError> {
        sqlx::query_as::<_, PatientProfile>(
            "SELECT id, name, notes, email, phone, usual_schedule, usual_weekday, usual_time, default_price_cents, clinical_notes, ai_prompt, ai_recap, ai_recap_at, ai_recap_count,
                    ai_auto_summary, ai_summary_provider, ai_summary_model, transcription_quality, ai_template, ai_approach
             FROM patients WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(pool)
        .await
    }

    /// Dettagli di contatto, giorno e ora abituali, prezzo predefinito e nota breve.
    pub async fn update_details(
        pool: &SqlitePool,
        id: &str,
        email: Option<String>,
        phone: Option<String>,
        usual_weekday: Option<i64>,
        usual_time: Option<String>,
        default_price_cents: Option<i64>,
        notes: Option<String>,
    ) -> Result<(), String> {
        let email = validate_email(email)?;
        let phone = validate_short_text(phone, "Telefono")?;
        let usual_weekday = validate_weekday(usual_weekday)?;
        let usual_time = validate_time(usual_time)?;
        let default_price_cents = validate_price(default_price_cents)?;
        let notes = validate_notes(notes)?;
        // il vecchio testo libero non serve più: i nuovi campi lo sostituiscono
        let res = sqlx::query(
            "UPDATE patients SET email = ?, phone = ?, usual_weekday = ?, usual_time = ?, default_price_cents = ?,
                    usual_schedule = NULL, notes = ?, updated_at = ? WHERE id = ?",
        )
        .bind(email)
        .bind(phone)
        .bind(usual_weekday)
        .bind(usual_time)
        .bind(default_price_cents)
        .bind(notes)
        .bind(Utc::now().to_rfc3339())
        .bind(id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
        if res.rows_affected() == 0 {
            return Err("Paziente non trovato.".to_string());
        }
        Ok(())
    }

    /// Prezzo di una singola seduta (None = torna al prezzo predefinito del paziente).
    pub async fn set_meeting_price(pool: &SqlitePool, meeting_id: &str, price_cents: Option<i64>) -> Result<(), String> {
        let price = validate_price(price_cents)?;
        let res = sqlx::query("UPDATE meetings SET price_cents = ? WHERE id = ?")
            .bind(price)
            .bind(meeting_id)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
        if res.rows_affected() == 0 {
            return Err("Seduta non trovata.".to_string());
        }
        Ok(())
    }

    /// Crea una seduta solo testo (senza audio) nel paziente e nel giorno indicati. Restituisce l'id.
    pub async fn create_text_session(
        pool: &SqlitePool,
        title: &str,
        patient_id: Option<&str>,
        session_date: Option<&str>,
    ) -> Result<String, String> {
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.is_empty() || title.chars().count() > 300 {
            return Err("Il titolo della seduta non è valido.".to_string());
        }
        let id = format!("meeting-{}", uuid::Uuid::new_v4());
        let now = Utc::now();
        sqlx::query("INSERT INTO meetings (id, title, created_at, updated_at, text_only) VALUES (?, ?, ?, ?, 1)")
            .bind(&id)
            .bind(&title)
            .bind(now)
            .bind(now)
            .execute(pool)
            .await
            .map_err(db_err)?;
        if patient_id.is_some() || session_date.is_some() {
            if let Err(e) = Self::assign_meeting(pool, &id, patient_id, session_date).await {
                // niente sedute a metà: se l'assegnazione non riesce la seduta non viene creata
                let _ = sqlx::query("DELETE FROM meetings WHERE id = ?").bind(&id).execute(pool).await;
                return Err(e);
            }
        }
        Ok(id)
    }

    /// Testo di una seduta solo testo; `None` se la seduta non è di quel tipo (o non esiste).
    pub async fn text_session_text(pool: &SqlitePool, meeting_id: &str) -> Result<Option<String>, String> {
        let flag: Option<(bool,)> = sqlx::query_as("SELECT text_only FROM meetings WHERE id = ?")
            .bind(meeting_id)
            .fetch_optional(pool)
            .await
            .map_err(db_err)?;
        if !matches!(flag, Some((true,))) {
            return Ok(None);
        }
        let rows: Vec<(String,)> = sqlx::query_as("SELECT transcript FROM transcripts WHERE meeting_id = ? ORDER BY timestamp, id")
            .bind(meeting_id)
            .fetch_all(pool)
            .await
            .map_err(db_err)?;
        Ok(Some(rows.into_iter().map(|r| r.0).collect::<Vec<_>>().join("\n")))
    }

    /// Sostituisce il testo di una seduta solo testo (vuoto = nessun testo).
    pub async fn set_text_session_text(pool: &SqlitePool, meeting_id: &str, text: &str) -> Result<(), String> {
        if text.chars().count() > MAX_TEXT_SESSION_CHARS {
            return Err("Il testo è troppo lungo.".to_string());
        }
        let mut tx = pool.begin().await.map_err(db_err)?;
        let flag: Option<(bool,)> = sqlx::query_as("SELECT text_only FROM meetings WHERE id = ?")
            .bind(meeting_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_err)?;
        if !matches!(flag, Some((true,))) {
            return Err("Questa non è una seduta solo testo.".to_string());
        }
        sqlx::query("DELETE FROM transcripts WHERE meeting_id = ?").bind(meeting_id).execute(&mut *tx).await.map_err(db_err)?;
        if !text.trim().is_empty() {
            sqlx::query("INSERT INTO transcripts (id, meeting_id, transcript, timestamp) VALUES (?, ?, ?, ?)")
                .bind(format!("transcript-{}", uuid::Uuid::new_v4()))
                .bind(meeting_id)
                .bind(text)
                .bind(Utc::now().to_rfc3339())
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }
        sqlx::query("UPDATE meetings SET updated_at = ? WHERE id = ?")
            .bind(Utc::now())
            .bind(meeting_id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    /// Segna una seduta come pagata o non pagata.
    pub async fn set_meeting_paid(pool: &SqlitePool, meeting_id: &str, paid: bool) -> Result<(), String> {
        let res = sqlx::query("UPDATE meetings SET paid = ? WHERE id = ?")
            .bind(paid)
            .bind(meeting_id)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
        if res.rows_affected() == 0 {
            return Err("Seduta non trovata.".to_string());
        }
        Ok(())
    }

    /// Impostazioni AI del paziente: istruzioni, riassunto automatico, modello di riassunto, precisione di trascrizione.
    pub async fn set_ai_options(
        pool: &SqlitePool,
        id: &str,
        prompt: Option<String>,
        auto_summary: Option<bool>,
        summary_provider: Option<String>,
        summary_model: Option<String>,
        transcription_quality: Option<String>,
        template: Option<String>,
        approach: Option<String>,
    ) -> Result<(), String> {
        let prompt = validate_ai_prompt(prompt)?;
        let template = validate_template_id(template)?;
        let approach = validate_template_id(approach)?;
        let (provider, model) = validate_summary_model(summary_provider, summary_model)?;
        let quality = validate_transcription_quality(transcription_quality)?;
        let res = sqlx::query(
            "UPDATE patients SET ai_prompt = ?, ai_auto_summary = ?, ai_summary_provider = ?, ai_summary_model = ?,
                    transcription_quality = ?, ai_template = ?, ai_approach = ?, updated_at = ? WHERE id = ?",
        )
        .bind(prompt)
        .bind(auto_summary)
        .bind(provider)
        .bind(model)
        .bind(quality)
        .bind(template)
        .bind(approach)
        .bind(Utc::now().to_rfc3339())
        .bind(id)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
        if res.rows_affected() == 0 {
            return Err("Paziente non trovato.".to_string());
        }
        Ok(())
    }

    pub async fn set_clinical_notes(pool: &SqlitePool, id: &str, notes: Option<String>) -> Result<(), String> {
        let notes = validate_clinical_notes(notes)?;
        let res = sqlx::query("UPDATE patients SET clinical_notes = ?, updated_at = ? WHERE id = ?")
            .bind(notes)
            .bind(Utc::now().to_rfc3339())
            .bind(id)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
        if res.rows_affected() == 0 {
            return Err("Paziente non trovato.".to_string());
        }
        Ok(())
    }

    pub async fn set_ai_prompt(pool: &SqlitePool, id: &str, prompt: Option<String>) -> Result<(), String> {
        let prompt = validate_ai_prompt(prompt)?;
        let res = sqlx::query("UPDATE patients SET ai_prompt = ?, updated_at = ? WHERE id = ?")
            .bind(prompt)
            .bind(Utc::now().to_rfc3339())
            .bind(id)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
        if res.rows_affected() == 0 {
            return Err("Paziente non trovato.".to_string());
        }
        Ok(())
    }

    pub async fn set_recap(pool: &SqlitePool, id: &str, recap: &str, count: i64) -> Result<(), String> {
        sqlx::query("UPDATE patients SET ai_recap = ?, ai_recap_at = ?, ai_recap_count = ? WHERE id = ?")
            .bind(recap)
            .bind(Utc::now().to_rfc3339())
            .bind(count)
            .bind(id)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Ultime `limit` sedute del paziente, dalla più recente (per giorno, poi per ora di creazione).
    pub async fn recent_sessions(pool: &SqlitePool, id: &str, limit: i64) -> Result<Vec<RecentSession>, SqlxError> {
        sqlx::query_as::<_, RecentSession>(
            "SELECT id, title, COALESCE(session_date, substr(created_at, 1, 10)) AS day
             FROM meetings WHERE patient_id = ?
             ORDER BY day DESC, created_at DESC LIMIT ?",
        )
        .bind(id)
        .bind(limit)
        .fetch_all(pool)
        .await
    }

    /// Albero pazienti > giorni > sedute. Le cartelle protette non sbloccate non mostrano il contenuto.
    pub async fn tree(
        pool: &SqlitePool,
        unlocked: &HashSet<String>,
        include_archived: bool,
    ) -> Result<PatientsTree, String> {
        let patients = sqlx::query_as::<_, PatientRow>(
            "SELECT * FROM patients WHERE (? OR archived = 0) ORDER BY lower(name)",
        )
        .bind(include_archived)
        .fetch_all(pool)
        .await
        .map_err(db_err)?;

        let sessions = sqlx::query_as::<_, SessionRow>(
            "SELECT m.id, m.title, m.created_at, m.patient_id,
                    COALESCE(m.session_date, substr(m.created_at, 1, 10)) AS day,
                    (SELECT MAX(t.audio_end_time) FROM transcripts t WHERE t.meeting_id = m.id) AS duration_seconds,
                    m.price_cents AS price_cents,
                    p.default_price_cents AS effective_price_cents,
                    m.paid AS paid
             FROM meetings m LEFT JOIN patients p ON p.id = m.patient_id",
        )
        .fetch_all(pool)
        .await
        .map_err(db_err)?;

        let mut per_patient: BTreeMap<String, Vec<SessionRow>> = BTreeMap::new();
        let mut unassigned = Vec::new();
        for s in sessions {
            match s.patient_id.clone() {
                Some(pid) => per_patient.entry(pid).or_default().push(s),
                None => unassigned.push(s),
            }
        }

        let folders = patients
            .into_iter()
            .map(|p| {
                let rows = per_patient.remove(&p.id).unwrap_or_default();
                let session_count = rows.len();
                let protected = p.password_hash.is_some();
                let locked = protected && !unlocked.contains(&p.id);
                PatientFolder {
                    notes: if locked { None } else { p.notes },
                    days: if locked { Vec::new() } else { group_by_day(rows) },
                    id: p.id,
                    name: p.name,
                    archived: p.archived,
                    protected,
                    locked,
                    session_count,
                }
            })
            .collect();

        Ok(PatientsTree {
            unassigned_count: unassigned.len(),
            unassigned: group_by_day(unassigned),
            patients: folders,
        })
    }
}

fn db_err(e: SqlxError) -> String {
    log::error!("Errore del database (pazienti): {e}");
    "Errore del database.".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    async fn pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!("./migrations").run(&pool).await.unwrap();
        pool
    }

    async fn add_meeting(pool: &SqlitePool, id: &str, created: &str) {
        sqlx::query("INSERT INTO meetings (id, title, created_at, updated_at) VALUES (?, ?, ?, ?)")
            .bind(id)
            .bind(format!("Seduta {id}"))
            .bind(created)
            .bind(created)
            .execute(pool)
            .await
            .unwrap();
    }

    #[test]
    fn schedule_price_validation_and_legacy_parsing() {
        assert_eq!(validate_weekday(Some(7)).unwrap(), Some(7));
        assert!(validate_weekday(Some(0)).is_err());
        assert!(validate_weekday(Some(8)).is_err());
        assert_eq!(validate_time(Some("09:05".into())).unwrap().as_deref(), Some("09:05"));
        assert!(validate_time(Some("24:00".into())).is_err());
        assert!(validate_time(Some("9:5".into())).is_err());
        assert_eq!(validate_time(Some("  ".into())).unwrap(), None);
        assert_eq!(validate_price(Some(0)).unwrap(), Some(0));
        assert!(validate_price(Some(-1)).is_err());
        assert!(validate_price(Some(10_000_001)).is_err());
        assert_eq!(parse_legacy_schedule("Mercoledì, ore 13.00"), (Some(3), Some("13:00".to_string())));
        assert_eq!(parse_legacy_schedule("martedi 9:30"), (Some(2), Some("09:30".to_string())));
        assert_eq!(parse_legacy_schedule("ogni sabato alle 18"), (Some(6), Some("18:00".to_string())));
        assert_eq!(parse_legacy_schedule("boh"), (None, None));
    }

    #[tokio::test]
    async fn session_price_and_effective_price() {
        let pool = pool().await;
        let p = PatientsRepository::create(&pool, "Luca", None).await.unwrap();
        PatientsRepository::update_details(&pool, &p.id, None, None, None, None, Some(5000), None).await.unwrap();
        for id in ["a", "b"] {
            add_meeting(&pool, id, "2026-03-01T10:00:00Z").await;
            PatientsRepository::assign_meeting(&pool, id, Some(&p.id), None).await.unwrap();
        }
        PatientsRepository::set_meeting_price(&pool, "b", Some(7000)).await.unwrap();
        assert!(PatientsRepository::set_meeting_price(&pool, "manca", Some(1)).await.is_err());
        let tree = PatientsRepository::tree(&pool, &HashSet::new(), false).await.unwrap();
        let sessions: Vec<_> = tree.patients[0].days[0].sessions.iter().map(|s| (s.id.as_str(), s.price_cents, s.effective_price_cents)).collect();
        // il prezzo che conta è sempre quello predefinito del paziente (Dettagli), non quello di una singola seduta
        assert_eq!(sessions, vec![("a", None, Some(5000)), ("b", Some(7000), Some(5000))]);
        // tornare al predefinito
        PatientsRepository::set_meeting_price(&pool, "b", None).await.unwrap();
        let tree = PatientsRepository::tree(&pool, &HashSet::new(), false).await.unwrap();
        assert_eq!(tree.patients[0].days[0].sessions[1].effective_price_cents, Some(5000));
    }

    #[test]
    fn profile_field_validation() {
        assert_eq!(validate_email(Some("  a@b.it ".into())).unwrap().as_deref(), Some("a@b.it"));
        assert!(validate_email(Some("non-una-mail".into())).is_err());
        assert_eq!(validate_email(Some("  ".into())).unwrap(), None);
        assert_eq!(validate_short_text(Some("Mercoledì,   ore 13.00".into()), "x").unwrap().as_deref(), Some("Mercoledì, ore 13.00"));
        assert!(validate_short_text(Some("a".repeat(201)), "x").is_err());
        assert!(validate_clinical_notes(Some("[]".into())).unwrap().is_some());
        assert_eq!(validate_clinical_notes(Some("testo libero\nriga".into())).unwrap().as_deref(), Some("testo libero\nriga"));
        assert!(validate_clinical_notes(Some("x".repeat(MAX_CLINICAL_NOTES_CHARS + 1))).is_err());
        assert_eq!(validate_transcription_quality(Some("max".into())).unwrap().as_deref(), Some("max"));
        assert!(validate_transcription_quality(Some("turbo".into())).is_err());
        assert!(validate_summary_model(Some("ollama".into()), None).is_err());
        assert_eq!(validate_summary_model(None, Some(" ".into())).unwrap(), (None, None));
        assert_eq!(validate_clinical_notes(Some("  ".into())).unwrap(), None);
        assert!(validate_ai_prompt(Some("x".repeat(4001))).is_err());
    }

    #[tokio::test]
    async fn profile_roundtrip_and_recent_sessions() {
        let pool = pool().await;
        let p = PatientsRepository::create(&pool, "Anna", None).await.unwrap();
        PatientsRepository::update_details(
            &pool, &p.id, Some("anna@example.it".into()), Some("333 1234567".into()),
            Some(3), Some("13:00".into()), Some(6000), Some("nota breve".into()),
        ).await.unwrap();
        PatientsRepository::set_clinical_notes(&pool, &p.id, Some("[{\"type\":\"paragraph\"}]".into())).await.unwrap();
        PatientsRepository::set_ai_prompt(&pool, &p.id, Some(" Focus sul lavoro ".into())).await.unwrap();
        PatientsRepository::set_recap(&pool, &p.id, "Riepilogo", 3).await.unwrap();
        let prof = PatientsRepository::get_profile(&pool, &p.id).await.unwrap().unwrap();
        assert_eq!((prof.usual_weekday, prof.usual_time.as_deref(), prof.default_price_cents), (Some(3), Some("13:00"), Some(6000)));
        assert_eq!(prof.notes.as_deref(), Some("nota breve"));
        assert_eq!(prof.ai_prompt.as_deref(), Some("Focus sul lavoro"));
        assert_eq!(prof.ai_recap.as_deref(), Some("Riepilogo"));
        assert_eq!(prof.ai_recap_count, Some(3));
        assert_eq!((prof.ai_auto_summary, prof.transcription_quality.clone()), (None, None));
        PatientsRepository::set_ai_options(&pool, &p.id, Some("x".into()), Some(false), Some("ollama".into()), Some("llama3".into()), Some("medium".into()), Some("colloquio_iniziale".into()), Some("cbt".into())).await.unwrap();
        let prof2 = PatientsRepository::get_profile(&pool, &p.id).await.unwrap().unwrap();
        assert_eq!(prof2.ai_auto_summary, Some(false));
        assert_eq!((prof2.ai_summary_provider.as_deref(), prof2.ai_summary_model.as_deref(), prof2.transcription_quality.as_deref()), (Some("ollama"), Some("llama3"), Some("medium")));
        assert!(PatientsRepository::update_details(&pool, "manca", None, None, None, None, None, None).await.is_err());

        for (id, d) in [("m1", "2026-03-01T10:00:00Z"), ("m2", "2026-03-08T10:00:00Z"), ("m3", "2026-03-15T10:00:00Z")] {
            add_meeting(&pool, id, d).await;
            PatientsRepository::assign_meeting(&pool, id, Some(&p.id), None).await.unwrap();
        }
        let recent = PatientsRepository::recent_sessions(&pool, &p.id, 2).await.unwrap();
        assert_eq!(recent.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), vec!["m3", "m2"]);
    }

    #[tokio::test]
    async fn text_sessions_store_and_replace_text() {
        let pool = pool().await;
        let p = PatientsRepository::create(&pool, "Mario", None).await.unwrap();
        let id = PatientsRepository::create_text_session(&pool, "Appuntamento 01_01_26", Some(&p.id), Some("2026-01-01")).await.unwrap();
        assert_eq!(PatientsRepository::text_session_text(&pool, &id).await.unwrap().as_deref(), Some(""));
        PatientsRepository::set_text_session_text(&pool, &id, "primo appunto").await.unwrap();
        PatientsRepository::set_text_session_text(&pool, &id, "secondo\nappunto").await.unwrap();
        assert_eq!(PatientsRepository::text_session_text(&pool, &id).await.unwrap().as_deref(), Some("secondo\nappunto"));
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM transcripts WHERE meeting_id = ?").bind(&id).fetch_one(&pool).await.unwrap();
        assert_eq!(n, 1);
        PatientsRepository::set_text_session_text(&pool, &id, "  ").await.unwrap();
        assert_eq!(PatientsRepository::text_session_text(&pool, &id).await.unwrap().as_deref(), Some(""));
        // una seduta con audio non è modificabile come testo
        add_meeting(&pool, "audio1", "2026-02-01T10:00:00Z").await;
        assert_eq!(PatientsRepository::text_session_text(&pool, "audio1").await.unwrap(), None);
        assert!(PatientsRepository::set_text_session_text(&pool, "audio1", "x").await.is_err());
        // paziente inesistente: la seduta non resta creata
        assert!(PatientsRepository::create_text_session(&pool, "T", Some("manca"), None).await.is_err());
        let (m,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM meetings WHERE text_only = 1").fetch_one(&pool).await.unwrap();
        assert_eq!(m, 1);
    }

    #[test]
    fn date_and_name_validation() {
        assert!(validate_session_date("2026-03-09").is_ok());
        assert!(validate_session_date("2026-02-30").is_err());
        assert!(validate_session_date("9/3/2026").is_err());
        assert!(validate_session_date("2026-3-9").is_err());
        assert_eq!(validate_name("  Mario   R. ").unwrap(), "Mario R.");
        assert!(validate_name("   ").is_err());
        assert!(validate_name(&"a".repeat(121)).is_err());
        assert_eq!(validate_notes(Some("  ".into())).unwrap(), None);
    }

    #[test]
    fn grouping_orders_days_and_sessions() {
        let row = |id: &str, created: &str, day: &str| SessionRow {
            id: id.into(),
            title: id.into(),
            created_at: created.into(),
            patient_id: None,
            day: day.into(),
            duration_seconds: None,
            price_cents: None,
            effective_price_cents: None,
            paid: false,
        };
        let days = group_by_day(vec![
            row("b", "2026-03-02T15:00:00Z", "2026-03-02"),
            row("a", "2026-03-02T09:00:00Z", "2026-03-02"),
            row("c", "2026-03-10T09:00:00Z", "2026-03-10"),
        ]);
        assert_eq!(days.len(), 2);
        assert_eq!(days[0].date, "2026-03-10");
        let ids: Vec<_> = days[1].sessions.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
    }

    #[tokio::test]
    async fn existing_meetings_stay_valid_and_unassigned() {
        let pool = pool().await;
        add_meeting(&pool, "m1", "2026-01-05T10:00:00+00:00").await;
        let tree = PatientsRepository::tree(&pool, &HashSet::new(), false).await.unwrap();
        assert!(tree.patients.is_empty());
        assert_eq!(tree.unassigned_count, 1);
        assert_eq!(tree.unassigned[0].date, "2026-01-05");
    }

    #[tokio::test]
    async fn create_assign_group_rename_archive() {
        let pool = pool().await;
        let p = PatientsRepository::create(&pool, "Anna B.", Some("note".into())).await.unwrap();
        assert!(PatientsRepository::create(&pool, "anna b.", None).await.is_err());
        add_meeting(&pool, "m1", "2026-01-05T10:00:00Z").await;
        add_meeting(&pool, "m2", "2026-01-05T17:00:00Z").await;
        add_meeting(&pool, "m3", "2026-01-12T10:00:00Z").await;
        for id in ["m1", "m2", "m3"] {
            PatientsRepository::assign_meeting(&pool, id, Some(&p.id), None).await.unwrap();
        }
        // la seduta m3 viene spostata a un altro giorno
        PatientsRepository::assign_meeting(&pool, "m3", Some(&p.id), Some("2026-02-01")).await.unwrap();
        assert!(PatientsRepository::assign_meeting(&pool, "m3", Some(&p.id), Some("boh")).await.is_err());
        assert!(PatientsRepository::assign_meeting(&pool, "m3", Some("patient-x"), None).await.is_err());
        assert!(PatientsRepository::assign_meeting(&pool, "nope", Some(&p.id), None).await.is_err());

        let tree = PatientsRepository::tree(&pool, &HashSet::new(), false).await.unwrap();
        let f = &tree.patients[0];
        assert_eq!(f.session_count, 3);
        assert_eq!(f.days.len(), 2);
        assert_eq!(f.days[0].date, "2026-02-01");
        assert_eq!(f.days[1].sessions.len(), 2, "due sedute nello stesso giorno, stessa sottocartella");
        assert_eq!(tree.unassigned_count, 0);

        PatientsRepository::update(&pool, &p.id, "Anna Bianchi", None).await.unwrap();
        PatientsRepository::set_archived(&pool, &p.id, true).await.unwrap();
        assert!(PatientsRepository::tree(&pool, &HashSet::new(), false).await.unwrap().patients.is_empty());
        assert_eq!(PatientsRepository::tree(&pool, &HashSet::new(), true).await.unwrap().patients[0].name, "Anna Bianchi");

        // spostamento in "Senza paziente"
        PatientsRepository::assign_meeting(&pool, "m1", None, None).await.unwrap();
        assert_eq!(PatientsRepository::patient_of_meeting(&pool, "m1").await.unwrap(), None);
    }

    #[tokio::test]
    async fn delete_keeps_sessions() {
        let pool = pool().await;
        let p = PatientsRepository::create(&pool, "Luca", None).await.unwrap();
        add_meeting(&pool, "m1", "2026-01-05T10:00:00Z").await;
        PatientsRepository::assign_meeting(&pool, "m1", Some(&p.id), None).await.unwrap();
        assert_eq!(PatientsRepository::delete(&pool, &p.id).await.unwrap(), 1);
        let tree = PatientsRepository::tree(&pool, &HashSet::new(), true).await.unwrap();
        assert!(tree.patients.is_empty());
        assert_eq!(tree.unassigned_count, 1);
        assert!(PatientsRepository::delete(&pool, &p.id).await.is_err());
    }

    #[tokio::test]
    async fn locked_folder_hides_contents_until_unlocked() {
        let pool = pool().await;
        let p = PatientsRepository::create(&pool, "Chiara", Some("riservato".into())).await.unwrap();
        add_meeting(&pool, "m1", "2026-01-05T10:00:00Z").await;
        PatientsRepository::assign_meeting(&pool, "m1", Some(&p.id), None).await.unwrap();
        PatientsRepository::set_password_hash(&pool, &p.id, Some("hash")).await.unwrap();

        let locked = PatientsRepository::tree(&pool, &HashSet::new(), false).await.unwrap();
        let f = &locked.patients[0];
        assert!(f.protected && f.locked);
        assert!(f.days.is_empty() && f.notes.is_none());
        assert_eq!(f.session_count, 1);

        let open: HashSet<String> = [p.id.clone()].into();
        let tree = PatientsRepository::tree(&pool, &open, false).await.unwrap();
        assert!(!tree.patients[0].locked);
        assert_eq!(tree.patients[0].days.len(), 1);

        PatientsRepository::set_password_hash(&pool, &p.id, None).await.unwrap();
        assert!(!PatientsRepository::tree(&pool, &HashSet::new(), false).await.unwrap().patients[0].protected);
    }
}
