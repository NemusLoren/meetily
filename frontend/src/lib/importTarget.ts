/** Paziente e giorno a cui assegnare il prossimo audio importato (impostato dalla scheda del paziente). */
let target: { patientId: string | null; day: string | null } | null = null;

export function setImportTarget(patientId: string | null, day: string | null) {
  target = { patientId, day };
}

export function clearImportTarget() {
  target = null;
}

/** Legge e azzera: vale una sola volta. */
export function takeImportTarget() {
  const current = target;
  target = null;
  return current;
}
