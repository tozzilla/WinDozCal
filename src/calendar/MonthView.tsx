import { useLayoutEffect, useRef, useState } from "react";
import { useT } from "@/i18n";
import { cn } from "@/lib/utils";
import { addDays, dayKey, formatTime, formatWeekday, getMonthGrid, getWeekDays, isSameDay } from "@/utils/date";
import { useTimeFormat } from "@/utils/timeFormat";
import { isoWeek } from "@/utils/isoWeek";
import { eventInterval, eventKey, eventsOnDay } from "@/utils/events";
import { calendarColor } from "./colors";
import { EventIcon, eventSurface } from "./appearance";
import { HolidayLabel, isHoliday, MoonMark } from "./DayMarks";
import { visibleChips } from "./monthChips";
import { WHEEL_IDLE, wheelStep } from "./monthWheel";
import type { CalendarRendererProps } from "./types";

/** Colonna del numero di settimana (ADR 024), uguale in intestazione e corpo. */
const WEEK_COL = "2rem";

/** Vista mensile compatta (PRD §5): tanti eventi quanti ne contiene la cella, poi "+N altri" porta al giorno. */
export function MonthView({ date, prefs, events, calendars, annotations, onSelectSlot, onSelectEvent, onShowDay, onNavigate }: CalendarRendererProps) {
  const t = useT();
  useTimeFormat();
  const today = new Date();
  const grid = getMonthGrid(date, prefs.weekStartsOn);
  const weeks = prefs.showWeekNumbers;
  const columns = { gridTemplateColumns: weeks ? `${WEEK_COL} repeat(7, minmax(0, 1fr))` : "repeat(7, minmax(0, 1fr))" };

  const wheel = useRef(WHEEL_IDLE);
  const onWheel = (e: React.WheelEvent) => {
    const next = wheelStep(wheel.current, e);
    wheel.current = next.state;
    if (next.step !== 0) onNavigate(next.step);
  };

  // Altezza di una riga, per mostrare solo gli eventi che ci stanno interi.
  const body = useRef<HTMLDivElement>(null);
  const [rowHeight, setRowHeight] = useState(0);
  useLayoutEffect(() => {
    const el = body.current;
    if (!el) return;
    const measure = () => setRowHeight(Math.floor(el.clientHeight / 6));
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  return (
    <div className="flex h-full flex-col bg-grid" onWheel={onWheel}>
      <div className="grid border-b bg-card" style={columns}>
        {weeks && <div />}
        {getWeekDays(date, prefs.weekStartsOn).map((d) => (
          <div key={d.getDay()} className="px-2.5 py-2 text-[12px] font-semibold tracking-[0.08em] text-muted-foreground uppercase">
            {formatWeekday(d)}
          </div>
        ))}
      </div>
      <div ref={body} className="grid min-h-0 flex-1 grid-rows-[repeat(6,minmax(0,1fr))]" style={columns}>
        {grid.flatMap((day, i) => {
          const annotation = annotations.get(dayKey(day));
          const dayEvents = eventsOnDay(events, day);
          const maxChips = visibleChips(dayEvents.length, rowHeight, isHoliday(annotation));
          const otherMonth = day.getMonth() !== date.getMonth();
          const hidden = dayEvents.length - maxChips;
          // Numerazione ISO: la riga conta dal suo lunedì, anche quando la settimana parte di domenica.
          const week = weeks && i % 7 === 0 ? isoWeek(prefs.weekStartsOn === 0 ? addDays(day, 1) : day).week : null;
          const cells = [];
          if (week !== null) {
            cells.push(
              <div
                key={`w${i}`}
                title={t("calendar.weekNumberTitle", { week })}
                className="border-b border-grid-line pt-2 text-center text-[11px] font-semibold text-muted-foreground tabular-nums"
              >
                {week}
              </div>,
            );
          }
          cells.push(
            <div
              key={day.toISOString()}
              className={cn("@container min-h-0 overflow-hidden border-b border-l border-grid-line p-1.5", otherMonth && "bg-background", isSameDay(day, today) && "bg-today")}
              onDoubleClick={(e) => {
                if ((e.target as HTMLElement).closest("button")) return;
                // Doppio clic sul giorno: evento all'inizio dell'orario di lavoro, con la durata predefinita.
                const start = new Date(day.getFullYear(), day.getMonth(), day.getDate(), 0, prefs.workStart);
                onSelectSlot(start, new Date(start.getTime() + prefs.defaultDuration * 60_000));
              }}
            >
              <div className="mb-1 flex items-center gap-1 px-0.5">
                <span
                  className={cn(
                    "text-[15px] leading-none font-bold",
                    otherMonth && "font-semibold text-muted-foreground",
                    isHoliday(annotation) && "text-holiday",
                    isSameDay(day, today) && "text-onair",
                  )}
                >
                  {day.getDate()}
                </span>
                <MoonMark annotation={annotation} className="ml-auto" />
              </div>
              <HolidayLabel annotation={annotation} className="mb-0.5 px-0.5" />
              {dayEvents.slice(0, maxChips).map((e) => (
                <button
                  key={eventKey(e)}
                  type="button"
                  onClick={() => onSelectEvent(e)}
                  className="mb-0.5 flex h-5 w-full items-center rounded-[3px] px-1.5 text-left text-[12px] font-semibold outline-none hover:brightness-95 dark:hover:brightness-125 focus-visible:ring-2 focus-visible:ring-ring"
                  style={{ ...eventSurface(calendarColor(calendars, e.calendar_id), e.status === "free", e), borderLeftWidth: 3 }}
                >
                  <EventIcon name={e.icon} className="mr-1 size-3 shrink-0" />
                  <span className="truncate">{e.title}</span>
                  {!e.all_day && (
                    <span className="ml-auto hidden shrink-0 pl-1.5 text-[11px] text-foreground/70 @min-[190px]:inline">{formatTime(eventInterval(e).start)}</span>
                  )}
                </button>
              ))}
              {hidden > 0 && (
                <button type="button" onClick={() => onShowDay(day)} className="block h-5 rounded-[3px] px-1 text-[12px] font-semibold text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring">
                  {t("calendar.month.more", { count: hidden })}
                </button>
              )}
            </div>,
          );
          return cells;
        })}
      </div>
    </div>
  );
}
