import { useMemo, useState } from "react";
import { errorText, useT } from "@/i18n";
import { renderers } from "@/calendar/renderers";
import { ScopeChoice } from "@/events/ScopeChoice";
import { toNewEvent, type SeriesScope } from "@/events/seriesEdit";
import type { ViewPrefs } from "@/calendar/types";
import { fetchEventDetail, useCalendars, useChangeEventTime, useEvents, usePreferences, useSaveOccurrence } from "@/providers/queries";
import { useEditorStore } from "@/stores/editorStore";
import { useUiStore } from "@/stores/uiStore";
import type { Event } from "@/types";
import { formatTime, toIsoWithOffset } from "@/utils/date";
import { useTimeFormat } from "@/utils/timeFormat";
import { occurrenceRef } from "@/utils/events";
import { buildAnnotations } from "@/utils/annotations";

/** Collega store, Calendar Service e renderer: conosce solo l'interfaccia `CalendarRenderer`. */
export function CalendarSurface() {
  const t = useT();
  useTimeFormat();
  const { view, currentDate, compact, setView, setCurrentDate, setNotice } = useUiStore();
  const { openNew, openExisting } = useEditorStore();
  const settings = usePreferences();
  const prefs: ViewPrefs = {
    weekStartsOn: settings.week_start,
    workStart: settings.work_start,
    workEnd: settings.work_end,
    defaultDuration: settings.default_duration,
    compact,
    showWeekNumbers: settings.show_week_numbers,
  };
  const renderer = renderers[view];
  const range = renderer.getRange(currentDate, prefs);
  const startMs = range.start.getTime();
  const endMs = range.end.getTime();
  // Festività e fasi lunari (ADR 024): calcolate in locale sul range della vista, non sono eventi.
  const annotations = useMemo(
    () => buildAnnotations(new Date(startMs), new Date(endMs), { holidayCountry: settings.holiday_country, moonPhases: settings.show_moon_phases }),
    [startMs, endMs, settings.holiday_country, settings.show_moon_phases],
  );
  const { data: events = [] } = useEvents(toIsoWithOffset(range.start), toIsoWithOffset(range.end));
  const { data: calendars = [] } = useCalendars();
  const changeTime = useChangeEventTime();
  const saveOccurrence = useSaveOccurrence();
  /** Occorrenza di serie trascinata, in attesa della scelta della portata (PRD §10). */
  const [pendingMove, setPendingMove] = useState<{ event: Event; start: Date; end: Date } | null>(null);

  const moveOccurrence = async (scope: SeriesScope) => {
    if (!pendingMove) return;
    const { event, start, end } = pendingMove;
    const ref = occurrenceRef(event);
    setPendingMove(null);
    if (!ref) return;
    try {
      const series = await fetchEventDetail(ref.seriesId);
      await saveOccurrence.mutateAsync({
        ref,
        scope,
        fields: { ...toNewEvent(series.event), start: toIsoWithOffset(start), end: toIsoWithOffset(end) },
        attendees: series.attendees.map((a) => ({ email: a.email, name: a.name })),
        reminders: series.reminders.map((r) => ({ minutes_before: r.minutes_before, type: r.type })),
      });
    } catch (err) {
      setNotice(t("shell.move.failed", { error: errorText(err) }));
    }
  };

  return (
    <div className="min-h-0 flex-1">
      <renderer.Component
        date={currentDate}
        prefs={prefs}
        events={events}
        calendars={calendars}
        annotations={annotations}
        onSelectSlot={(start, end) => openNew({ start, end })}
        onSelectEvent={openExisting}
        onChangeEventTime={(event, start, end) => {
          // Le eccezioni sono eventi a sé: si spostano direttamente. Le occorrenze espanse chiedono la portata.
          const ref = occurrenceRef(event);
          if (ref && !ref.isException) return setPendingMove({ event, start, end });
          changeTime.mutate(
            { event, start: toIsoWithOffset(start), end: toIsoWithOffset(end) },
            { onError: (err) => setNotice(t("shell.move.failed", { error: errorText(err) })) },
          );
        }}
        onNotice={setNotice}
        onNavigate={(direction) => setCurrentDate(renderer.navigate(currentDate, direction))}
        onShowDay={(day) => {
          setCurrentDate(day);
          setView("day");
        }}
      />
      {pendingMove && (
        <div className="fixed inset-0 z-50 flex items-center justify-center scrim bg-rail/45 p-4" onClick={(e) => e.target === e.currentTarget && setPendingMove(null)}>
          <div className="w-full max-w-lg rounded-[8px] border panel bg-popover p-5 text-popover-foreground shadow-[0_18px_48px_rgb(16_20_42/0.28)]">
            <ScopeChoice
              question={t("shell.move.question", { title: pendingMove.event.title, start: formatTime(pendingMove.start), end: formatTime(pendingMove.end) })}
              note={t("shell.move.note")}
              onChoose={(scope) => void moveOccurrence(scope)}
              onCancel={() => setPendingMove(null)}
            />
          </div>
        </div>
      )}
    </div>
  );
}
