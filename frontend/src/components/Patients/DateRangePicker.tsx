'use client';

import React from 'react';
import { RANGE_PRESETS, matchingPreset, presetLabel, presetRange, type RangePresetId } from '@/lib/dateRange';
import type { DateRange } from '@/services/patientService';
import { t } from '@/i18n';

interface Props {
  value: DateRange;
  onChange: (range: DateRange) => void;
}

const inputClass = 'h-8 rounded-md border border-gray-300 px-2 text-sm';

/** Scelta dell'intervallo: preset (trimestre, anno...) e due calendari "dal" / "al". */
export function DateRangePicker({ value, onChange }: Props) {
  const active = matchingPreset(value);
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-lg border border-gray-200 bg-white p-3 shadow-sm">
      <label className="flex items-center gap-2 text-sm text-gray-700">
        {t("Period")}
        <select
          value={active ?? 'custom'}
          onChange={(e) => {
            if (e.target.value !== 'custom') onChange(presetRange(e.target.value as RangePresetId));
          }}
          className={inputClass}
          aria-label={t("Period")}
        >
          {active == null && <option value="custom">{t("Custom range")}</option>}
          {RANGE_PRESETS.map((id) => (
            <option key={id} value={id}>{presetLabel(id)}</option>
          ))}
        </select>
      </label>
      <label className="flex items-center gap-2 text-sm text-gray-700">
        {t("From")}
        <input
          type="date"
          value={value.from}
          max={value.to}
          onChange={(e) => e.target.value && onChange({ from: e.target.value, to: value.to })}
          className={inputClass}
        />
      </label>
      <label className="flex items-center gap-2 text-sm text-gray-700">
        {t("To")}
        <input
          type="date"
          value={value.to}
          min={value.from}
          onChange={(e) => e.target.value && onChange({ from: value.from, to: e.target.value })}
          className={inputClass}
        />
      </label>
    </div>
  );
}
