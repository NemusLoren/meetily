import { t } from '@/i18n';
import type { DateRange } from '@/services/patientService';

export type RangePresetId = 'last3m' | 'thisMonth' | 'thisQuarter' | 'lastQuarter' | 'thisYear' | 'lastYear' | 'all';

const pad = (n: number) => String(n).padStart(2, '0');

export function toIso(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** Intervallo di un preset, riferito a `today`. */
export function presetRange(id: RangePresetId, today: Date = new Date()): DateRange {
  const y = today.getFullYear();
  const m = today.getMonth();
  switch (id) {
    case 'thisMonth':
      return { from: toIso(new Date(y, m, 1)), to: toIso(new Date(y, m + 1, 0)) };
    case 'thisQuarter': {
      const q = Math.floor(m / 3) * 3;
      return { from: toIso(new Date(y, q, 1)), to: toIso(new Date(y, q + 3, 0)) };
    }
    case 'lastQuarter': {
      const q = Math.floor(m / 3) * 3 - 3;
      return { from: toIso(new Date(y, q, 1)), to: toIso(new Date(y, q + 3, 0)) };
    }
    case 'thisYear':
      return { from: `${y}-01-01`, to: `${y}-12-31` };
    case 'lastYear':
      return { from: `${y - 1}-01-01`, to: `${y - 1}-12-31` };
    case 'all':
      return { from: '2000-01-01', to: toIso(today) };
    default: {
      // ultimi 3 mesi: dallo stesso giorno di tre mesi fa (o fine mese) a oggi
      const from = new Date(y, m - 3, 1);
      const last = new Date(from.getFullYear(), from.getMonth() + 1, 0).getDate();
      from.setDate(Math.min(today.getDate(), last));
      return { from: toIso(from), to: toIso(today) };
    }
  }
}

export function presetLabel(id: RangePresetId): string {
  switch (id) {
    case 'last3m': return t("Last 3 months");
    case 'thisMonth': return t("This month");
    case 'thisQuarter': return t("This quarter");
    case 'lastQuarter': return t("Last quarter");
    case 'thisYear': return t("This year");
    case 'lastYear': return t("Last year");
    default: return t("All time");
  }
}

export const RANGE_PRESETS: RangePresetId[] = ['last3m', 'thisMonth', 'thisQuarter', 'lastQuarter', 'thisYear', 'lastYear', 'all'];

/** Il preset che coincide con l'intervallo, se c'è. */
export function matchingPreset(range: DateRange): RangePresetId | null {
  return RANGE_PRESETS.find((id) => {
    const r = presetRange(id);
    return r.from === range.from && r.to === range.to;
  }) ?? null;
}
