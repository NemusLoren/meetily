'use client';

import React, { useEffect, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogTitle } from '@/components/ui/dialog';
import { NO_APPROACH, clinicalApproaches, markApproachAsked, setDefaultApproach, wasApproachAsked } from '@/lib/clinicalApproaches';
import { t } from '@/i18n';

/** Al primo avvio chiede qual è l'orientamento clinico preferito (si può cambiare dopo, in generale e per paziente). */
export function ClinicalApproachPrompt() {
  const [open, setOpen] = useState(false);
  const [choice, setChoice] = useState<string>(NO_APPROACH);

  useEffect(() => {
    let cancelled = false;
    const timer = setTimeout(() => {
      void wasApproachAsked().then((asked) => {
        if (!cancelled && !asked) setOpen(true);
      });
    }, 1500);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, []);

  const skip = () => {
    void markApproachAsked();
    setOpen(false);
  };
  const confirm = () => {
    void setDefaultApproach(choice);
    setOpen(false);
  };

  const all = clinicalApproaches();
  return (
    <Dialog open={open} onOpenChange={(o) => { if (!o) skip(); }}>
      <DialogContent className="max-h-[85vh] overflow-y-auto">
        <DialogTitle>{t("Which approach do you work with?")}</DialogTitle>
        <DialogDescription>
          {t("The AI will write summaries and recaps from this perspective. You can change it any time in Settings, and choose a different one for each patient.")}
        </DialogDescription>
        <div className="space-y-1">
          <label className="flex cursor-pointer items-start gap-2 rounded-md p-2 text-sm hover:bg-gray-50">
            <input type="radio" name="approach" className="mt-1" checked={choice === NO_APPROACH} onChange={() => setChoice(NO_APPROACH)} />
            <span>
              <span className="font-medium text-gray-900">{t("None in particular")}</span>
              <span className="block text-xs text-gray-500">{t("Neutral summaries, without a specific approach.")}</span>
            </span>
          </label>
          {all.map((a) => (
            <label key={a.id} className="flex cursor-pointer items-start gap-2 rounded-md p-2 text-sm hover:bg-gray-50">
              <input type="radio" name="approach" className="mt-1" checked={choice === a.id} onChange={() => setChoice(a.id)} />
              <span>
                <span className="font-medium text-gray-900">{a.name}</span>
                <span className="block text-xs text-gray-500">{a.description}</span>
              </span>
            </label>
          ))}
        </div>
        <DialogFooter>
          <Button variant="outline" onClick={skip}>{t("Decide later")}</Button>
          <Button onClick={confirm}>{t("Confirm")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
