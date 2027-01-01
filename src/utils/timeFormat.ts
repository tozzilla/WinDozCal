/**
 * Formato orario effettivo (ADR 026): stato del modulo con sottoscrizione, come la lingua in `src/i18n`.
 * Questo modulo non chiama il backend: il formato arriva dalle impostazioni (`useTimeFormatSync` in App).
 */
import { useSyncExternalStore } from "react";
import type { TimeFormat } from "@/types";

let current: TimeFormat = "24h";
const listeners = new Set<() => void>();

export function getTimeFormat(): TimeFormat {
  return current;
}

/** Cambia il formato attivo; i componenti che usano `useTimeFormat` si ri-renderizzano. */
export function setTimeFormat(format: TimeFormat): void {
  if (format === current) return;
  current = format;
  listeners.forEach((l) => l());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Va chiamato in ogni componente che mostra un'ora, anche se il valore non serve: `formatTime` legge lo stato del modulo. */
export function useTimeFormat(): TimeFormat {
  return useSyncExternalStore(subscribe, getTimeFormat, getTimeFormat);
}

const pad = (n: number) => String(n).padStart(2, "0");

/** Ora scritta a mano in `HH:MM`, a 12 o 24 ore ("21:30", "930", "9", "9:30 p.m."); `null` se non è un'ora. */
export function parseTimeText(text: string): string | null {
  const m = /^(?:(\d{1,2})(?:[:.](\d{2}))?|(\d{1,2})(\d{2}))\s*(?:([ap])\.?\s?m\.?)?$/i.exec(text.trim());
  if (!m) return null;
  let hour = Number(m[1] ?? m[3]);
  const minute = Number(m[2] ?? m[4] ?? 0);
  const half = m[5]?.toLowerCase();
  if (half) {
    if (hour < 1 || hour > 12) return null;
    hour = (hour % 12) + (half === "p" ? 12 : 0);
  }
  return hour < 24 && minute < 60 ? `${pad(hour)}:${pad(minute)}` : null;
}
