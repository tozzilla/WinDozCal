import type { ComponentType } from "react";
import type { Calendar, CalendarView, Event } from "@/types";
import type { Annotations } from "@/utils/annotations";
import type { WeekStart } from "@/utils/date";

export interface DateRange {
  start: Date;
  /** Estremo escluso. */
  end: Date;
}

/** Preferenze dell'utente che cambiano la resa (PRD §34): arrivano come dati, il renderer non legge le impostazioni. */
export interface ViewPrefs {
  weekStartsOn: WeekStart;
  /** Orario di lavoro in minuti dalla mezzanotte, `[workStart, workEnd)`. */
  workStart: number;
  workEnd: number;
  /** Durata in minuti degli eventi creati con un clic. */
  defaultDuration: number;
  /** Scala oraria ridotta (Appearance › compact mode). */
  compact: boolean;
  /** Colonna del numero di settimana ISO nella vista Mese (ADR 024). */
  showWeekNumbers: boolean;
}

export interface CalendarRendererProps {
  date: Date;
  prefs: ViewPrefs;
  events: Event[];
  calendars: Calendar[];
  /** Festività e fasi lunari per giorno (ADR 024): dati derivati, calcolati fuori dal renderer. */
  annotations: Annotations;
  onSelectSlot: (start: Date, end: Date) => void;
  onSelectEvent: (event: Event) => void;
  /** Spostamento o ridimensionamento da drag & drop (per le occorrenze di serie il chiamante chiede la portata). */
  onChangeEventTime: (event: Event, start: Date, end: Date) => void;
  /** Messaggio breve per l'utente. */
  onNotice: (message: string) => void;
  /** Porta alla vista giorno ("+N altri" del mese). */
  onShowDay: (day: Date) => void;
  /** Periodo successivo (+1) o precedente (-1): rotella nel mese. */
  onNavigate: (direction: 1 | -1) => void;
}

/**
 * Confine di sostituzione del renderer (PRD §18): la UI conosce solo questa interfaccia.
 * Un renderer diverso (es. react-big-calendar o altro) si registra in `renderers.ts`
 * senza toccare Calendar Service, Sync Engine o database.
 */
export interface CalendarRenderer {
  view: CalendarView;
  label: string;
  Component: ComponentType<CalendarRendererProps>;
  /** Intervallo di date da caricare per `date`. */
  getRange: (date: Date, prefs: ViewPrefs) => DateRange;
  /** Data raggiunta spostandosi di un periodo avanti (+1) o indietro (-1). */
  navigate: (date: Date, direction: 1 | -1) => Date;
}
