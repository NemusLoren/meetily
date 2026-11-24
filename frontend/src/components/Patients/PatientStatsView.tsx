'use client';

import React from 'react';
import {
  formatDuration,
  formatEuro,
  type PatientStats,
  type PeriodStat,
} from '@/services/patientService';
import { t } from '@/i18n';

const cardClass = 'rounded-lg border border-gray-200 bg-white p-4 shadow-sm';

function formatMonth(label: string): string {
  const [y, m] = label.split('-').map(Number);
  if (!y || !m) return label;
  return new Date(y, m - 1, 1).toLocaleDateString(undefined, { month: 'long', year: 'numeric' });
}

function formatShortDay(iso: string): string {
  const [y, m, d] = iso.split('-').map(Number);
  if (!y || !m || !d) return iso;
  return new Date(y, m - 1, d).toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
}

function Card({ label, value, hint }: { label: string; value: string; hint?: string }) {
  return (
    <div className={cardClass}>
      <div className="text-xs font-medium uppercase tracking-wide text-gray-500">{label}</div>
      <div className="mt-1 text-2xl font-semibold text-gray-900">{value}</div>
      {hint && <div className="mt-1 text-xs text-gray-500">{hint}</div>}
    </div>
  );
}

/** Istogramma semplice: l'altezza è proporzionale al numero di sedute. */
function Bars({ items, label }: { items: PeriodStat[]; label: (p: PeriodStat) => string }) {
  const max = Math.max(1, ...items.map((i) => i.count));
  return (
    <div className="flex h-32 items-end gap-1" role="img" aria-label={t("Bar chart of sessions")}>
      {items.map((p) => (
        <div key={p.label} className="flex min-w-0 flex-1 flex-col items-center justify-end" title={`${label(p)}: ${p.count}`}>
          <span className="mb-0.5 text-[10px] text-gray-600">{p.count > 0 ? p.count : ''}</span>
          <div
            className={p.count > 0 ? 'w-full rounded-t bg-blue-500' : 'w-full rounded-t bg-gray-100'}
            style={{ height: `${p.count > 0 ? Math.max(6, (p.count / max) * 80) : 3}px` }}
          />
        </div>
      ))}
    </div>
  );
}

function bucketLabel(id: string): string {
  switch (id) {
    case 'lt30': return t("Under 30 min");
    case 'm30_44': return t("30–44 min");
    case 'm45_59': return t("45–59 min");
    case 'm60_89': return t("60–89 min");
    case 'ge90': return t("90 min or more");
    default: return t("Length not available");
  }
}

/** Statistiche di un paziente (o di tutti): numeri, grafici, sedute per mese e totale ad oggi. */
export function PatientStatsView({ stats }: { stats: PatientStats }) {
  const hasPrices = stats.pricedSessions > 0;
  const maxBucket = Math.max(1, ...stats.lengthBuckets.map((b) => b.count));
  const monthsDesc = [...stats.perMonth].reverse();
  const monthTotalCents = stats.perMonth.reduce((a, m) => a + m.cents, 0);
  const monthPaidCents = stats.perMonth.reduce((a, m) => a + m.paidCents, 0);

  return (
    <div className="space-y-5">
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Card label={t("Sessions")} value={String(stats.totalSessions)} hint={stats.firstSession ? t("since {day}", { day: formatShortDay(stats.firstSession) }) : undefined} />
        <Card label={t("Total time")} value={formatDuration(stats.totalSeconds)} hint={stats.sessionsWithDuration < stats.totalSessions ? t("{n} sessions without length", { n: stats.totalSessions - stats.sessionsWithDuration }) : undefined} />
        <Card label={t("Average length")} value={formatDuration(stats.averageSeconds)} hint={stats.longestSeconds ? t("longest {len}", { len: formatDuration(stats.longestSeconds) }) : undefined} />
        <Card
          label={t("Total to date")}
          value={hasPrices ? formatEuro(stats.totalCentsToDate) : '–'}
          hint={hasPrices
            ? (stats.unpricedSessions > 0 ? t("{n} sessions without price", { n: stats.unpricedSessions }) : undefined)
            : t("Set a price to see the total")}
        />
      </div>
      {hasPrices && (
        <div className="grid grid-cols-2 gap-3">
          <Card label={t("Paid")} value={formatEuro(stats.paidCentsToDate)} />
          <Card label={t("To be paid")} value={formatEuro(stats.totalCentsToDate - stats.paidCentsToDate)} />
        </div>
      )}

      {stats.perDay.length > 0 && (
      <div className={cardClass}>
        <h3 className="mb-2 text-sm font-semibold text-gray-900">{t("Sessions per day")}</h3>
        <Bars items={stats.perDay} label={(p) => formatShortDay(p.label)} />
        <div className="mt-1 flex justify-between text-[10px] text-gray-500">
          <span>{formatShortDay(stats.perDay[0]?.label ?? '')}</span>
          <span>{formatShortDay(stats.perDay[stats.perDay.length - 1]?.label ?? '')}</span>
        </div>
      </div>
      )}

      {stats.perWeek.length > 0 && (
      <div className={cardClass}>
        <h3 className="mb-2 text-sm font-semibold text-gray-900">{t("Sessions per week")}</h3>
        <Bars items={stats.perWeek} label={(p) => t("week of {day}", { day: formatShortDay(p.label) })} />
        <div className="mt-1 flex justify-between text-[10px] text-gray-500">
          <span>{formatShortDay(stats.perWeek[0]?.label ?? '')}</span>
          <span>{formatShortDay(stats.perWeek[stats.perWeek.length - 1]?.label ?? '')}</span>
        </div>
      </div>
      )}

      <div className={cardClass}>
        <h3 className="mb-3 text-sm font-semibold text-gray-900">{t("Length of the sessions")}</h3>
        <ul className="space-y-1.5">
          {stats.lengthBuckets.map((b) => (
            <li key={b.id} className="flex items-center gap-3 text-sm">
              <span className="w-44 shrink-0 text-gray-700">{bucketLabel(b.id)}</span>
              <div className="h-3 flex-1 rounded bg-gray-100">
                <div className="h-3 rounded bg-blue-500" style={{ width: `${(b.count / maxBucket) * 100}%` }} />
              </div>
              <span className="w-8 text-right tabular-nums text-gray-800">{b.count}</span>
            </li>
          ))}
        </ul>
      </div>

      <div className={cardClass}>
        <h3 className="mb-3 text-sm font-semibold text-gray-900">{t("Sessions per month")}</h3>
        {monthsDesc.length === 0 ? (
          <p className="text-sm text-gray-500">{t("No sessions yet.")}</p>
        ) : (
          <table className="w-full text-sm">
            <thead>
              <tr className="border-b border-gray-200 text-left text-xs uppercase tracking-wide text-gray-500">
                <th className="py-1.5 font-medium">{t("Month")}</th>
                <th className="py-1.5 text-right font-medium">{t("Sessions")}</th>
                <th className="py-1.5 text-right font-medium">{t("Time")}</th>
                <th className="py-1.5 text-right font-medium">{t("Amount")}</th>
                <th className="py-1.5 text-right font-medium">{t("Paid")}</th>
              </tr>
            </thead>
            <tbody>
              {monthsDesc.map((m) => (
                <tr key={m.label} className="border-b border-gray-100">
                  <td className="py-1.5 capitalize text-gray-800">{formatMonth(m.label)}</td>
                  <td className="py-1.5 text-right tabular-nums text-gray-800">{m.count}</td>
                  <td className="py-1.5 text-right tabular-nums text-gray-600">{formatDuration(m.seconds)}</td>
                  <td className="py-1.5 text-right tabular-nums text-gray-800">{hasPrices ? formatEuro(m.cents) : '–'}</td>
                  <td className="py-1.5 text-right tabular-nums text-gray-600">{hasPrices ? formatEuro(m.paidCents) : '–'}</td>
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr className="font-semibold text-gray-900">
                <td className="pt-2">{t("Total")}</td>
                <td className="pt-2 text-right tabular-nums">{stats.totalSessions}</td>
                <td className="pt-2 text-right tabular-nums">{formatDuration(stats.totalSeconds)}</td>
                <td className="pt-2 text-right tabular-nums">{hasPrices ? formatEuro(monthTotalCents) : '–'}</td>
                <td className="pt-2 text-right tabular-nums">{hasPrices ? formatEuro(monthPaidCents) : '–'}</td>
              </tr>
            </tfoot>
          </table>
        )}
        {stats.futureSessions > 0 && (
          <p className="mt-2 text-xs text-gray-500">{t("{n} sessions are dated in the future and are not in the total to date.", { n: stats.futureSessions })}</p>
        )}
      </div>
    </div>
  );
}
