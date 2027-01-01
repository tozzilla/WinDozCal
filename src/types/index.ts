// Tipi del contratto docs/CONTRACT.md: nomi campo snake_case identici al backend Rust (serde).

export type ProviderKind = "google" | "microsoft" | "caldav" | "local";

export type SyncStatus = "synced" | "pending_create" | "pending_update" | "pending_delete" | "error";

/** Disponibilità dell'evento (PRD §7). */
export type EventStatus = "busy" | "free";

export interface Account {
  id: string;
  provider: ProviderKind;
  name: string;
  email: string;
  sync_status: string;
  last_sync: string | null;
  /** URL del server CalDAV (ADR 023); `null` per gli altri provider. */
  server_url: string | null;
}

export interface Calendar {
  id: string;
  account_id: string;
  remote_id: string;
  name: string;
  color: string;
  visible: boolean;
  read_only: boolean;
}

export interface Event {
  id: string;
  calendar_id: string;
  remote_id: string | null;
  title: string;
  description: string | null;
  location: string | null;
  /** Link della videoconferenza (Meet, Teams, Zoom, Webex). */
  conference_url: string | null;
  /** ISO 8601 con offset. */
  start: string;
  /** ISO 8601 con offset. */
  end: string;
  /** Nome IANA (PRD §30). */
  timezone: string;
  all_day: boolean;
  recurrence_rule: string | null;
  status: EventStatus;
  etag: string | null;
  updated_at: string | null;
  sync_status: SyncStatus;
  local_updated_at: string | null;
  remote_updated_at: string | null;
  /** Solo per le occorrenze espanse di una serie: inizio originale (ISO con offset); `null` altrimenti. */
  occurrence_start: string | null;
  /** Solo per le eccezioni (ADR 013): id della serie di cui sostituiscono un'occorrenza. */
  series_id: string | null;
  /** Solo per le eccezioni: inizio originale dell'occorrenza sostituita. */
  original_start: string | null;
  /** Aspetto del singolo evento (ADR 017): colore `#RRGGBB` al posto della tinta del calendario. */
  color: string | null;
  /** Icona (chiave di `EVENT_ICONS` in `calendar/appearance.tsx`). */
  icon: string | null;
  /** Pattern di riempimento: `dots`, `grid`, `lines`. */
  pattern: string | null;
}

/** Payload di `create_event`: i campi che assegna il backend (id, etag, stato di sync, timestamp) sono esclusi. */
export type NewEvent = Omit<
  Event,
  "id" | "remote_id" | "etag" | "updated_at" | "sync_status" | "local_updated_at" | "remote_updated_at" | "occurrence_start"
  | "series_id" | "original_start"
>;

export type AttendeeStatus = "needs_action" | "accepted" | "declined" | "tentative";
export type ReminderType = "popup" | "email";

export interface Attendee {
  id: string;
  event_id: string;
  email: string;
  name: string | null;
  status: AttendeeStatus;
}

export interface Reminder {
  id: string;
  event_id: string;
  minutes_before: number;
  type: ReminderType;
}

/** Payload di scrittura: lo status iniziale è `needs_action`. */
export interface NewAttendee {
  email: string;
  name: string | null;
}

export interface NewReminder {
  minutes_before: number;
  type: ReminderType;
}

/** Ritorno di `get_event`, `create_event` e `update_event`. */
export interface EventDetail {
  event: Event;
  attendees: Attendee[];
  reminders: Reminder[];
  /** Solo con `sync_status = "error"`: messaggio del provider che ha rifiutato la modifica (ADR 021). */
  sync_error: string | null;
}

export interface SyncState {
  account_id: string;
  calendar_id: string | null;
  cursor: string | null;
  updated_at: string | null;
}

/** Impostazioni (PRD §34 General e Calendars), salvate dal backend in SQLite. Limiti in docs/CONTRACT.md. */
export interface Settings {
  start_on_login: boolean;
  start_minimized: boolean;
  close_to_tray: boolean;
  /** 0 = domenica, 1 = lunedì. */
  week_start: 0 | 1;
  /** Orario di lavoro in minuti dalla mezzanotte, `[work_start, work_end)`. */
  work_start: number;
  work_end: number;
  /** Durata dei nuovi eventi in minuti. */
  default_duration: number;
  /** `null` = primo calendario scrivibile visibile. */
  default_calendar_id: string | null;
  /** Lingua dell'interfaccia (ADR 022); `system` segue la lingua di Windows. */
  language: LanguageSetting;
  /** Numero della settimana ISO in header e vista mese (ADR 024). */
  show_week_numbers: boolean;
  /** Paese delle festività nazionali (ISO 3166-1 alpha-2); `null` = nessuna (ADR 024). */
  holiday_country: string | null;
  /** Fasi lunari sui giorni (ADR 024). */
  show_moon_phases: boolean;
  /** Formato delle ore (ADR 026); `system` segue il formato dell'ora breve di Windows. */
  time_format: TimeFormatSetting;
  /** Promemoria dei nuovi eventi con orario, in minuti prima; `null` = nessuno (ADR 027). */
  default_reminder: number | null;
}

/** Formato orario effettivo e impostazione (ADR 026). */
export type TimeFormat = "12h" | "24h";
export type TimeFormatSetting = "system" | TimeFormat;
export const TIME_FORMATS: readonly TimeFormatSetting[] = ["system", "12h", "24h"];

/** Lingue dell'interfaccia (ADR 022): `it` e `en` complete, `es`, `fr`, `de` secondarie. */
export type Language = "it" | "en" | "es" | "fr" | "de";
export type LanguageSetting = "system" | Language;
export const LANGUAGES: readonly Language[] = ["it", "en", "es", "fr", "de"];

/** Default di `Settings` (docs/CONTRACT.md), usati anche finché il backend non risponde. */
export const DEFAULT_SETTINGS: Settings = {
  start_on_login: false,
  start_minimized: false,
  close_to_tray: true,
  week_start: 1,
  work_start: 9 * 60,
  work_end: 18 * 60,
  default_duration: 60,
  default_calendar_id: null,
  language: "system",
  show_week_numbers: true,
  holiday_country: null,
  show_moon_phases: false,
  time_format: "system",
  default_reminder: null,
};

/** Durate ammesse per i nuovi eventi (docs/CONTRACT.md). */
export const DEFAULT_DURATIONS = [15, 30, 45, 60, 90, 120] as const;

/** Anticipi ammessi per il promemoria predefinito, in minuti (docs/CONTRACT.md). */
export const DEFAULT_REMINDERS = [5, 10, 15, 30] as const;

/** Provider esterni con client OAuth in questa build: solo i loro pulsanti si mostrano. */
export interface ProviderAvailability {
  google: boolean;
  microsoft: boolean;
}

/** Aggiornamento disponibile (PRD §36). */
export interface UpdateInfo {
  version: string;
  current_version: string;
  notes: string | null;
}

export type CalendarView = "day" | "week" | "month" | "agenda";
export type ThemeMode = "light" | "dark" | "system";
