import { invoke } from '@tauri-apps/api/core';
import { getLocale, t } from '@/i18n';

export interface SessionItem {
  id: string;
  title: string;
  createdAt: string;
  /** Durata ricavata dalla trascrizione, se disponibile */
  durationSeconds: number | null;
  /** Prezzo scelto per questa seduta (centesimi); null = vale il predefinito */
  priceCents: number | null;
  /** Prezzo che conta: della seduta, altrimenti predefinito del paziente */
  effectivePriceCents: number | null;
  /** Seduta segnata come pagata */
  paid: boolean;
}

export interface SessionDay {
  /** Giorno ISO AAAA-MM-GG */
  date: string;
  sessions: SessionItem[];
}

export interface PatientFolder {
  id: string;
  name: string;
  notes: string | null;
  archived: boolean;
  protected: boolean;
  /** Protetta e non ancora sbloccata in questa sessione: giorni e sedute non vengono restituiti. */
  locked: boolean;
  sessionCount: number;
  days: SessionDay[];
}

/** Scheda completa del paziente (si legge solo a cartella aperta). */
export interface PatientProfile {
  id: string;
  name: string;
  notes: string | null;
  email: string | null;
  phone: string | null;
  /** Testo libero delle versioni precedenti (solo come promemoria) */
  usualSchedule: string | null;
  /** Giorno abituale: 1 = lunedì ... 7 = domenica */
  usualWeekday: number | null;
  /** Ora abituale HH:MM */
  usualTime: string | null;
  /** Prezzo predefinito di una seduta, in centesimi */
  defaultPriceCents: number | null;
  /** Blocchi dell'editor in JSON */
  clinicalNotes: string | null;
  aiPrompt: string | null;
  aiRecap: string | null;
  aiRecapAt: string | null;
  aiRecapCount: number | null;
  /** Riassunto automatico: null = predefinito (acceso) */
  aiAutoSummary: boolean | null;
  aiSummaryProvider: string | null;
  aiSummaryModel: string | null;
  /** Precisione di trascrizione scelta per il paziente; null = scelta generale */
  transcriptionQuality: 'max' | 'medium' | 'realtime' | null;
  /** Modello di riassunto predefinito (es. colloquio iniziale); null = quello generale */
  aiTemplate: string | null;
  /** Orientamento clinico: null = quello delle impostazioni generali, 'none' = nessuno */
  aiApproach: string | null;
}

export interface Highlight {
  id: string;
  meetingId: string;
  meetingTitle: string;
  day: string;
  seconds: number | null;
  quote: string;
  note: string;
}

export interface ExportOptions {
  details: boolean;
  notes: boolean;
  recap: boolean;
  summaries: boolean;
  transcripts: boolean;
}

export interface AiOptions {
  prompt: string;
  autoSummary: boolean | null;
  summaryProvider: string | null;
  summaryModel: string | null;
  transcriptionQuality: 'max' | 'medium' | 'realtime' | null;
  template: string | null;
  approach: string | null;
}

export interface MeetingAiSettings {
  autoSummary: boolean | null;
  summaryProvider: string | null;
  summaryModel: string | null;
  template: string | null;
  approach: string | null;
}

export interface RecapResult {
  recap: string;
  recapAt: string;
  count: number;
}

export interface PatientsTree {
  patients: PatientFolder[];
  /** Voce virtuale "Senza paziente" */
  unassigned: SessionDay[];
  unassignedCount: number;
}

/** Chiavi di sessionStorage con la scelta fatta prima della registrazione. */
export const RECORDING_PATIENT_KEY = 'recording_patient_id';
export const RECORDING_DATE_KEY = 'recording_session_date';
export const RECORDING_PATIENT_EVENT = 'recording-patient-changed';

/** Giorno locale di oggi in formato ISO AAAA-MM-GG. */
export function todayIso(): string {
  const d = new Date();
  const mm = String(d.getMonth() + 1).padStart(2, '0');
  const dd = String(d.getDate()).padStart(2, '0');
  return `${d.getFullYear()}-${mm}-${dd}`;
}

/** Data ISO leggibile (es. "lunedì 9 marzo 2026"); se non valida restituisce il testo originale. */
export function formatDay(iso: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  if (!m) return iso;
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
}

export function readRecordingChoice(): { patientId: string | null; sessionDate: string } {
  try {
    return {
      patientId: sessionStorage.getItem(RECORDING_PATIENT_KEY) || null,
      sessionDate: sessionStorage.getItem(RECORDING_DATE_KEY) || todayIso(),
    };
  } catch {
    return { patientId: null, sessionDate: todayIso() };
  }
}

export function writeRecordingChoice(patientId: string | null, sessionDate: string | null) {
  try {
    if (patientId) sessionStorage.setItem(RECORDING_PATIENT_KEY, patientId);
    else sessionStorage.removeItem(RECORDING_PATIENT_KEY);
    if (sessionDate) sessionStorage.setItem(RECORDING_DATE_KEY, sessionDate);
    else sessionStorage.removeItem(RECORDING_DATE_KEY);
  } catch {
    // sessionStorage non disponibile: si salva senza paziente
  }
  window.dispatchEvent(new CustomEvent(RECORDING_PATIENT_EVENT));
}

/** Messaggio leggibile da un errore dei comandi pazienti. */
export function patientErrorMessage(error: unknown): string {
  const raw = typeof error === 'string' ? error : error instanceof Error ? error.message : '';
  if (raw === 'PATIENT_LOCKED') return t("This folder is locked. Unlock it with its password first.");
  if (raw === 'WRONG_PASSWORD') return t("Wrong password.");
  if (raw === 'RECAP_BUSY') return t("Another recap is already being generated. Wait for it to finish.");
  if (raw === 'NO_SESSIONS') return t("This patient has no sessions yet.");
  if (raw === 'NO_CONTENT') return t("The sessions have no summary or transcript to use yet.");
  return raw || t('Operation failed. Please try again.');
}

export const MIN_PATIENT_PASSWORD_LENGTH = 8;

export const patientService = {
  list: (includeArchived = false) => invoke<PatientsTree>('patients_list', { includeArchived }),
  create: (name: string, notes?: string | null) =>
    invoke<{ id: string; name: string }>('patient_create', { name, notes: notes ?? null }),
  update: (id: string, name: string, notes?: string | null) =>
    invoke<void>('patient_update', { id, name, notes: notes ?? null }),
  setArchived: (id: string, archived: boolean) => invoke<void>('patient_set_archived', { id, archived }),
  remove: (id: string) => invoke<{ movedSessions: number }>('patient_delete', { id }),
  setPassword: (id: string, newPassword: string, currentPassword?: string | null) =>
    invoke<boolean>('patient_set_password', { id, newPassword, currentPassword: currentPassword ?? null }),
  removePassword: (id: string, password: string) => invoke<boolean>('patient_remove_password', { id, password }),
  unlock: (id: string, password: string) => invoke<boolean>('patient_unlock', { id, password }),
  lock: (id: string) => invoke<void>('patient_lock', { id }),
  getProfile: (id: string) => invoke<PatientProfile>('patient_get_profile', { id }),
  updateDetails: (
    id: string,
    d: { email: string; phone: string; usualWeekday: number | null; usualTime: string | null; defaultPriceCents: number | null; notes: string },
  ) =>
    invoke<void>('patient_update_details', {
      id,
      email: d.email,
      phone: d.phone,
      usualWeekday: d.usualWeekday,
      usualTime: d.usualTime,
      defaultPriceCents: d.defaultPriceCents,
      notes: d.notes,
    }),
  setMeetingPrice: (meetingId: string, priceCents: number | null) =>
    invoke<void>('meeting_set_price', { meetingId, priceCents }),
  stats: (id: string, range?: DateRange) => invoke<PatientStats>('patient_stats', { id, from: range?.from ?? null, to: range?.to ?? null }),
  statsOverview: (range?: DateRange) => invoke<StatsOverview>('stats_overview', { from: range?.from ?? null, to: range?.to ?? null }),
  setMeetingPaid: (meetingId: string, paid: boolean) => invoke<void>('meeting_set_paid', { meetingId, paid }),
  highlights: (id: string) => invoke<Highlight[]>('patient_highlights_list', { id }),
  deleteHighlight: (id: string, highlightId: string) => invoke<void>('patient_highlight_delete', { id, highlightId }),
  generateHighlights: (id: string, provider: string, model: string, approachPrompt: string | null, all: boolean) =>
    invoke<{ analyzed: number; added: number; failed: number }>('patient_highlights_generate', { id, provider, model, approachPrompt, all }),
  exportMeetingWord: (meetingId: string, summary: boolean, transcript: boolean) =>
    invoke<string | null>('meeting_export_word', { meetingId, summary, transcript }),
  exportStatement: (id: string, range: DateRange) => invoke<string | null>('patient_export_statement', { id, from: range.from, to: range.to }),
  /** Chiede dove salvare e scrive il documento Word. Restituisce il percorso, o null se si annulla. */
  exportWord: (id: string, options: ExportOptions) => invoke<string | null>('patient_export_word', { id, options }),
  setAiOptions: (id: string, o: AiOptions) =>
    invoke<void>('patient_set_ai_options', {
      id,
      prompt: o.prompt,
      autoSummary: o.autoSummary,
      summaryProvider: o.summaryProvider,
      summaryModel: o.summaryModel,
      transcriptionQuality: o.transcriptionQuality,
      template: o.template,
      approach: o.approach,
    }),
  createTextSession: (title: string, patientId: string | null, sessionDate: string | null) =>
    invoke<string>('text_session_create', { title, patientId, sessionDate }),
  getSessionText: (meetingId: string) => invoke<string | null>('text_session_get', { meetingId }),
  setSessionText: (meetingId: string, text: string) => invoke<void>('text_session_set', { meetingId, text }),
  meetingAiSettings: (meetingId: string) => invoke<MeetingAiSettings>('meeting_patient_ai_settings', { meetingId }),
  setClinicalNotes: (id: string, notes: string | null) => invoke<void>('patient_set_clinical_notes', { id, notes }),
  setAiPrompt: (id: string, prompt: string | null) => invoke<void>('patient_set_ai_prompt', { id, prompt }),
  aiRecap: (id: string, count: number, provider: string, model: string, approachPrompt: string | null = null) =>
    invoke<RecapResult>('patient_ai_recap', { id, count, provider, model, approachPrompt }),
  meetingAiPrompt: (meetingId: string) => invoke<string | null>('meeting_patient_ai_prompt', { meetingId }),
  assignMeeting: (meetingId: string, patientId: string | null, sessionDate?: string | null) =>
    invoke<void>('meeting_assign_patient', { meetingId, patientId, sessionDate: sessionDate ?? null }),
};

/** Giorni della settimana, 1 = lunedì ... 7 = domenica. */
export function weekdayName(day: number): string {
  const names = [
    t("Monday"), t("Tuesday"), t("Wednesday"), t("Thursday"), t("Friday"), t("Saturday"), t("Sunday"),
  ];
  return names[day - 1] ?? '';
}

/** "Mercoledì, ore 13:00" a partire dai due valori; vuoto se mancano entrambi. */
export function formatUsualSlot(weekday: number | null, time: string | null): string {
  const parts = [] as string[];
  if (weekday) parts.push(weekdayName(weekday));
  if (time) parts.push(t("at {time}", { time }));
  return parts.join(', ');
}

/** Orari proponibili: ogni 15 minuti dalle 06:00 alle 23:45. */
export const TIME_OPTIONS: string[] = (() => {
  const out: string[] = [];
  for (let h = 6; h < 24; h++) for (const m of [0, 15, 30, 45]) out.push(`${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`);
  return out;
})();

/** Intervallo di date (AAAA-MM-GG, estremi inclusi). */
export interface DateRange {
  from: string;
  to: string;
}

export interface PeriodStat {
  label: string;
  count: number;
  seconds: number;
  cents: number;
  paidCents: number;
}

export interface PatientStats {
  totalSessions: number;
  sessionsWithDuration: number;
  totalSeconds: number;
  averageSeconds: number | null;
  longestSeconds: number | null;
  firstSession: string | null;
  lastSession: string | null;
  totalCentsToDate: number;
  paidCentsToDate: number;
  pricedSessions: number;
  unpricedSessions: number;
  futureSessions: number;
  rangeFrom: string;
  rangeTo: string;
  perDay: PeriodStat[];
  perWeek: PeriodStat[];
  perMonth: PeriodStat[];
  lengthBuckets: { id: string; count: number }[];
}

export interface PatientStatsRow {
  id: string;
  name: string;
  archived: boolean;
  locked: boolean;
  totalSessions: number;
  last30Days: number;
  totalSeconds: number;
  totalCentsToDate: number;
  paidCentsToDate: number;
}

export interface StatsOverview {
  patients: PatientStatsRow[];
  combined: PatientStats;
}

/** Titolo della seduta con la data sempre visibile: se il titolo non ne contiene già una, la si aggiunge davanti. */
export function sessionDisplayTitle(title: string, dayIso: string): string {
  if (/\d{1,2}[_./-]\d{1,2}[_./-]\d{2,4}/.test(title)) return title;
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(dayIso);
  if (!m) return title;
  return `${m[3]}/${m[2]}/${m[1]} · ${title}`;
}

/** Titolo predefinito di una seduta: "Appuntamento GG_MM_AA_HH_MM_SS" (come per le registrazioni). */
export function defaultSessionTitle(d: Date = new Date()): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `Appuntamento ${p(d.getDate())}_${p(d.getMonth() + 1)}_${String(d.getFullYear()).slice(-2)}_${p(d.getHours())}_${p(d.getMinutes())}_${p(d.getSeconds())}`;
}

/** Importo in euro (es. "60,00 €"). */
export function formatEuro(cents: number): string {
  return new Intl.NumberFormat(getLocale() === 'it' ? 'it-IT' : 'en-GB', { style: 'currency', currency: 'EUR' }).format(cents / 100);
}

/** Durata breve: "52 min" oppure "1 h 05". */
export function formatDuration(seconds: number | null | undefined): string {
  if (seconds == null || !Number.isFinite(seconds) || seconds <= 0) return '–';
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return t("{n} min", { n: minutes });
  return t("{h} h {m}", { h: Math.floor(minutes / 60), m: String(minutes % 60).padStart(2, '0') });
}

/** Legge un importo scritto dall'utente ("60", "60,50", "€ 60.5"): centesimi, null se vuoto, undefined se non valido. */
export function parsePriceToCents(text: string): number | null | undefined {
  const cleaned = text.replace(/[€\s]/g, '').replace(',', '.');
  if (cleaned === '') return null;
  if (!/^\d+(\.\d{0,2})?$/.test(cleaned)) return undefined;
  const cents = Math.round(Number(cleaned) * 100);
  return cents <= 10_000_000 ? cents : undefined;
}

/** Importo per un campo di testo ("60,50"), vuoto se non c'è. */
export function centsToInput(cents: number | null | undefined): string {
  if (cents == null) return '';
  return (cents / 100).toFixed(2).replace('.', ',').replace(/,00$/, '');
}
