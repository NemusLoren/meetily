-- Seduta pagata (0/1), per i totali pagati e da pagare nelle statistiche
ALTER TABLE meetings ADD COLUMN paid INTEGER NOT NULL DEFAULT 0;
-- Impostazioni AI per paziente.
-- Riassunto automatico: NULL = predefinito (acceso), 0 = spento, 1 = acceso
ALTER TABLE patients ADD COLUMN ai_auto_summary INTEGER;
-- Modello di riassunto preferito per questo paziente (NULL = quello delle impostazioni generali)
ALTER TABLE patients ADD COLUMN ai_summary_provider TEXT;
ALTER TABLE patients ADD COLUMN ai_summary_model TEXT;
-- Precisione della trascrizione: max | medium | realtime (NULL = scelta generale)
ALTER TABLE patients ADD COLUMN transcription_quality TEXT;
