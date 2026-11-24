-- Scheda del paziente: dettagli, note libere, impostazioni AI e ultimo riepilogo.
-- Tutte le colonne sono facoltative: i pazienti esistenti restano validi senza modifiche.
ALTER TABLE patients ADD COLUMN email TEXT;
ALTER TABLE patients ADD COLUMN phone TEXT;
-- Testo libero, ad esempio "Mercoledì, ore 13.00"
ALTER TABLE patients ADD COLUMN usual_schedule TEXT;
-- Note con formattazione (grassetto, corsivo, sottolineato): blocchi dell'editor, in JSON
ALTER TABLE patients ADD COLUMN clinical_notes TEXT;
-- Istruzioni personalizzate per l'AI su questo caso
ALTER TABLE patients ADD COLUMN ai_prompt TEXT;
-- Ultimo riepilogo AI delle sedute (Markdown), con data e numero di sedute usate
ALTER TABLE patients ADD COLUMN ai_recap TEXT;
ALTER TABLE patients ADD COLUMN ai_recap_at TEXT;
ALTER TABLE patients ADD COLUMN ai_recap_count INTEGER;
