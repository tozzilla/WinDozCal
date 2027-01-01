import { dateFormat } from "@/i18n";
import { getTimeFormat } from "./timeFormat";

/** Primo giorno della settimana: 0 = domenica, 1 = lunedì (default PRD, locale IT). */
export type WeekStart = 0 | 1;

export function startOfDay(d: Date): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

/** Somma giorni di calendario (non millisecondi): resta corretto nei giorni di cambio ora legale. */
export function addDays(d: Date, n: number): Date {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n, d.getHours(), d.getMinutes(), d.getSeconds());
}

export function addMonths(d: Date, n: number): Date {
  const target = new Date(d.getFullYear(), d.getMonth() + n, 1);
  const lastDay = new Date(target.getFullYear(), target.getMonth() + 1, 0).getDate();
  return new Date(target.getFullYear(), target.getMonth(), Math.min(d.getDate(), lastDay));
}

export function startOfWeek(d: Date, weekStartsOn: WeekStart = 1): Date {
  const day = startOfDay(d);
  const diff = (day.getDay() - weekStartsOn + 7) % 7;
  return addDays(day, -diff);
}

/** I 7 giorni della settimana che contiene `d`, a partire da `weekStartsOn`. */
export function getWeekDays(d: Date, weekStartsOn: WeekStart = 1): Date[] {
  const first = startOfWeek(d, weekStartsOn);
  return Array.from({ length: 7 }, (_, i) => addDays(first, i));
}

/** Griglia mensile di 6 settimane (42 giorni) che include i giorni di raccordo. */
export function getMonthGrid(d: Date, weekStartsOn: WeekStart = 1): Date[] {
  const first = startOfWeek(new Date(d.getFullYear(), d.getMonth(), 1), weekStartsOn);
  return Array.from({ length: 42 }, (_, i) => addDays(first, i));
}

export function isSameDay(a: Date, b: Date): boolean {
  return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
}

const pad = (n: number) => String(n).padStart(2, "0");
const meridiem = (h: number) => (h % 24 < 12 ? "AM" : "PM");
const capitalize = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export function formatMonthYear(d: Date, month: "long" | "short" = "long"): string {
  return capitalize(dateFormat({ month, year: "numeric" }).format(d));
}

export function formatWeekday(d: Date, style: "short" | "long" = "short"): string {
  return capitalize(dateFormat({ weekday: style }).format(d));
}

/**
 * Ora nel formato attivo (ADR 026), da minuti dalla mezzanotte: "09:30" o "9:30 AM", uguale in tutte le lingue.
 * 1440 (fine giornata) è "24:00" a 24 ore e "12:00 AM" a 12.
 */
export function formatMinutes(minutes: number): string {
  const h = Math.floor(minutes / 60);
  const mm = pad(minutes % 60);
  return getTimeFormat() === "24h" ? `${pad(h)}:${mm}` : `${h % 12 || 12}:${mm} ${meridiem(h)}`;
}

export function formatTime(d: Date): string {
  return formatMinutes(d.getHours() * 60 + d.getMinutes());
}

/** Etichetta di un'ora intera sull'asse della griglia: "09:00" o "9 AM". */
export function formatHour(h: number): string {
  return getTimeFormat() === "24h" ? `${pad(h)}:00` : `${h % 12 || 12} ${meridiem(h)}`;
}

export function localTimezone(): string {
  return Intl.DateTimeFormat().resolvedOptions().timeZone;
}

/** ISO 8601 con offset locale, es. `2026-10-06T09:00:00+02:00` (formato dei campi `start`/`end`). */
export function toIsoWithOffset(d: Date): string {
  const offset = -d.getTimezoneOffset();
  const sign = offset >= 0 ? "+" : "-";
  const abs = Math.abs(offset);
  return (
    `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}` +
    `T${pad(d.getHours())}:${pad(d.getMinutes())}:${pad(d.getSeconds())}` +
    `${sign}${pad(Math.floor(abs / 60))}:${pad(abs % 60)}`
  );
}

/** Chiave della data civile locale, `yyyy-mm-dd` (mai `toISOString`, che è in UTC). */
export function dayKey(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/**
 * Istante di `start`/`end` di un evento. Gli eventi tutto il giorno di Google e CalDAV arrivano come data
 * senza ora (`2026-12-08`), che `new Date` leggerebbe come mezzanotte UTC (l'01:00 a Roma): così l'evento
 * invadeva anche il giorno dopo. Una data senza ora vale la mezzanotte locale di quel giorno.
 */
export function parseEventDate(s: string): Date {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  return m ? new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3])) : new Date(s);
}
