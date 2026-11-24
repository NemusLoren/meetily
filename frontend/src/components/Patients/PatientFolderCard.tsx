'use client';

import React from 'react';
import { Lock } from 'lucide-react';
import { formatDay, type PatientFolder } from '@/services/patientService';
import { t } from '@/i18n';

interface Props {
  name: string;
  /** Numero di sedute dentro la cartella. */
  sessionCount: number;
  /** Giorno ISO dell'ultima seduta (se la cartella è visibile). */
  lastDay?: string | null;
  protectedFolder?: boolean;
  locked?: boolean;
  archived?: boolean;
  /** Cartella virtuale "Senza paziente": colore neutro. */
  neutral?: boolean;
  onOpen: () => void;
}

/** Ultimo giorno di seduta di un paziente, o null se vuoto o bloccato. */
export function lastDayOf(patient: PatientFolder): string | null {
  return patient.days.length > 0 ? patient.days[0].date : null;
}

/** Cartellina: linguetta sopra, corpo sotto, lucchetto se protetta. */
export function PatientFolderCard({
  name,
  sessionCount,
  lastDay,
  protectedFolder = false,
  locked = false,
  archived = false,
  neutral = false,
  onOpen,
}: Props) {
  const tone = neutral
    ? 'bg-slate-100 group-hover:bg-slate-200 border-slate-200'
    : protectedFolder
      ? 'bg-sky-100 group-hover:bg-sky-200 border-sky-200'
      : 'bg-amber-100 group-hover:bg-amber-200 border-amber-200';
  const tab = neutral ? 'bg-slate-200 border-slate-200' : protectedFolder ? 'bg-sky-200 border-sky-200' : 'bg-amber-200 border-amber-200';

  return (
    <button
      type="button"
      onClick={onOpen}
      className={`group relative mt-2.5 block w-full text-left focus:outline-none focus-visible:ring-2 focus-visible:ring-blue-500 rounded-lg ${archived ? 'opacity-60' : ''}`}
      aria-label={locked ? t("{name}, locked folder", { name }) : name}
    >
      <span aria-hidden="true" className={`absolute -top-2.5 left-0 h-3 w-14 rounded-t-md border border-b-0 ${tab}`} />
      <span className={`relative block min-h-[76px] rounded-lg rounded-tl-none border px-3 py-2.5 shadow-sm transition-colors ${tone}`}>
        {protectedFolder && (
          <Lock className="absolute right-2.5 top-2.5 h-3.5 w-3.5 text-sky-700" aria-hidden="true" />
        )}
        <span className="block truncate pr-5 text-sm font-semibold text-gray-900" title={name}>{name}</span>
        <span className="mt-1 block text-xs text-gray-600">
          {locked
            ? t("Locked")
            : sessionCount === 0
              ? t("No sessions yet")
              : sessionCount === 1
                ? t("1 session")
                : t("{count} sessions", { count: sessionCount })}
        </span>
        {!locked && lastDay && (
          <span className="mt-0.5 block truncate text-[11px] text-gray-500">{t("Last session: {day}", { day: formatDay(lastDay) })}</span>
        )}
        {archived && <span className="mt-1 block text-xs italic text-gray-500">{t("Archived")}</span>}
      </span>
    </button>
  );
}

/** Riga dell'elenco: stesse informazioni della cartellina, in poco spazio. */
export function PatientListRow({
  name,
  sessionCount,
  lastDay,
  protectedFolder = false,
  locked = false,
  archived = false,
  onOpen,
}: Omit<Props, 'neutral'>) {
  return (
    <button
      type="button"
      onClick={onOpen}
      className={`flex w-full items-center gap-3 border-b border-gray-100 px-3 py-2 text-left text-sm last:border-b-0 hover:bg-gray-50 focus:outline-none focus-visible:ring-2 focus-visible:ring-blue-500 ${archived ? 'opacity-60' : ''}`}
      aria-label={locked ? t("{name}, locked folder", { name }) : name}
    >
      {protectedFolder ? <Lock className="h-3.5 w-3.5 flex-shrink-0 text-sky-700" aria-hidden="true" /> : <span className="h-3.5 w-3.5 flex-shrink-0" />}
      <span className="min-w-0 flex-1 truncate font-medium text-gray-900">{name}{archived ? ` · ${t("Archived")}` : ''}</span>
      <span className="w-24 text-right text-xs text-gray-600">
        {locked ? t("Locked") : sessionCount === 1 ? t("1 session") : t("{count} sessions", { count: sessionCount })}
      </span>
      <span className="hidden w-44 text-right text-xs text-gray-500 sm:block">
        {!locked && lastDay ? formatDay(lastDay) : ''}
      </span>
    </button>
  );
}
