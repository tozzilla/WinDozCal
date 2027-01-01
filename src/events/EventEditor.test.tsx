import { QueryClientProvider } from "@tanstack/react-query";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import { calendarService } from "@/providers/calendarService";
import { queryClient } from "@/providers/queries";
import { useEditorStore } from "@/stores/editorStore";
import { EventEditor } from "./EventEditor";

(globalThis as unknown as { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

// jsdom non ha scrollIntoView, usato da ScopeChoice.
Element.prototype.scrollIntoView = () => {};

const flush = () => act(async () => { await new Promise((r) => setTimeout(r, 0)); });
const type = (input: HTMLInputElement, text: string) =>
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, text);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });

afterEach(() => {
  act(() => useEditorStore.getState().close());
  queryClient.clear();
});

describe("EventEditor", () => {
  it("salva gli orari appena scritti anche se il campo non ha perso il fuoco", async () => {
    await calendarService.createLocalAccount("Test");
    await queryClient.fetchQuery({ queryKey: ["calendars"], queryFn: () => calendarService.listCalendars() });
    await queryClient.fetchQuery({ queryKey: ["settings"], queryFn: () => calendarService.getSettings() });
    const spy = vi.spyOn(calendarService, "createEvent");
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);
    act(() => root.render(<QueryClientProvider client={queryClient}><EventEditor /></QueryClientProvider>));
    act(() => useEditorStore.getState().openNew({ start: new Date(2026, 9, 6, 10), end: new Date(2026, 9, 6, 11) }, { title: "Prova", allDay: false }));
    const field = (label: string) => [...host.querySelectorAll("label")].find((l) => l.textContent === label)!.control as HTMLInputElement;
    type(field("Ora inizio"), "8:15 pm");
    type(field("Ora fine"), "2130");
    // Invio del modulo senza `blur`, come farebbe una scorciatoia di salvataggio.
    act(() => host.querySelector("form")!.requestSubmit());
    for (let i = 0; i < 50 && !spy.mock.calls.length; i++) await flush();
    const saved = spy.mock.calls[0][0];
    expect([saved.start, saved.end].map((s) => s.slice(0, 16))).toEqual(["2026-10-06T20:15", "2026-10-06T21:30"]);
    act(() => root.unmount());
    host.remove();
    spy.mockRestore();
  });

  it("un orario non valido blocca il clic su Salva invece di salvare quello vecchio", async () => {
    await calendarService.createLocalAccount("Test");
    await queryClient.fetchQuery({ queryKey: ["calendars"], queryFn: () => calendarService.listCalendars() });
    await queryClient.fetchQuery({ queryKey: ["settings"], queryFn: () => calendarService.getSettings() });
    const spy = vi.spyOn(calendarService, "createEvent");
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);
    act(() => root.render(<QueryClientProvider client={queryClient}><EventEditor /></QueryClientProvider>));
    act(() => useEditorStore.getState().openNew({ start: new Date(2026, 9, 6, 10), end: new Date(2026, 9, 6, 11) }, { title: "Prova", allDay: false }));
    const start = [...host.querySelectorAll("label")].find((l) => l.textContent === "Ora inizio")!.control as HTMLInputElement;
    const save = [...host.querySelectorAll("button")].find((b) => b.textContent === "Salva")!;
    const leaveAndSave = () => {
      act(() => void start.dispatchEvent(new FocusEvent("focusout", { bubbles: true })));
      act(() => save.click());
    };
    type(start, "9h30");
    leaveAndSave();
    for (let i = 0; i < 10; i++) await flush();
    expect(spy).not.toHaveBeenCalled();
    expect([start.value, useEditorStore.getState().open]).toEqual(["9h30", true]);
    type(start, "9:30");
    leaveAndSave();
    for (let i = 0; i < 50 && !spy.mock.calls.length; i++) await flush();
    expect(spy.mock.calls[0][0].start.slice(0, 16)).toBe("2026-10-06T09:30");
    act(() => root.unmount());
    host.remove();
    spy.mockRestore();
  });

  it("un orario non valido blocca anche la scelta della portata di un'occorrenza", async () => {
    await calendarService.createLocalAccount("Test");
    const calendars = await queryClient.fetchQuery({ queryKey: ["calendars"], queryFn: () => calendarService.listCalendars() });
    const series = await calendarService.createEvent(
      {
        calendar_id: calendars.find((c) => !c.read_only)!.id, title: "Serie", description: null, location: null, start: "2026-10-06T10:00:00+02:00",
        end: "2026-10-06T11:00:00+02:00", timezone: "Europe/Rome", all_day: false, recurrence_rule: "RRULE:FREQ=DAILY", status: "busy",
        conference_url: null, color: null, icon: null, pattern: null,
      },
      [],
      [],
    );
    const spy = vi.spyOn(calendarService, "updateOccurrence").mockResolvedValue(series);
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);
    act(() => root.render(<QueryClientProvider client={queryClient}><EventEditor /></QueryClientProvider>));
    act(() => useEditorStore.getState().openExisting({ ...series.event, occurrence_start: series.event.start }));
    const button = (text: string) => [...host.querySelectorAll("button")].find((b) => b.textContent === text);
    for (let i = 0; i < 50 && !button("Salva"); i++) await flush();
    act(() => button("Salva")!.click());
    for (let i = 0; i < 50 && !button("Solo questo evento"); i++) await flush();
    const start = [...host.querySelectorAll("label")].find((l) => l.textContent === "Ora inizio")!.control as HTMLInputElement;
    type(start, "9h30");
    act(() => button("Solo questo evento")!.click());
    for (let i = 0; i < 10; i++) await flush();
    expect(spy).not.toHaveBeenCalled();
    type(start, "9:30");
    act(() => button("Solo questo evento")!.click());
    for (let i = 0; i < 50 && !spy.mock.calls.length; i++) await flush();
    expect(spy.mock.calls[0][2].start.slice(0, 16)).toBe("2026-10-06T09:30");
    act(() => root.unmount());
    host.remove();
    spy.mockRestore();
  });
});
