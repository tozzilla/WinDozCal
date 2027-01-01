import { t } from "@/i18n";
import type { Attendee, Calendar, Event, EventStatus, NewAttendee, NewEvent, NewReminder, Reminder } from "@/types";
import { addDays, localTimezone, parseEventDate, toIsoWithOffset } from "@/utils/date";
import { isValidConferenceUrl, validateAttendees, validateReminders } from "@/utils/validation";
import { buildRecurrenceRule, parseRecurrence, type RecurrenceFreq, type Weekday } from "./recurrence";

/**
 * Stato del form dell'editor (PRD §7). Partecipanti e promemoria viaggiano a parte rispetto
 * a `Event` (`NewAttendee[]`, `NewReminder[]`), come nei comandi `create_event`/`update_event`.
 */
export interface EventDraft {
  title: string;
  date: string; // YYYY-MM-DD
  startTime: string; // HH:MM
  endTime: string; // HH:MM
  allDay: boolean;
  calendarId: string;
  location: string;
  description: string;
  conferenceUrl: string;
  attendees: NewAttendee[];
  recurrence: RecurrenceFreq;
  /** Giorni scelti per la ricorrenza settimanale. */
  recurrenceDays: Weekday[];
  /** Regola con cui è stato aperto l'evento: da lì si conservano EXDATE e parametri non gestiti dall'editor. */
  existingRule: string | null;
  reminders: NewReminder[];
  status: EventStatus;
  /** Aspetto (ADR 017): `null` = colore del calendario, nessuna icona, nessun pattern. */
  color: string | null;
  icon: string | null;
  pattern: string | null;
}

const pad = (n: number) => String(n).padStart(2, "0");
export const toDateInput = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
export const toTimeInput = (d: Date) => `${pad(d.getHours())}:${pad(d.getMinutes())}`;

/**
 * Ora di fine di default per un nuovo evento. Il form ha una sola data, quindi se la fine cadrebbe
 * il giorno dopo (evento creato alle 23:00) si limita alle 23:59 dello stesso giorno.
 */
export function defaultEndTime(start: Date, end: Date): string {
  return toDateInput(end) === toDateInput(start) ? toTimeInput(end) : "23:59";
}

/**
 * Calendario dei nuovi eventi: quello predefinito delle impostazioni se è ancora scrivibile,
 * altrimenti il primo scrivibile visibile, altrimenti il primo scrivibile.
 */
export function pickCalendar(calendars: Calendar[], defaultId: string | null): Calendar | undefined {
  const writable = calendars.filter((c) => !c.read_only);
  return writable.find((c) => c.id === defaultId) ?? writable.find((c) => c.visible) ?? writable[0];
}

/**
 * Promemoria di un evento nuovo (ADR 027). Mai per gli eventi tutto il giorno: l'anticipo si conta
 * dalla mezzanotte e la notifica arriverebbe la sera prima.
 */
export function defaultReminders(allDay: boolean, minutes: number | null): NewReminder[] {
  return allDay || minutes === null ? [] : [{ minutes_before: minutes, type: "popup" }];
}

export function emptyDraft(calendarId: string, slot?: { start: Date; end: Date } | null, durationMinutes = 60): EventDraft {
  const start = slot?.start ?? new Date(new Date().setMinutes(0, 0, 0));
  const end = slot?.end ?? new Date(start.getTime() + durationMinutes * 60_000);
  return {
    title: "",
    date: toDateInput(start),
    startTime: toTimeInput(start),
    endTime: defaultEndTime(start, end),
    allDay: false,
    calendarId,
    location: "",
    description: "",
    conferenceUrl: "",
    attendees: [],
    recurrence: "none",
    recurrenceDays: [],
    existingRule: null,
    reminders: [],
    status: "busy",
    color: null,
    icon: null,
    pattern: null,
  };
}

export function eventToDraft(e: Event, attendees: Attendee[] = [], reminders: Reminder[] = []): EventDraft {
  const start = parseEventDate(e.start);
  const end = parseEventDate(e.end);
  const spec = parseRecurrence(e.recurrence_rule);
  return {
    ...emptyDraft(e.calendar_id, { start, end }),
    endTime: toTimeInput(end),
    title: e.title,
    allDay: e.all_day,
    location: e.location ?? "",
    conferenceUrl: e.conference_url ?? "",
    attendees: attendees.map((a) => ({ email: a.email, name: a.name })),
    reminders: reminders.map((r) => ({ minutes_before: r.minutes_before, type: r.type })),
    description: e.description ?? "",
    recurrence: spec.freq,
    recurrenceDays: spec.byDay,
    existingRule: e.recurrence_rule,
    status: e.status,
    color: e.color,
    icon: e.icon,
    pattern: e.pattern,
  };
}

/** Converte il form nei soli campi del contratto. */
export function draftToFields(d: EventDraft): NewEvent {
  const [y, m, day] = d.date.split("-").map(Number);
  const [sh, sm] = d.startTime.split(":").map(Number);
  const [eh, em] = d.endTime.split(":").map(Number);
  const start = d.allDay ? new Date(y, m - 1, day) : new Date(y, m - 1, day, sh, sm);
  let end = d.allDay ? addDays(start, 1) : new Date(y, m - 1, day, eh, em);
  if (end <= start) end = new Date(start.getTime() + 30 * 60_000);
  return {
    calendar_id: d.calendarId,
    title: d.title.trim(),
    description: d.description.trim() || null,
    location: d.location.trim() || null,
    conference_url: d.conferenceUrl.trim() || null,
    start: toIsoWithOffset(start),
    end: toIsoWithOffset(end),
    timezone: localTimezone(),
    all_day: d.allDay,
    recurrence_rule: buildRecurrenceRule({ freq: d.recurrence, byDay: d.recurrenceDays }, d.existingRule),
    status: d.status,
    color: d.color,
    icon: d.icon,
    pattern: d.pattern,
  };
}

/** Messaggi di validazione da mostrare prima dell'invio; lista vuota = form valido. */
export function validateDraft(d: EventDraft): string[] {
  const errors: string[] = [];
  if (!d.title.trim()) errors.push(t("events.validation.titleRequired"));
  if (!d.calendarId) errors.push(t("events.validation.calendarRequired"));
  if (d.recurrence === "weekly" && d.recurrenceDays.length === 0) errors.push(t("events.validation.weekdayRequired"));
  if (d.conferenceUrl.trim() && !isValidConferenceUrl(d.conferenceUrl)) {
    errors.push(t("events.validation.conferenceUrl"));
  }
  return [...errors, ...validateAttendees(d.attendees), ...validateReminders(d.reminders)];
}
