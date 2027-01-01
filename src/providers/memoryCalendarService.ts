import { DEFAULT_SETTINGS, type Account, type Attendee, type Calendar, type Event, type EventDetail, type NewAttendee, type NewEvent, type NewReminder, type Reminder, type Settings } from "@/types";
import { validateAttendees, validateReminders } from "@/utils/validation";
import { rruleParams, splitLines } from "@/events/recurrence";
import { expandEvent, exdateValue, utcStamp } from "./memoryRecurrence";
import { addDays, localTimezone, startOfWeek, toIsoWithOffset } from "@/utils/date";
import { t } from "@/i18n";
import type { CalendarService } from "./calendarService";

const DEFAULT_COLOR = "#2563eb";

// Fallback in-memory per `npm run dev` nel browser: si comporta come il backend (docs/CONTRACT.md).
// Parte vuoto, così si vede la WelcomeScreen; i dati d'esempio si attivano con `?demo` nell'URL.

const demoAccounts = (): Account[] => [
  { id: "acc-local", provider: "local", name: t("accounts.localName"), email: "", sync_status: "idle", last_sync: null, server_url: null },
  { id: "acc-google", provider: "google", name: "Lavoro", email: "demo@example.com", sync_status: "idle", last_sync: null, server_url: null },
  { id: "acc-ms", provider: "microsoft", name: "Studio Rossi", email: "demo@studiorossi.example", sync_status: "idle", last_sync: null, server_url: null },
  { id: "acc-dav", provider: "caldav", name: "Nextcloud", email: "demo", sync_status: "idle", last_sync: null, server_url: "https://cloud.example.com/remote.php/dav/" },
];

const demoCalendars = (): Calendar[] => [
  { id: "cal-personale", account_id: "acc-local", remote_id: "personale", name: "Personale", color: "#F2A900", visible: true, read_only: false },
  { id: "cal-riunioni", account_id: "acc-google", remote_id: "riunioni", name: "Riunioni", color: "#2F6BFF", visible: true, read_only: false },
  { id: "cal-commerciale", account_id: "acc-google", remote_id: "commerciale", name: "Commerciale", color: "#5B8CFF", visible: true, read_only: false },
  { id: "cal-cliente", account_id: "acc-ms", remote_id: "cliente", name: "Cliente", color: "#1BA672", visible: true, read_only: false },
  { id: "cal-famiglia", account_id: "acc-dav", remote_id: "famiglia", name: "Famiglia", color: "#8E63CE", visible: true, read_only: false },
];

/** Settimana d'esempio (`?demo`), relativa al lunedì corrente: gli stessi contenuti del comp approvato del Palinsesto. */
function seedEvents(): Event[] {
  const monday = startOfWeek(new Date());
  const make = (id: string, calendar_id: string, title: string, day: number, h: number, m: number, minutes: number, extra: Partial<Event> = {}): Event => {
    const start = addDays(monday, day);
    start.setHours(h, m, 0, 0);
    const end = new Date(start.getTime() + minutes * 60_000);
    return {
      id, calendar_id, remote_id: null, title, description: null, location: null, conference_url: null, occurrence_start: null,
      series_id: null, original_start: null, color: null, icon: null, pattern: null,
      start: toIsoWithOffset(start), end: toIsoWithOffset(end), timezone: localTimezone(),
      all_day: false, recurrence_rule: null, status: "busy", etag: null, updated_at: null,
      sync_status: "synced", local_updated_at: null, remote_updated_at: null, ...extra,
    };
  };
  const allDay = (id: string, calendar_id: string, title: string, day: number, days: number): Event => {
    const start = addDays(monday, day);
    return { ...make(id, calendar_id, title, day, 0, 0, 0), start: toIsoWithOffset(start), end: toIsoWithOffset(addDays(start, days)), all_day: true };
  };
  return [
    make("ev-1", "cal-riunioni", "Riunione commerciale", 0, 9, 30, 60),
    make("ev-2", "cal-personale", "Standup", 0, 11, 0, 30),
    make("ev-3", "cal-cliente", "Call cliente · Teams", 1, 11, 0, 45, { conference_url: "https://teams.microsoft.com/l/meetup-join/demo", icon: "video" }),
    make("ev-4", "cal-personale", "Standup", 2, 11, 0, 30),
    make("ev-5", "cal-riunioni", "Revisione progetto", 2, 13, 45, 90),
    make("ev-6", "cal-cliente", "Call Studio Rossi", 2, 14, 30, 90),
    make("ev-7", "cal-riunioni", "Sintesi con Marta", 2, 16, 15, 60),
    make("ev-8", "cal-commerciale", "Preparazione offerta", 1, 15, 0, 60, { status: "free" }),
    make("ev-9", "cal-riunioni", "Revisione progetto", 3, 15, 30, 90, { pattern: "lines", icon: "users" }),
    make("ev-10", "cal-personale", "Dentista", 4, 9, 30, 60, { icon: "heart-pulse", color: "#E67C73" }),
    make("ev-11", "cal-personale", "Pranzo con Giulia", 4, 12, 30, 60, { status: "free", icon: "utensils" }),
    make("ev-12", "cal-personale", "Mercato", 5, 10, 0, 120, { icon: "shopping-cart", color: "#33B679", pattern: "dots" }),
    allDay("ev-13", "cal-personale", "Weekend fuori porta", 5, 2),
    make("ev-14", "cal-famiglia", "Calcetto", 3, 18, 0, 90, { icon: "dumbbell" }),
    make("ev-15", "cal-famiglia", "Colloquio scuola", 1, 16, 30, 45, { icon: "graduation-cap" }),
  ];
}

export function createMemoryCalendarService(demo = false): CalendarService {
  const accounts: Account[] = demo ? demoAccounts() : [];
  const calendars: Calendar[] = demo ? demoCalendars() : [];
  let events: Event[] = demo ? seedEvents() : [];
  const attendeesByEvent = new Map<string, Attendee[]>();
  const remindersByEvent = new Map<string, Reminder[]>();
  let settings: Settings = { ...DEFAULT_SETTINGS };
  let nextId = 1;
  const newId = (prefix: string) => `${prefix}-${nextId++}`;
  const isLocal = (calendarId: string) =>
    accounts.find((a) => a.id === calendars.find((c) => c.id === calendarId)?.account_id)?.provider === "local";

  const validate = (attendees: NewAttendee[], reminders: NewReminder[]) => {
    const errors = [...validateAttendees(attendees), ...validateReminders(reminders)];
    if (errors.length > 0) throw new Error(errors.join(" "));
  };
  // Gli array sostituiscono interamente quelli esistenti, come nel backend.
  const storeExtras = (eventId: string, attendees: NewAttendee[], reminders: NewReminder[]) => {
    attendeesByEvent.set(
      eventId,
      attendees.map((a) => ({ id: newId("att"), event_id: eventId, email: a.email.trim(), name: a.name?.trim() || null, status: "needs_action" })),
    );
    remindersByEvent.set(eventId, reminders.map((r) => ({ id: newId("rem"), event_id: eventId, ...r })));
  };
  const detailOf = (event: Event): EventDetail =>
    structuredClone({ event, attendees: attendeesByEvent.get(event.id) ?? [], reminders: remindersByEvent.get(event.id) ?? [], sync_error: null });

  return {
    async listAccounts() {
      return structuredClone(accounts);
    },
    async createLocalAccount(name) {
      let account = accounts.find((a) => a.provider === "local");
      if (!account) {
        account = { id: newId("acc-local"), provider: "local", name, email: "", sync_status: "synced", last_sync: null, server_url: null };
        accounts.push(account);
        calendars.push({
          id: newId("cal"), account_id: account.id, remote_id: "", name: "Personale",
          color: DEFAULT_COLOR, visible: true, read_only: false,
        });
      }
      return structuredClone(account);
    },
    async providerAvailability() {
      return { google: true, microsoft: true };
    },
    async connectMicrosoft() {
      throw new Error("Il collegamento degli account è disponibile solo nell'app desktop.");
    },
    async connectGoogle() {
      throw new Error("Il collegamento degli account è disponibile solo nell'app desktop.");
    },
    async connectCaldav(serverUrl, username, password) {
      if (!serverUrl.trim() || !username.trim() || !password) throw new Error("URL, username and password are required.");
      const existing = accounts.find((a) => a.provider === "caldav" && a.server_url === serverUrl && a.email === username);
      if (existing) return structuredClone(existing);
      const account: Account = {
        id: newId("acc-caldav"), provider: "caldav", name: username, email: username,
        sync_status: "idle", last_sync: null, server_url: serverUrl,
      };
      accounts.push(account);
      return structuredClone(account);
    },
    async updateCaldavPassword(accountId, password) {
      const account = accounts.find((a) => a.id === accountId && a.provider === "caldav");
      if (!account || !password) throw new Error("CalDAV account not found.");
      account.sync_status = "idle";
      return structuredClone(account);
    },
    async reconnectAccount() {
      throw new Error("Il collegamento degli account è disponibile solo nell'app desktop.");
    },
    async disconnectAccount(accountId) {
      const account = accounts.find((a) => a.id === accountId);
      if (!account || account.provider === "local") throw new Error("L'account locale non si può scollegare.");
      const own = new Set(calendars.filter((c) => c.account_id === accountId).map((c) => c.id));
      events = events.filter((e) => !own.has(e.calendar_id));
      calendars.splice(0, calendars.length, ...calendars.filter((c) => c.account_id !== accountId));
      accounts.splice(accounts.indexOf(account), 1);
    },
    async createCalendar(accountId, name, color) {
      const account = accounts.find((a) => a.id === accountId);
      if (account?.provider !== "local") throw new Error("I calendari si possono creare solo su account locali");
      const cal: Calendar = { id: newId("cal"), account_id: accountId, remote_id: "", name, color, visible: true, read_only: false };
      calendars.push(cal);
      return structuredClone(cal);
    },
    async listCalendars() {
      return structuredClone(calendars);
    },
    async setCalendarVisibility(calendarId, visible) {
      const cal = calendars.find((c) => c.id === calendarId);
      if (cal) cal.visible = visible;
    },
    async setCalendarColor(calendarId, color) {
      const cal = calendars.find((c) => c.id === calendarId);
      if (!/^#[0-9a-fA-F]{6}$/.test(color)) throw new Error("Colore non valido");
      if (cal) cal.color = color;
    },
    async listEvents(rangeStart, rangeEnd) {
      const from = new Date(rangeStart).getTime();
      const to = new Date(rangeEnd).getTime();
      const visible = new Set(calendars.filter((c) => c.visible).map((c) => c.id));
      const replaced = new Set(events.filter((e) => e.series_id && e.original_start).map((e) => `${e.series_id}|${new Date(e.original_start!).getTime()}`));
      return structuredClone(
        events
          .filter((e) => visible.has(e.calendar_id))
          .flatMap((e) => expandEvent(e, new Date(from), new Date(to)))
          .filter((o) => !o.occurrence_start || !replaced.has(`${o.id}|${new Date(o.occurrence_start).getTime()}`))
          .sort((a, b) => a.start.localeCompare(b.start)),
      );
    },
    async getEvent(eventId) {
      const event = events.find((e) => e.id === eventId);
      if (!event) throw new Error(`Evento non trovato: ${eventId}`);
      return detailOf(event);
    },
    async createEvent(input: NewEvent, attendees: NewAttendee[], reminders: NewReminder[]) {
      validate(attendees, reminders);
      const created: Event = {
        ...input,
        id: newId("ev"), remote_id: null, etag: null, updated_at: null, occurrence_start: null, series_id: null, original_start: null,
        // Come il backend: gli eventi locali restano "synced", gli altri entrano in coda.
        sync_status: isLocal(input.calendar_id) ? "synced" : "pending_create",
        local_updated_at: toIsoWithOffset(new Date()), remote_updated_at: null,
      };
      events.push(created);
      storeExtras(created.id, attendees, reminders);
      return detailOf(created);
    },
    async updateEvent(event, attendees, reminders) {
      validate(attendees, reminders);
      const updated: Event = {
        ...event,
        occurrence_start: null,
        sync_status: isLocal(event.calendar_id) ? "synced" : "pending_update",
        local_updated_at: toIsoWithOffset(new Date()),
      };
      events = events.map((e) => (e.id === event.id ? updated : e));
      storeExtras(updated.id, attendees, reminders);
      return detailOf(updated);
    },
    // Versione semplice di `move_event`: copia nel calendario di destinazione e cancella l'originale
    // (le eccezioni della serie si perdono).
    async moveEvent(eventId, input, attendees, reminders) {
      const original = events.find((e) => e.id === eventId);
      if (!original) throw new Error("Evento non trovato");
      if (original.series_id) throw new Error("Un'eccezione resta nel calendario della serie");
      const copy = await this.createEvent(input, attendees, reminders);
      await this.deleteEvent(eventId);
      return copy;
    },
    // Senza server nessuna modifica viene rifiutata.
    async failedEvents() {
      return [];
    },
    async retryFailedEvents() {
      return 0;
    },
    async discardFailedEvent() {},
    async deleteEvent(eventId) {
      events = events.filter((e) => e.id !== eventId && e.series_id !== eventId);
      attendeesByEvent.delete(eventId);
      remindersByEvent.delete(eventId);
    },
    async deleteOccurrence(eventId, occurrenceStart) {
      const event = events.find((e) => e.id === eventId);
      if (!event?.recurrence_rule) throw new Error("L'evento non è una serie ricorrente");
      const at = new Date(occurrenceStart).getTime();
      events = events.filter((e) => !(e.series_id === eventId && e.original_start && new Date(e.original_start).getTime() === at));
      const line = `EXDATE:${exdateValue(occurrenceStart, event.all_day)}`;
      event.recurrence_rule = `${event.recurrence_rule}\n${line}`;
      event.local_updated_at = toIsoWithOffset(new Date());
      if (!isLocal(event.calendar_id)) event.sync_status = "pending_update";
    },
    // Eccezioni e split (ADR 013) in versione semplice: lo split chiude la serie con UNTIL senza ripartire COUNT.
    async updateOccurrence(seriesId, occurrenceStart, input, attendees, reminders) {
      validate(attendees, reminders);
      const series = events.find((e) => e.id === seriesId);
      if (!series?.recurrence_rule) throw new Error("L'evento non è una serie ricorrente");
      const at = new Date(occurrenceStart).getTime();
      const existing = events.find((e) => e.series_id === seriesId && e.original_start && new Date(e.original_start).getTime() === at);
      const exception: Event = {
        ...(existing ?? { id: newId("ev"), remote_id: null, etag: null, updated_at: null, remote_updated_at: null }),
        ...input,
        calendar_id: series.calendar_id,
        recurrence_rule: null,
        occurrence_start: null,
        series_id: seriesId,
        original_start: occurrenceStart,
        sync_status: isLocal(series.calendar_id) ? "synced" : existing ? "pending_update" : "pending_create",
        local_updated_at: toIsoWithOffset(new Date()),
      };
      events = existing ? events.map((e) => (e.id === existing.id ? exception : e)) : [...events, exception];
      storeExtras(exception.id, attendees, reminders);
      return detailOf(exception);
    },
    async splitSeries(seriesId, occurrenceStart, input, attendees, reminders) {
      const series = events.find((e) => e.id === seriesId);
      if (!series?.recurrence_rule) throw new Error("L'evento non è una serie ricorrente");
      const at = new Date(occurrenceStart);
      if (at.getTime() === new Date(series.start).getTime()) return this.updateEvent({ ...series, ...input }, attendees, reminders);
      await this.truncateSeries(seriesId, occurrenceStart);
      return this.createEvent({ ...input, calendar_id: series.calendar_id }, attendees, reminders);
    },
    async truncateSeries(seriesId, occurrenceStart) {
      const series = events.find((e) => e.id === seriesId);
      if (!series?.recurrence_rule) throw new Error("L'evento non è una serie ricorrente");
      const at = new Date(occurrenceStart);
      if (at.getTime() === new Date(series.start).getTime()) return this.deleteEvent(seriesId);
      const params = [...rruleParams(series.recurrence_rule)].filter(([k]) => k !== "UNTIL" && k !== "COUNT");
      params.push(["UNTIL", utcStamp(new Date(at.getTime() - 1000))]);
      const others = splitLines(series.recurrence_rule).filter((l) => !/^(RRULE:|FREQ=)/i.test(l));
      series.recurrence_rule = ["RRULE:" + params.map(([k, v]) => `${k}=${v}`).join(";"), ...others].join("\n");
      events = events.filter((e) => !(e.series_id === seriesId && e.original_start && new Date(e.original_start) >= at));
    },
    async searchEvents(query) {
      const q = query.trim().toLowerCase();
      if (!q) return [];
      const people = (id: string) => (attendeesByEvent.get(id) ?? []).map((a) => `${a.email} ${a.name ?? ""}`).join(" ");
      return structuredClone(
        events.filter((e) => `${e.title} ${e.location ?? ""} ${e.description ?? ""} ${people(e.id)}`.toLowerCase().includes(q)),
      );
    },
    async syncNow() {},
    async openLogFolder() {},
    async getSettings() {
      const id = settings.default_calendar_id;
      const valid = id && calendars.some((c) => c.id === id && !c.read_only);
      return { ...settings, default_calendar_id: valid ? id : null };
    },
    async systemTimeFormat() {
      return new Intl.DateTimeFormat(undefined, { hour: "numeric" }).resolvedOptions().hour12 ? "12h" : "24h";
    },
    async setUiLanguage() {},
    async appVersion() {
      return "dev";
    },
    async checkUpdate() {
      return null;
    },
    async installUpdate() {},
    async updateSettings(next) {
      settings = { ...next };
      return { ...settings };
    },
  };
}
