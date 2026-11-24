-- Momenti importanti di una seduta secondo l'AI: citazione verificata sul testo, con minutaggio
CREATE TABLE IF NOT EXISTS session_highlights (
    id TEXT PRIMARY KEY,
    meeting_id TEXT NOT NULL,
    seconds REAL,
    quote TEXT NOT NULL,
    note TEXT NOT NULL,
    created_at TEXT NOT NULL,
    FOREIGN KEY (meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_session_highlights_meeting ON session_highlights(meeting_id);

-- Sedute già analizzate (anche se non hanno dato alcun momento importante)
CREATE TABLE IF NOT EXISTS highlight_runs (
    meeting_id TEXT PRIMARY KEY,
    analyzed_at TEXT NOT NULL,
    FOREIGN KEY (meeting_id) REFERENCES meetings(id) ON DELETE CASCADE
);
