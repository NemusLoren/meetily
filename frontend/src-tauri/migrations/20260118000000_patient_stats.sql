-- Giorno e ora abituali come valori indicizzabili (non più testo libero), prezzi e statistiche.
-- Giorno della settimana: 1 = lunedì ... 7 = domenica. Ora nel formato HH:MM.
ALTER TABLE patients ADD COLUMN usual_weekday INTEGER;
ALTER TABLE patients ADD COLUMN usual_time TEXT;
-- Prezzo predefinito di una seduta, in centesimi di euro
ALTER TABLE patients ADD COLUMN default_price_cents INTEGER;
-- Prezzo della singola seduta (NULL = vale quello predefinito del paziente)
ALTER TABLE meetings ADD COLUMN price_cents INTEGER;
CREATE INDEX IF NOT EXISTS idx_patients_usual_slot ON patients(usual_weekday, usual_time);
CREATE INDEX IF NOT EXISTS idx_meetings_patient_day ON meetings(patient_id, session_date);
