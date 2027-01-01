import { dateFormat, useT } from "@/i18n";
import { addDays, dayKey, formatTime, isSameDay, startOfDay } from "@/utils/date";
import { useTimeFormat } from "@/utils/timeFormat";
import { eventInterval, eventKey, eventsOnDay } from "@/utils/events";
import { cn } from "@/lib/utils";
import { calendarColor } from "./colors";
import { EventIcon } from "./appearance";
import { HolidayLabel, MoonMark } from "./DayMarks";
import { broadcastMarks, MARK_LABEL } from "./palinsesto";
import type { CalendarRendererProps } from "./types";

export const AGENDA_DAYS = 30;

/** OGGI / DOMANI / data estesa (PRD §5); il maiuscolo è reso via CSS. */
function dayLabel(day: Date, today: Date, t: ReturnType<typeof useT>): string {
  if (isSameDay(day, today)) return t("calendar.agenda.today");
  if (isSameDay(day, addDays(today, 1))) return t("calendar.agenda.tomorrow");
  return dateFormat({ weekday: "long", day: "numeric", month: "long" }).format(day);
}

/** Lista cronologica degli eventi futuri, raggruppati per giorno (PRD §5). Oggi mostra solo ciò che non è finito. */
export function AgendaView({ date, events, calendars, annotations, onSelectEvent }: CalendarRendererProps) {
  const t = useT();
  const wide = useTimeFormat() === "12h";
  const now = new Date();
  const first = startOfDay(date);
  const groups = Array.from({ length: AGENDA_DAYS }, (_, i) => addDays(first, i))
    .map((day) => ({
      day,
      items: eventsOnDay(events, day).filter((e) => !isSameDay(day, now) || e.all_day || eventInterval(e).end > now),
      annotation: annotations.get(dayKey(day)),
    }))
    // Un giorno con la sola festività o la sola fase lunare compare comunque (ADR 024).
    .filter((g) => g.items.length > 0 || g.annotation);

  if (groups.length === 0) {
    return <div className="h-full bg-grid p-8 text-[15px] text-muted-foreground">{t("calendar.agenda.empty", { days: AGENDA_DAYS })}</div>;
  }

  const marks = broadcastMarks(events, calendars, now);

  return (
    <div className="h-full overflow-y-auto bg-grid px-8 pt-3 pb-8">
      {groups.map(({ day, items, annotation }) => (
        <section key={day.toISOString()} className="mb-5 max-w-4xl">
          <div className="sticky top-0 z-[1] flex items-baseline gap-3 border-b frost bg-grid pt-2 pb-2">
            <h3 className={cn("shrink-0 text-[13px] font-bold tracking-[0.1em] uppercase", isSameDay(day, now) ? "text-onair" : "text-foreground")}>
              {dayLabel(day, now, t)}
            </h3>
            <HolidayLabel annotation={annotation} className="min-w-0 text-[12px]" />
            <MoonMark annotation={annotation} className="ml-auto self-center" />
          </div>
          {items.map((e) => (
            <button
              key={eventKey(e)}
              type="button"
              onClick={() => onSelectEvent(e)}
              className="flex w-full items-center gap-4 border-b border-grid-line px-1 py-2.5 text-left outline-none hover:bg-secondary/60 focus-visible:ring-2 focus-visible:ring-ring"
            >
              <span className={cn("flex shrink-0 items-baseline gap-1.5 font-bold whitespace-nowrap", wide ? "w-40" : "w-32", e.all_day ? "text-[13px] text-muted-foreground" : "text-[17px]")}>
                {e.all_day ? (
                  t("calendar.agenda.allDay")
                ) : (
                  <>
                    {formatTime(eventInterval(e).start)}
                    <span className="text-[13px] font-semibold text-muted-foreground">–{formatTime(eventInterval(e).end)}</span>
                  </>
                )}
              </span>
              <span aria-hidden className="h-5 w-1.5 shrink-0 rounded-[1px]" style={{ backgroundColor: e.color ?? calendarColor(calendars, e.calendar_id) }} />
              {/* Spazio dell'icona sempre riservato: i titoli restano incolonnati. */}
              <span className="-mr-1 grid size-4 shrink-0 place-items-center">
                <EventIcon name={e.icon} className="size-4 text-muted-foreground" />
              </span>
              <span className="min-w-0 truncate text-[15px] font-semibold">{e.title}</span>
              <span className="ml-auto max-w-[30%] shrink-0 truncate text-[13px] text-muted-foreground">{calendars.find((c) => c.id === e.calendar_id)?.name}</span>
              {marks.get(eventKey(e)) && (
                <span
                  className={cn(
                    "shrink-0 rounded-[3px] px-1.5 py-px text-[10px] font-bold tracking-[0.08em]",
                    marks.get(eventKey(e)) === "onair" ? "bg-onair text-onair-foreground" : marks.get(eventKey(e)) === "next" ? "bg-primary text-primary-foreground" : "bg-onair/12 text-onair",
                  )}
                >
                  {MARK_LABEL[marks.get(eventKey(e))!]}
                </span>
              )}
            </button>
          ))}
        </section>
      ))}
    </div>
  );
}
