//! Statistiche delle sedute di un paziente (e panoramica di tutti): quante per giorno, settimana e
//! mese, di quale durata, e quanto valgono con i prezzi inseriti.
//!
//! Il calcolo (`compute`) è una funzione pura sui dati già letti: si prova senza database.
//! La durata di una seduta è la fine dell'ultimo segmento di trascrizione (`audio_end_time`): se una
//! seduta non ha trascrizione temporizzata la durata manca e non entra nelle medie.
//! Il prezzo che conta per ogni seduta è il suo, oppure quello predefinito del paziente.
//! Le cartelle protette e non sbloccate non mostrano nulla né entrano nei totali.

use crate::patients::{ensure_open, PatientLockState};
use crate::state::AppState;
use chrono::{Datelike, Duration, NaiveDate};
use serde::Serialize;
use sqlx::{FromRow, SqlitePool};
use std::collections::BTreeMap;
use tauri::State;

/// Intervallo predefinito: gli ultimi 3 mesi
pub const DEFAULT_RANGE_MONTHS: u32 = 3;
/// Oltre questi limiti il grafico per giorno / per settimana non viene prodotto (sarebbe illeggibile)
pub const MAX_DAY_BARS: i64 = 100;
pub const MAX_WEEK_BARS: i64 = 53;
pub const MAX_MONTH_ROWS: usize = 120;
pub const DAYS_WINDOW: i64 = 30;

#[derive(Debug, Clone, PartialEq)]
pub struct SessionRecord {
    pub day: NaiveDate,
    pub duration_seconds: Option<f64>,
    pub price_cents: Option<i64>,
    pub paid: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PeriodStat {
    /// Mese `AAAA-MM` oppure lunedì della settimana `AAAA-MM-GG`, oppure il giorno `AAAA-MM-GG`
    pub label: String,
    pub count: usize,
    pub seconds: f64,
    pub cents: i64,
    /// Parte dell'importo già pagata
    pub paid_cents: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LengthBucket {
    /// `lt30`, `m30_44`, `m45_59`, `m60_89`, `ge90`, `unknown`
    pub id: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PatientStats {
    pub total_sessions: usize,
    pub sessions_with_duration: usize,
    pub total_seconds: f64,
    pub average_seconds: Option<f64>,
    pub longest_seconds: Option<f64>,
    pub first_session: Option<String>,
    pub last_session: Option<String>,
    /// Totale dei prezzi delle sedute fino a oggi (centesimi)
    pub total_cents_to_date: i64,
    /// Parte del totale ad oggi segnata come pagata (centesimi)
    pub paid_cents_to_date: i64,
    pub priced_sessions: usize,
    pub unpriced_sessions: usize,
    /// Sedute con data futura (non contano nel totale ad oggi)
    pub future_sessions: usize,
    /// Intervallo calcolato (estremi inclusi, AAAA-MM-GG)
    pub range_from: String,
    pub range_to: String,
    /// Un elemento per giorno dell'intervallo (vuoto se l'intervallo è più lungo di 100 giorni)
    pub per_day: Vec<PeriodStat>,
    /// Una per settimana (lunedì-domenica); vuoto se l'intervallo supera 53 settimane
    pub per_week: Vec<PeriodStat>,
    /// Uno per mese dell'intervallo, anche senza sedute
    pub per_month: Vec<PeriodStat>,
    pub length_buckets: Vec<LengthBucket>,
}

fn monday_of(d: NaiveDate) -> NaiveDate {
    d - Duration::days(i64::from(d.weekday().num_days_from_monday()))
}

fn bucket_id(seconds: Option<f64>) -> &'static str {
    match seconds {
        None => "unknown",
        Some(s) => {
            let m = s / 60.0;
            if m < 30.0 {
                "lt30"
            } else if m < 45.0 {
                "m30_44"
            } else if m < 60.0 {
                "m45_59"
            } else if m < 90.0 {
                "m60_89"
            } else {
                "ge90"
            }
        }
    }
}

const BUCKET_ORDER: [&str; 6] = ["lt30", "m30_44", "m45_59", "m60_89", "ge90", "unknown"];

fn month_label(d: NaiveDate) -> String {
    format!("{:04}-{:02}", d.year(), d.month())
}

fn next_month(d: NaiveDate) -> NaiveDate {
    let (y, m) = if d.month() == 12 { (d.year() + 1, 1) } else { (d.year(), d.month() + 1) };
    NaiveDate::from_ymd_opt(y, m, 1).unwrap_or(d)
}

fn empty_period(label: String) -> PeriodStat {
    PeriodStat { label, count: 0, seconds: 0.0, cents: 0, paid_cents: 0 }
}

fn add_to(e: &mut PeriodStat, secs: f64, cents: i64, paid: bool) {
    e.count += 1;
    e.seconds += secs;
    e.cents += cents;
    if paid {
        e.paid_cents += cents;
    }
}

/// Primo e ultimo giorno dell'intervallo predefinito: da tre mesi fa (stesso giorno) a oggi.
pub fn default_range(today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let total = today.year() * 12 + today.month0() as i32 - DEFAULT_RANGE_MONTHS as i32;
    let (y, m0) = (total.div_euclid(12), total.rem_euclid(12) as u32);
    let mut day = today.day();
    let from = loop {
        if let Some(d) = NaiveDate::from_ymd_opt(y, m0 + 1, day) {
            break d;
        }
        day -= 1;
    };
    (from, today)
}

/// Calcola le statistiche delle sedute comprese tra `from` e `to` (inclusi). `today` è il giorno di
/// riferimento per "ad oggi": le sedute dopo `today` non entrano nei totali in euro.
pub fn compute(records: &[SessionRecord], today: NaiveDate, from: NaiveDate, to: NaiveDate) -> PatientStats {
    let (from, to) = if from <= to { (from, to) } else { (to, from) };
    let records: Vec<&SessionRecord> = records.iter().filter(|r| r.day >= from && r.day <= to).collect();
    let total_sessions = records.len();
    let durations: Vec<f64> = records.iter().filter_map(|r| r.duration_seconds).filter(|d| *d > 0.0).collect();
    let total_seconds: f64 = durations.iter().sum();
    let average_seconds = if durations.is_empty() { None } else { Some(total_seconds / durations.len() as f64) };
    let longest_seconds = durations.iter().cloned().fold(None, |acc: Option<f64>, d| Some(acc.map_or(d, |a| a.max(d))));

    let mut to_date_cents = 0i64;
    let mut paid_to_date = 0i64;
    let (mut priced, mut unpriced, mut future) = (0usize, 0usize, 0usize);
    for r in &records {
        match r.price_cents {
            Some(_) => priced += 1,
            None => unpriced += 1,
        }
        if r.day > today {
            future += 1;
        } else {
            let c = r.price_cents.unwrap_or(0);
            to_date_cents += c;
            if r.paid {
                paid_to_date += c;
            }
        }
    }

    // giorni
    let day_count = (to - from).num_days() + 1;
    let mut per_day: Vec<PeriodStat> = if day_count <= MAX_DAY_BARS {
        (0..day_count).map(|i| empty_period((from + Duration::days(i)).to_string())).collect()
    } else {
        Vec::new()
    };
    // settimane
    let first_week = monday_of(from);
    let week_count = (monday_of(to) - first_week).num_days() / 7 + 1;
    let mut per_week: Vec<PeriodStat> = if week_count <= MAX_WEEK_BARS {
        (0..week_count).map(|i| empty_period((first_week + Duration::weeks(i)).to_string())).collect()
    } else {
        Vec::new()
    };
    // mesi dell'intervallo
    let mut per_month_map: BTreeMap<String, PeriodStat> = BTreeMap::new();
    let mut cur = NaiveDate::from_ymd_opt(from.year(), from.month(), 1).unwrap_or(from);
    let end = NaiveDate::from_ymd_opt(to.year(), to.month(), 1).unwrap_or(to);
    while cur <= end && per_month_map.len() < MAX_MONTH_ROWS {
        let label = month_label(cur);
        per_month_map.insert(label.clone(), empty_period(label));
        cur = next_month(cur);
    }

    let first_day = records.iter().map(|r| r.day).min();
    let last_day = records.iter().map(|r| r.day).max();
    let mut buckets: BTreeMap<&str, usize> = BTreeMap::new();
    for r in &records {
        let secs = r.duration_seconds.filter(|d| *d > 0.0);
        let cents = r.price_cents.unwrap_or(0);
        let s = secs.unwrap_or(0.0);
        *buckets.entry(bucket_id(secs)).or_default() += 1;

        if !per_day.is_empty() {
            let idx = (r.day - from).num_days() as usize;
            add_to(&mut per_day[idx], s, cents, r.paid);
        }
        if !per_week.is_empty() {
            let idx = ((monday_of(r.day) - first_week).num_days() / 7) as usize;
            add_to(&mut per_week[idx], s, cents, r.paid);
        }
        if let Some(e) = per_month_map.get_mut(&month_label(r.day)) {
            add_to(e, s, cents, r.paid);
        }
    }

    PatientStats {
        total_sessions,
        sessions_with_duration: durations.len(),
        total_seconds,
        average_seconds,
        longest_seconds,
        first_session: first_day.map(|d| d.to_string()),
        last_session: last_day.map(|d| d.to_string()),
        total_cents_to_date: to_date_cents,
        paid_cents_to_date: paid_to_date,
        priced_sessions: priced,
        unpriced_sessions: unpriced,
        future_sessions: future,
        range_from: from.to_string(),
        range_to: to.to_string(),
        per_day,
        per_week,
        per_month: per_month_map.into_values().collect(),
        length_buckets: BUCKET_ORDER
            .iter()
            .map(|id| LengthBucket { id: (*id).to_string(), count: *buckets.get(id).unwrap_or(&0) })
            .collect(),
    }
}

/// Legge un giorno `AAAA-MM-GG`; se manca o non è valido torna `fallback`.
fn parse_day(value: Option<&str>, fallback: NaiveDate) -> NaiveDate {
    value.and_then(|v| NaiveDate::parse_from_str(v.trim(), "%Y-%m-%d").ok()).unwrap_or(fallback)
}

fn resolve_range(from: Option<&str>, to: Option<&str>, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    let (df, dt) = default_range(today);
    (parse_day(from, df), parse_day(to, dt))
}

#[derive(FromRow)]
struct RecordRow {
    patient_id: Option<String>,
    day: String,
    dur: Option<f64>,
    price: Option<i64>,
    paid: bool,
}

fn to_record(r: &RecordRow) -> Option<SessionRecord> {
    NaiveDate::parse_from_str(&r.day, "%Y-%m-%d").ok().map(|day| SessionRecord {
        day,
        duration_seconds: r.dur,
        price_cents: r.price,
        paid: r.paid,
    })
}

const RECORDS_SQL: &str = "SELECT m.patient_id AS patient_id,
        COALESCE(m.session_date, substr(m.created_at, 1, 10)) AS day,
        (SELECT MAX(t.audio_end_time) FROM transcripts t WHERE t.meeting_id = m.id) AS dur,
        p.default_price_cents AS price,
        m.paid AS paid
     FROM meetings m LEFT JOIN patients p ON p.id = m.patient_id";

async fn fetch_rows(pool: &SqlitePool, only: Option<&str>) -> Result<Vec<RecordRow>, String> {
    let sql = match only {
        Some(_) => format!("{RECORDS_SQL} WHERE m.patient_id = ?"),
        None => format!("{RECORDS_SQL} WHERE m.patient_id IS NOT NULL"),
    };
    let mut q = sqlx::query_as::<_, RecordRow>(&sql);
    if let Some(id) = only {
        q = q.bind(id);
    }
    q.fetch_all(pool).await.map_err(|e| {
        log::error!("Errore del database (statistiche): {e}");
        "Errore del database.".to_string()
    })
}

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

#[tauri::command]
pub async fn patient_stats(
    state: State<'_, AppState>,
    lock: State<'_, PatientLockState>,
    id: String,
    from: Option<String>,
    to: Option<String>,
) -> Result<PatientStats, String> {
    let pool = state.db_manager.pool();
    ensure_open(pool, &lock, &id).await?;
    let rows = fetch_rows(pool, Some(&id)).await?;
    let records: Vec<SessionRecord> = rows.iter().filter_map(to_record).collect();
    let now = today();
    let (f, t) = resolve_range(from.as_deref(), to.as_deref(), now);
    Ok(compute(&records, now, f, t))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatientStatsRow {
    pub id: String,
    pub name: String,
    pub archived: bool,
    pub locked: bool,
    pub total_sessions: usize,
    pub last_30_days: usize,
    pub total_seconds: f64,
    pub total_cents_to_date: i64,
    pub paid_cents_to_date: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsOverview {
    pub patients: Vec<PatientStatsRow>,
    /// Somma di tutti i pazienti con la cartella aperta
    pub combined: PatientStats,
}

/// Panoramica di tutti i pazienti. Le cartelle bloccate compaiono senza numeri e non entrano nei totali.
#[tauri::command]
pub async fn stats_overview(
    state: State<'_, AppState>,
    lock: State<'_, PatientLockState>,
    from: Option<String>,
    to: Option<String>,
) -> Result<StatsOverview, String> {
    let pool = state.db_manager.pool();
    let patients: Vec<(String, String, bool, bool)> =
        sqlx::query_as("SELECT id, name, archived, password_hash IS NOT NULL FROM patients ORDER BY lower(name)")
            .fetch_all(pool)
            .await
            .map_err(|_| "Errore del database.".to_string())?;
    let unlocked = lock.unlocked_ids();
    let rows = fetch_rows(pool, None).await?;
    let mut by_patient: BTreeMap<String, Vec<SessionRecord>> = BTreeMap::new();
    for r in &rows {
        if let (Some(pid), Some(rec)) = (r.patient_id.clone(), to_record(r)) {
            by_patient.entry(pid).or_default().push(rec);
        }
    }
    let now = today();
    let (range_from, range_to) = resolve_range(from.as_deref(), to.as_deref(), now);
    let window_start = now - Duration::days(DAYS_WINDOW - 1);
    let mut combined_records = Vec::new();
    let mut out = Vec::new();
    for (id, name, archived, protected) in patients {
        let locked = protected && !unlocked.contains(&id);
        if locked {
            out.push(PatientStatsRow { id, name, archived, locked, total_sessions: 0, last_30_days: 0, total_seconds: 0.0, total_cents_to_date: 0, paid_cents_to_date: 0 });
            continue;
        }
        let recs = by_patient.remove(&id).unwrap_or_default();
        let st = compute(&recs, now, range_from, range_to);
        out.push(PatientStatsRow {
            id,
            name,
            archived,
            locked,
            total_sessions: st.total_sessions,
            last_30_days: recs.iter().filter(|r| r.day >= window_start && r.day <= now).count(),
            total_seconds: st.total_seconds,
            total_cents_to_date: st.total_cents_to_date,
            paid_cents_to_date: st.paid_cents_to_date,
        });
        combined_records.extend(recs);
    }
    Ok(StatsOverview { patients: out, combined: compute(&combined_records, now, range_from, range_to) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn rec(day: &str, minutes: Option<f64>, cents: Option<i64>) -> SessionRecord {
        SessionRecord { day: d(day), duration_seconds: minutes.map(|m| m * 60.0), price_cents: cents, paid: false }
    }

    fn paid(mut r: SessionRecord) -> SessionRecord {
        r.paid = true;
        r
    }

    /// Statistiche dell'intervallo predefinito (ultimi 3 mesi) a `today`.
    fn default_stats(recs: &[SessionRecord], today: &str) -> PatientStats {
        let (f, t) = default_range(d(today));
        compute(recs, d(today), f, t)
    }

    #[test]
    fn default_range_is_three_months() {
        assert_eq!(default_range(d("2026-11-18")), (d("2026-08-18"), d("2026-11-18")));
        assert_eq!(default_range(d("2026-05-31")).0, d("2026-02-28"));
        assert_eq!(default_range(d("2026-01-15")).0, d("2025-10-15"));
    }

    #[test]
    fn empty_stats_are_zero_filled() {
        let s = default_stats(&[], "2026-11-18");
        assert_eq!(s.total_sessions, 0);
        assert_eq!(s.per_day.len(), 93);
        assert_eq!(s.per_week.len(), 14);
        assert_eq!(s.per_month.len(), 4);
        assert_eq!(s.average_seconds, None);
        assert_eq!(s.total_cents_to_date, 0);
    }

    #[test]
    fn only_sessions_in_range_count() {
        let recs = [rec("2026-07-01", Some(50.0), Some(6000)), rec("2026-09-10", Some(50.0), Some(6000))];
        let s = default_stats(&recs, "2026-11-18");
        assert_eq!(s.total_sessions, 1);
        assert_eq!(s.total_cents_to_date, 6000);
    }

    #[test]
    fn totals_average_price_and_paid() {
        let recs = [
            paid(rec("2026-11-04", Some(50.0), Some(6000))),
            rec("2026-11-11", Some(60.0), Some(6000)),
            rec("2026-11-18", None, None),
        ];
        let s = default_stats(&recs, "2026-11-18");
        assert_eq!(s.total_sessions, 3);
        assert_eq!(s.sessions_with_duration, 2);
        assert!((s.average_seconds.unwrap() - 55.0 * 60.0).abs() < 1e-6);
        assert_eq!(s.longest_seconds, Some(3600.0));
        assert_eq!(s.total_cents_to_date, 12000);
        assert_eq!(s.paid_cents_to_date, 6000);
        assert_eq!((s.priced_sessions, s.unpriced_sessions), (2, 1));
        let nov = s.per_month.last().unwrap();
        assert_eq!((nov.label.as_str(), nov.cents, nov.paid_cents), ("2026-11", 12000, 6000));
    }

    #[test]
    fn future_sessions_do_not_count_in_total_to_date() {
        let recs = [rec("2026-11-10", Some(50.0), Some(5000)), rec("2026-11-25", Some(50.0), Some(5000))];
        let s = compute(&recs, d("2026-11-18"), d("2026-11-01"), d("2026-11-30"));
        assert_eq!(s.total_cents_to_date, 5000);
        assert_eq!(s.future_sessions, 1);
    }

    #[test]
    fn months_cover_the_range_with_zero_months() {
        let recs = [rec("2026-08-20", Some(45.0), Some(5000)), rec("2026-11-03", Some(45.0), Some(5000)), rec("2026-11-10", Some(45.0), Some(5000))];
        let s = compute(&recs, d("2026-11-18"), d("2026-08-01"), d("2026-11-30"));
        let labels: Vec<_> = s.per_month.iter().map(|m| (m.label.as_str(), m.count, m.cents)).collect();
        assert_eq!(labels, vec![("2026-08", 1, 5000), ("2026-09", 0, 0), ("2026-10", 0, 0), ("2026-11", 2, 10000)]);
    }

    #[test]
    fn year_boundary_months() {
        let recs = [rec("2025-12-15", Some(30.0), None), rec("2026-01-05", Some(30.0), None)];
        let s = compute(&recs, d("2026-01-20"), d("2025-12-01"), d("2026-01-31"));
        let labels: Vec<_> = s.per_month.iter().map(|m| m.label.as_str()).collect();
        assert_eq!(labels, vec!["2025-12", "2026-01"]);
    }

    #[test]
    fn weeks_start_on_monday_and_days_cover_range() {
        // 2026-11-16 è lunedì; 2026-11-22 è domenica
        let recs = [rec("2026-11-16", Some(50.0), None), rec("2026-11-22", Some(50.0), None), rec("2026-11-23", Some(50.0), None)];
        let s = compute(&recs, d("2026-11-23"), d("2026-11-09"), d("2026-11-23"));
        assert_eq!(s.per_week.len(), 3);
        assert_eq!(s.per_week[0].label, "2026-11-09");
        assert_eq!((s.per_week[1].label.as_str(), s.per_week[1].count), ("2026-11-16", 2));
        assert_eq!((s.per_week[2].label.as_str(), s.per_week[2].count), ("2026-11-23", 1));
        assert_eq!(s.per_day.len(), 15);
        assert_eq!(s.per_day.first().unwrap().label, "2026-11-09");
        assert_eq!(s.per_day.last().unwrap().label, "2026-11-23");
    }

    #[test]
    fn long_ranges_skip_day_and_week_charts() {
        let s = compute(&[rec("2026-03-01", Some(50.0), None)], d("2026-11-18"), d("2024-01-01"), d("2026-12-31"));
        assert!(s.per_day.is_empty());
        assert!(s.per_week.is_empty());
        assert_eq!(s.per_month.len(), 36);
        assert_eq!(s.total_sessions, 1);
    }

    #[test]
    fn swapped_range_is_fixed() {
        let s = compute(&[rec("2026-11-10", None, None)], d("2026-11-18"), d("2026-11-30"), d("2026-11-01"));
        assert_eq!((s.range_from.as_str(), s.range_to.as_str(), s.total_sessions), ("2026-11-01", "2026-11-30", 1));
    }

    #[test]
    fn length_buckets_cover_ranges() {
        let recs = [
            rec("2026-11-01", Some(10.0), None),
            rec("2026-11-02", Some(30.0), None),
            rec("2026-11-03", Some(50.0), None),
            rec("2026-11-04", Some(60.0), None),
            rec("2026-11-05", Some(120.0), None),
            rec("2026-11-06", None, None),
        ];
        let s = default_stats(&recs, "2026-11-18");
        let counts: Vec<_> = s.length_buckets.iter().map(|b| (b.id.as_str(), b.count)).collect();
        assert_eq!(counts, vec![("lt30", 1), ("m30_44", 1), ("m45_59", 1), ("m60_89", 1), ("ge90", 1), ("unknown", 1)]);
    }
}
