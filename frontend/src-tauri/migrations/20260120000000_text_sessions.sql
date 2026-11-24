-- Sedute solo testo: nessun audio né trascrizione automatica, solo appunti scritti a mano.
-- Il testo sta in una riga di `transcripts`, così il riassunto AI funziona come per le altre sedute.
ALTER TABLE meetings ADD COLUMN text_only INTEGER NOT NULL DEFAULT 0;
