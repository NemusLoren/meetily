//! Esportazione di una cartella paziente in un documento Word (.docx): dati, appunti, riepilogo AI e,
//! seduta per seduta, riassunto e trascrizione (o testo scritto a mano).
//!
//! Il file viene scritto dove sceglie la persona e NON è cifrato: contiene dati clinici. Il documento
//! .docx è costruito qui (un archivio ZIP con pochi file XML), senza servizi esterni.

use crate::database::repositories::patient::PatientsRepository;
use crate::database::repositories::summary::SummaryProcessesRepository;
use crate::patient_recap::summary_plain_text;
use crate::patients::{ensure_open, PatientLockState};
use crate::state::AppState;
use serde::Deserialize;
use sqlx::SqlitePool;
use std::io::Write;
use tauri::{AppHandle, Runtime, State};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    pub details: bool,
    pub notes: bool,
    pub recap: bool,
    pub summaries: bool,
    pub transcripts: bool,
}

// ---------- Costruzione del documento ----------

/// Toglie i caratteri che l'XML non ammette e fa l'escape di quelli speciali.
fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
            c => out.push(c),
        }
    }
    out
}

fn run(text: &str, bold: bool, italic: bool) -> String {
    let mut props = String::new();
    if bold {
        props.push_str("<w:b/>");
    }
    if italic {
        props.push_str("<w:i/>");
    }
    let rpr = if props.is_empty() { String::new() } else { format!("<w:rPr>{props}</w:rPr>") };
    format!("<w:r>{rpr}<w:t xml:space=\"preserve\">{}</w:t></w:r>", xml_escape(text))
}

/// Testo con `**grassetto**` e `*corsivo*` in una sequenza di "run" Word.
fn inline_runs(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(stripped) = rest.strip_prefix("**") {
            if let Some(end) = stripped.find("**") {
                out.push_str(&run(&stripped[..end], true, false));
                rest = &stripped[end + 2..];
                continue;
            }
        }
        if let Some(stripped) = rest.strip_prefix('*') {
            if !stripped.starts_with(' ') {
                if let Some(end) = stripped.find('*') {
                    out.push_str(&run(&stripped[..end], false, true));
                    rest = &stripped[end + 1..];
                    continue;
                }
            }
        }
        // testo fino al prossimo asterisco (almeno un carattere, per avanzare sempre)
        let first = rest.chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        let next = rest[first..].find('*').map(|i| i + first).unwrap_or(rest.len());
        out.push_str(&run(&rest[..next], false, false));
        rest = &rest[next..];
    }
    out
}

#[derive(Default)]
pub(crate) struct DocBuilder {
    body: String,
}

impl DocBuilder {
    fn title(&mut self, text: &str) {
        self.body.push_str(&format!("<w:p><w:pPr><w:pStyle w:val=\"Title\"/></w:pPr>{}</w:p>", run(text, false, false)));
    }
    fn heading(&mut self, level: u8, text: &str) {
        let level = level.clamp(1, 3);
        self.body.push_str(&format!(
            "<w:p><w:pPr><w:pStyle w:val=\"Heading{level}\"/></w:pPr>{}</w:p>",
            run(text, false, false)
        ));
    }
    fn paragraph(&mut self, text: &str) {
        self.body.push_str(&format!("<w:p>{}</w:p>", inline_runs(text)));
    }
    fn plain_paragraph(&mut self, text: &str) {
        self.body.push_str(&format!("<w:p>{}</w:p>", run(text, false, false)));
    }
    fn muted(&mut self, text: &str) {
        self.body.push_str(&format!(
            "<w:p><w:r><w:rPr><w:i/><w:color w:val=\"666666\"/></w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
            xml_escape(text)
        ));
    }
    fn bullet(&mut self, text: &str) {
        self.body.push_str(&format!(
            "<w:p><w:pPr><w:ind w:left=\"567\" w:hanging=\"283\"/></w:pPr>{}{}</w:p>",
            run("•\u{00A0}\u{00A0}", false, false),
            inline_runs(text)
        ));
    }
    /// Tabella con bordi sottili. La prima riga è l'intestazione; `right` indica le colonne allineate a destra.
    fn table(&mut self, rows: &[Vec<String>], right: &[usize], bold_last: bool) {
        if rows.is_empty() {
            return;
        }
        let border = "<w:tblBorders><w:top w:val=\"single\" w:sz=\"4\" w:color=\"BBBBBB\"/><w:left w:val=\"single\" w:sz=\"4\" w:color=\"BBBBBB\"/><w:bottom w:val=\"single\" w:sz=\"4\" w:color=\"BBBBBB\"/><w:right w:val=\"single\" w:sz=\"4\" w:color=\"BBBBBB\"/><w:insideH w:val=\"single\" w:sz=\"4\" w:color=\"BBBBBB\"/><w:insideV w:val=\"single\" w:sz=\"4\" w:color=\"BBBBBB\"/></w:tblBorders>";
        let mut xml = format!("<w:tbl><w:tblPr><w:tblW w:w=\"5000\" w:type=\"pct\"/>{border}<w:tblCellMar><w:left w:w=\"100\" w:type=\"dxa\"/><w:right w:w=\"100\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>");
        for (i, row) in rows.iter().enumerate() {
            xml.push_str("<w:tr>");
            let bold = i == 0 || (bold_last && i == rows.len() - 1);
            for (c, cell) in row.iter().enumerate() {
                let jc = if right.contains(&c) { "<w:jc w:val=\"right\"/>" } else { "" };
                let shade = if i == 0 { "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"EEEEEE\"/>" } else { "" };
                xml.push_str(&format!(
                    "<w:tc><w:tcPr>{shade}</w:tcPr><w:p><w:pPr><w:spacing w:before=\"40\" w:after=\"40\"/>{jc}</w:pPr>{}</w:p></w:tc>",
                    run(cell, bold, false)
                ));
            }
            xml.push_str("</w:tr>");
        }
        xml.push_str("</w:tbl><w:p/>");
        self.body.push_str(&xml);
    }
    fn page_break(&mut self) {
        self.body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>");
    }

    /// Testo scritto in Markdown semplice: titoli `#`, elenchi `-`/`*`, grassetto e corsivo.
    pub(crate) fn markdown(&mut self, md: &str, base_level: u8) {
        for raw in md.lines() {
            let line = raw.trim_end();
            let trimmed = line.trim_start();
            if trimmed.is_empty() {
                continue;
            }
            let hashes = trimmed.chars().take_while(|c| *c == '#').count();
            if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
                self.heading(base_level + (hashes as u8 - 1), trimmed[hashes..].trim());
            } else if let Some(item) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")) {
                self.bullet(item.trim());
            } else {
                self.paragraph(trimmed);
            }
        }
    }

    /// Testo semplice: ogni riga diventa un paragrafo, senza interpretare il Markdown.
    pub(crate) fn plain_text(&mut self, text: &str) {
        for line in text.lines() {
            let l = line.trim_end();
            if l.is_empty() {
                continue;
            }
            self.plain_paragraph(l);
        }
    }

    pub(crate) fn finish(self) -> Result<Vec<u8>, String> {
        let document = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>{}\
<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1417\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr>\
</w:body></w:document>",
            self.body
        );
        let content_types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
</Types>";
        let rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
</Relationships>";
        let doc_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
</Relationships>";
        let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:cs=\"Calibri\"/><w:sz w:val=\"22\"/><w:lang w:val=\"it-IT\"/></w:rPr></w:rPrDefault>\
<w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"276\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Title\"><w:name w:val=\"Title\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"200\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"44\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:keepNext/><w:spacing w:before=\"360\" w:after=\"120\"/><w:outlineLvl w:val=\"0\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"32\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading2\"><w:name w:val=\"heading 2\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:keepNext/><w:spacing w:before=\"280\" w:after=\"100\"/><w:outlineLvl w:val=\"1\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"26\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading3\"><w:name w:val=\"heading 3\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:keepNext/><w:spacing w:before=\"200\" w:after=\"80\"/><w:outlineLvl w:val=\"2\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"23\"/></w:rPr></w:style>\
</w:styles>";

        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            for (name, data) in [
                ("[Content_Types].xml", content_types.as_bytes()),
                ("_rels/.rels", rels.as_bytes()),
                ("word/document.xml", document.as_bytes()),
                ("word/_rels/document.xml.rels", doc_rels.as_bytes()),
                ("word/styles.xml", styles.as_bytes()),
            ] {
                zip.start_file(name, opts).map_err(|e| e.to_string())?;
                zip.write_all(data).map_err(|e| e.to_string())?;
            }
            zip.finish().map_err(|e| e.to_string())?;
        }
        Ok(buf.into_inner())
    }
}

// ---------- Contenuto ----------

/// `2026-11-18` → `18/11/2026`; altri formati restano com'erano.
fn italian_date(iso: &str) -> String {
    let parts: Vec<&str> = iso.split('-').collect();
    if parts.len() == 3 && parts[0].len() == 4 {
        format!("{}/{}/{}", parts[2], parts[1], parts[0])
    } else {
        iso.to_string()
    }
}

fn db_err<E>(_: E) -> String {
    "Errore del database.".to_string()
}

async fn summary_of(pool: &SqlitePool, meeting_id: &str) -> String {
    if let Ok(Some(process)) = SummaryProcessesRepository::get_summary_data_for_meeting(pool, meeting_id).await {
        if let Some(result) = process.result {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&result) {
                return summary_plain_text(&value);
            }
        }
    }
    String::new()
}

async fn transcript_of(pool: &SqlitePool, meeting_id: &str) -> Result<String, String> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT transcript FROM transcripts WHERE meeting_id = ? ORDER BY timestamp, id")
            .bind(meeting_id)
            .fetch_all(pool)
            .await
            .map_err(db_err)?;
    Ok(rows.into_iter().map(|r| r.0.trim().to_string()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n"))
}

#[derive(sqlx::FromRow)]
struct SessionHead {
    id: String,
    title: String,
    day: String,
    text_only: bool,
}

pub(crate) async fn build_document(
    pool: &SqlitePool,
    patient_id: &str,
    opts: &ExportOptions,
) -> Result<Vec<u8>, String> {
    let profile = PatientsRepository::get_profile(pool, patient_id)
        .await
        .map_err(db_err)?
        .ok_or_else(|| "Paziente non trovato.".to_string())?;

    let mut doc = DocBuilder::default();
    doc.title(&profile.name);
    doc.muted(&format!("Esportato il {}", italian_date(&chrono::Local::now().format("%Y-%m-%d").to_string())));

    if opts.details {
        let mut lines: Vec<String> = Vec::new();
        if let Some(n) = profile.notes.as_deref().filter(|n| !n.trim().is_empty()) {
            lines.push(format!("**Note:** {}", n.trim()));
        }
        if let Some(v) = profile.email.as_deref().filter(|v| !v.trim().is_empty()) {
            lines.push(format!("**Email:** {}", v.trim()));
        }
        if let Some(v) = profile.phone.as_deref().filter(|v| !v.trim().is_empty()) {
            lines.push(format!("**Telefono:** {}", v.trim()));
        }
        if !lines.is_empty() {
            doc.heading(1, "Dettagli");
            for l in lines {
                doc.paragraph(&l);
            }
        }
    }

    if opts.notes {
        if let Some(n) = profile.clinical_notes.as_deref().filter(|n| !n.trim().is_empty()) {
            doc.heading(1, "Appunti");
            doc.plain_text(n);
        }
    }

    if opts.recap {
        if let Some(r) = profile.ai_recap.as_deref().filter(|r| !r.trim().is_empty()) {
            doc.heading(1, "Riepilogo AI");
            if let Some(at) = profile.ai_recap_at.as_deref() {
                doc.muted(&format!("Bozza generata dall'AI il {}", italian_date(&at.chars().take(10).collect::<String>())));
            }
            doc.markdown(r, 2);
        }
    }

    if opts.summaries || opts.transcripts {
        let sessions: Vec<SessionHead> = sqlx::query_as(
            "SELECT id, title, COALESCE(session_date, substr(created_at, 1, 10)) AS day, text_only
             FROM meetings WHERE patient_id = ? ORDER BY day ASC, created_at ASC",
        )
        .bind(patient_id)
        .fetch_all(pool)
        .await
        .map_err(db_err)?;

        let mut wrote_any = false;
        for s in sessions {
            let summary = if opts.summaries { summary_of(pool, &s.id).await } else { String::new() };
            let transcript = if opts.transcripts { transcript_of(pool, &s.id).await? } else { String::new() };
            if summary.is_empty() && transcript.is_empty() {
                continue;
            }
            if !wrote_any {
                doc.page_break();
                doc.heading(1, "Sedute");
                wrote_any = true;
            }
            doc.heading(2, &format!("{} — {}", italian_date(&s.day), s.title.trim()));
            if !summary.is_empty() {
                doc.heading(3, "Riassunto");
                doc.markdown(&summary, 4);
            }
            if !transcript.is_empty() {
                doc.heading(3, if s.text_only { "Testo" } else { "Trascrizione" });
                doc.plain_text(&transcript);
            }
        }
        if !wrote_any {
            doc.muted("Nessuna seduta con riassunto o trascrizione da includere.");
        }
    }

    doc.finish()
}

/// Nome file proposto: `Cognome Nome.docx` senza caratteri non ammessi.
fn suggested_file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let clean = clean.trim();
    format!("{}.docx", if clean.is_empty() { "Paziente" } else { clean })
}

/// Una parte di documento mandata dall'interfaccia: titolo facoltativo e testo (Markdown o semplice).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSection {
    pub heading: Option<String>,
    pub markdown: Option<String>,
    pub text: Option<String>,
}

/// Limite prudente alla dimensione del testo di un singolo documento.
const MAX_EXPORT_CHARS: usize = 5_000_000;

/// Scrive in Word un testo già pronto (un riassunto, una trascrizione, un riepilogo...) dove sceglie la persona.
#[tauri::command]
pub async fn export_word_document<R: Runtime>(
    app: AppHandle<R>,
    title: String,
    sections: Vec<ExportSection>,
    suggested_name: String,
) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let total: usize = sections
        .iter()
        .map(|s| s.markdown.as_deref().map_or(0, str::len) + s.text.as_deref().map_or(0, str::len))
        .sum();
    if total > MAX_EXPORT_CHARS {
        return Err("Il testo è troppo lungo da esportare.".to_string());
    }
    let mut doc = DocBuilder::default();
    doc.title(title.trim());
    doc.muted(&format!("Esportato il {}", italian_date(&chrono::Local::now().format("%Y-%m-%d").to_string())));
    for s in &sections {
        if let Some(h) = s.heading.as_deref().filter(|h| !h.trim().is_empty()) {
            doc.heading(1, h.trim());
        }
        if let Some(md) = s.markdown.as_deref() {
            doc.markdown(md, 2);
        }
        if let Some(text) = s.text.as_deref() {
            doc.plain_text(text);
        }
    }
    let bytes = doc.finish()?;
    save_with_dialog(&app, &suggested_file_name(&suggested_name), bytes)
}

fn save_with_dialog<R: Runtime>(app: &AppHandle<R>, file_name: &str, bytes: Vec<u8>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let picked = app
        .dialog()
        .file()
        .set_file_name(file_name)
        .add_filter("Documento Word", &["docx"])
        .blocking_save_file();
    let Some(path) = picked else { return Ok(None) };
    let mut path = path.into_path().map_err(|_| "Percorso non valido.".to_string())?;
    if path.extension().map(|e| !e.eq_ignore_ascii_case("docx")).unwrap_or(true) {
        path.set_extension("docx");
    }
    std::fs::write(&path, bytes).map_err(|e| {
        log::warn!("Esportazione Word non riuscita: {e}");
        "Impossibile salvare il file. Controlla che la cartella sia scrivibile.".to_string()
    })?;
    Ok(Some(path.to_string_lossy().to_string()))
}

/// Chiede dove salvare e scrive il documento Word. Restituisce il percorso, o `None` se si annulla.
#[tauri::command]
pub async fn patient_export_word<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    lock: State<'_, PatientLockState>,
    id: String,
    options: ExportOptions,
) -> Result<Option<String>, String> {
    let pool = state.db_manager.pool();
    ensure_open(pool, &lock, &id).await?;
    let patient = PatientsRepository::get(pool, &id)
        .await
        .map_err(db_err)?
        .ok_or_else(|| "Paziente non trovato.".to_string())?;

    let bytes = build_document(pool, &id, &options).await?;

    save_with_dialog(&app, &suggested_file_name(&patient.name), bytes)
}

fn euro(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let c = cents.abs();
    format!("{sign}€ {},{:02}", c / 100, c % 100)
}

#[derive(sqlx::FromRow)]
struct StatementRow {
    day: String,
    title: String,
    price: Option<i64>,
    paid: bool,
}

/// Riepilogo delle sedute di un periodo con importi e pagato, pronto da stampare o inviare.
pub(crate) async fn build_statement(pool: &SqlitePool, patient_id: &str, from: &str, to: &str) -> Result<Vec<u8>, String> {
    let name = PatientsRepository::get(pool, patient_id)
        .await
        .map_err(db_err)?
        .ok_or_else(|| "Paziente non trovato.".to_string())?
        .name;
    let rows: Vec<StatementRow> = sqlx::query_as(
        "SELECT COALESCE(m.session_date, substr(m.created_at, 1, 10)) AS day, m.title AS title,
                p.default_price_cents AS price, m.paid AS paid
         FROM meetings m JOIN patients p ON p.id = m.patient_id
         WHERE m.patient_id = ? AND COALESCE(m.session_date, substr(m.created_at, 1, 10)) BETWEEN ? AND ?
         ORDER BY day ASC, m.created_at ASC",
    )
    .bind(patient_id)
    .bind(from)
    .bind(to)
    .fetch_all(pool)
    .await
    .map_err(db_err)?;

    let mut doc = DocBuilder::default();
    doc.title("Riepilogo sedute");
    doc.paragraph(&format!("**Paziente:** {name}"));
    doc.paragraph(&format!("**Periodo:** dal {} al {}", italian_date(from), italian_date(to)));
    doc.muted(&format!("Emesso il {}", italian_date(&chrono::Local::now().format("%Y-%m-%d").to_string())));
    if rows.is_empty() {
        doc.paragraph("Nessuna seduta nel periodo.");
        return doc.finish();
    }
    let mut table = vec![vec!["Data".to_string(), "Seduta".into(), "Importo".into(), "Pagato".into()]];
    let (mut total, mut paid_total, mut unpriced) = (0i64, 0i64, 0usize);
    for r in &rows {
        match r.price {
            Some(p) => {
                total += p;
                if r.paid {
                    paid_total += p;
                }
            }
            None => unpriced += 1,
        }
        table.push(vec![
            italian_date(&r.day),
            r.title.trim().to_string(),
            r.price.map(euro).unwrap_or_else(|| "—".into()),
            if r.paid { "Sì".into() } else { "No".into() },
        ]);
    }
    table.push(vec![format!("{} sedute", rows.len()), String::new(), euro(total), String::new()]);
    doc.table(&table, &[2], true);
    doc.paragraph(&format!("**Totale:** {}", euro(total)));
    doc.paragraph(&format!("**Già pagato:** {}", euro(paid_total)));
    doc.paragraph(&format!("**Da pagare:** {}", euro(total - paid_total)));
    if unpriced > 0 {
        doc.muted(&format!("{unpriced} sedute senza importo non sono incluse nei totali."));
    }
    doc.finish()
}

/// Esporta in Word il riassunto e/o la trascrizione di una seduta.
#[tauri::command]
pub async fn meeting_export_word<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    lock: State<'_, PatientLockState>,
    meeting_id: String,
    summary: bool,
    transcript: bool,
) -> Result<Option<String>, String> {
    let pool = state.db_manager.pool();
    crate::patients::ensure_meeting_open(pool, &lock, &meeting_id).await?;
    let head: Option<(String, String, bool)> = sqlx::query_as(
        "SELECT title, COALESCE(session_date, substr(created_at, 1, 10)), text_only FROM meetings WHERE id = ?",
    )
    .bind(&meeting_id)
    .fetch_optional(pool)
    .await
    .map_err(db_err)?;
    let (title, day, text_only) = head.ok_or_else(|| "Seduta non trovata.".to_string())?;

    let summary_text = if summary { summary_of(pool, &meeting_id).await } else { String::new() };
    let transcript_text = if transcript { transcript_of(pool, &meeting_id).await? } else { String::new() };
    if summary_text.is_empty() && transcript_text.is_empty() {
        return Err("NOTHING_TO_EXPORT".to_string());
    }

    let heading = format!("{} — {}", italian_date(&day), title.trim());
    let mut doc = DocBuilder::default();
    doc.title(&heading);
    doc.muted(&format!("Esportato il {}", italian_date(&chrono::Local::now().format("%Y-%m-%d").to_string())));
    if !summary_text.is_empty() {
        doc.heading(1, "Riassunto");
        doc.markdown(&summary_text, 2);
    }
    if !transcript_text.is_empty() {
        doc.heading(1, if text_only { "Testo" } else { "Trascrizione" });
        doc.plain_text(&transcript_text);
    }
    let bytes = doc.finish()?;
    save_with_dialog(&app, &suggested_file_name(&heading), bytes)
}

/// Crea il riepilogo del periodo `from`..`to` (date `AAAA-MM-GG`) e lo salva dove vuoi.
#[tauri::command]
pub async fn patient_export_statement<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    lock: State<'_, PatientLockState>,
    id: String,
    from: String,
    to: String,
) -> Result<Option<String>, String> {
    let pool = state.db_manager.pool();
    ensure_open(pool, &lock, &id).await?;
    let from = crate::database::repositories::patient::validate_session_date(&from)?;
    let to = crate::database::repositories::patient::validate_session_date(&to)?;
    let patient = PatientsRepository::get(pool, &id)
        .await
        .map_err(db_err)?
        .ok_or_else(|| "Paziente non trovato.".to_string())?;
    let bytes = build_statement(pool, &id, &from, &to).await?;
    save_with_dialog(&app, &suggested_file_name(&format!("Riepilogo {} {}", patient.name, from)), bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_xml_and_drops_control_characters() {
        assert_eq!(xml_escape("a<b>&\"\u{0001}c"), "a&lt;b&gt;&amp;&quot;c");
    }

    #[test]
    fn inline_markup_becomes_runs_without_losing_text() {
        let xml = inline_runs("uno **due** *tre* 2 * 3 quattro");
        assert!(xml.contains("<w:b/>"));
        assert!(xml.contains("<w:i/>"));
        for word in ["uno", "due", "tre", "quattro"] {
            assert!(xml.contains(word));
        }
        // un asterisco isolato non interrompe il testo né manda in loop
        assert!(inline_runs("*").contains("*"));
        assert!(inline_runs("**aperto").contains("aperto"));
    }

    #[test]
    fn markdown_headings_and_bullets() {
        let mut d = DocBuilder::default();
        d.markdown("# Titolo\n- punto uno\nTesto **forte**", 2);
        assert!(d.body.contains("Heading2"));
        assert!(d.body.contains("punto uno"));
        assert!(d.body.contains("<w:b/>"));
    }

    #[test]
    fn docx_is_a_zip_with_the_required_parts() {
        let mut d = DocBuilder::default();
        d.title("Mario Rossi");
        d.plain_text("riga uno\n\nriga due");
        let bytes = d.finish().unwrap();
        assert_eq!(&bytes[..2], b"PK");
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        for name in ["[Content_Types].xml", "_rels/.rels", "word/document.xml", "word/styles.xml"] {
            assert!(zip.by_name(name).is_ok(), "manca {name}");
        }
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut xml).unwrap();
        assert!(xml.contains("Mario Rossi") && xml.contains("riga due"));
    }

    /// Scrive un documento di prova nel percorso indicato da `DOCX_SAMPLE_OUT` (per aprirlo a mano in Word).
    #[test]
    #[ignore]
    fn writes_sample_document() {
        let Ok(path) = std::env::var("DOCX_SAMPLE_OUT") else { return };
        let mut d = DocBuilder::default();
        d.title("Paziente di prova");
        d.muted("Esportato il 20/11/2026");
        d.heading(1, "Sedute");
        d.heading(2, "18/11/2026 — Appuntamento");
        d.heading(3, "Riassunto");
        d.markdown("# Temi\n- ansia **lavorativa**\n- sonno *irregolare*\nTesto con àèìòù & <simboli>", 4);
        d.heading(3, "Trascrizione");
        d.plain_text("Buongiorno.\nCome sta?");
        std::fs::write(path, d.finish().unwrap()).unwrap();
    }

    #[test]
    fn euro_formats_cents() {
        assert_eq!(euro(6000), "€ 60,00");
        assert_eq!(euro(5), "€ 0,05");
        assert_eq!(euro(-150), "-€ 1,50");
    }

    #[test]
    fn table_has_rows_and_right_aligned_cells() {
        let mut d = DocBuilder::default();
        d.table(&[vec!["A".into(), "B".into()], vec!["1".into(), "2".into()]], &[1], false);
        assert_eq!(d.body.matches("<w:tr>").count(), 2);
        assert!(d.body.contains("w:jc w:val=\"right\""));
        assert!(d.finish().is_ok());
    }

    #[test]
    fn file_name_is_safe() {
        assert_eq!(suggested_file_name("Rossi/Mario"), "Rossi_Mario.docx");
        assert_eq!(suggested_file_name("  "), "Paziente.docx");
        assert_eq!(italian_date("2026-11-18"), "18/11/2026");
    }
}
