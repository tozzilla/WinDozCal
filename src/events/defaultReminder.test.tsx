import { QueryClientProvider } from "@tanstack/react-query";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { calendarService } from "@/providers/calendarService";
import { keys, queryClient } from "@/providers/queries";
import { useEditorStore } from "@/stores/editorStore";
import { useUiStore } from "@/stores/uiStore";
import { DEFAULT_SETTINGS, type Settings } from "@/types";
import { EventEditor } from "./EventEditor";
import { QuickAdd } from "./QuickAdd";

(globalThis as unknown as { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
Element.prototype.scrollIntoView = () => {};

const SETTINGS: Settings = { ...DEFAULT_SETTINGS, default_reminder: 15 };
const SLOT = { start: new Date(2026, 9, 6, 10), end: new Date(2026, 9, 6, 11) };
const POPUP_15 = [{ minutes_before: 15, type: "popup" }];

let host: HTMLDivElement;
let root: Root;

const flush = () => act(async () => { await new Promise((r) => setTimeout(r, 0)); });
const until = async (ready: () => unknown) => {
  for (let i = 0; i < 50 && !ready(); i++) await flush();
  expect(ready()).toBeTruthy();
};
const button = (text: string) => [...host.querySelectorAll("button")].find((b) => b.textContent === text);
const removeButtons = () => [...host.querySelectorAll<HTMLButtonElement>('button[aria-label^="Rimuovi promemoria"]')];
const openNew = (allDay = false) => act(() => useEditorStore.getState().openNew(SLOT, { title: "Prova", allDay }));
const toggleAllDay = () => act(() => host.querySelector<HTMLInputElement>("input[type=checkbox]")!.click());
/** Salva l'evento nuovo aperto nell'editor e restituisce i promemoria inviati. */
const save = async () => {
  const spy = vi.spyOn(calendarService, "createEvent");
  act(() => button("Salva")!.click());
  await until(() => spy.mock.calls.length);
  return spy.mock.calls[0][2];
};

beforeEach(async () => {
  await calendarService.createLocalAccount("Test");
  await queryClient.fetchQuery({ queryKey: keys.calendars, queryFn: () => calendarService.listCalendars() });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  act(() => root.render(<QueryClientProvider client={queryClient}><EventEditor /><QuickAdd /></QueryClientProvider>));
});

afterEach(() => {
  act(() => {
    useEditorStore.getState().close();
    useUiStore.getState().setQuickAddOpen(false);
  });
  act(() => root.unmount());
  host.remove();
  queryClient.clear();
  vi.restoreAllMocks();
});

const loadSettings = () => act(() => void queryClient.setQueryData(keys.settings, SETTINGS));

it("un evento nuovo con orario prende il promemoria predefinito", async () => {
  loadSettings();
  openNew();
  expect(await save()).toEqual(POPUP_15);
});

it("Tutto il giorno lo toglie e lo rimette finché l'elenco non è toccato", async () => {
  loadSettings();
  openNew();
  toggleAllDay();
  expect(removeButtons()).toHaveLength(0);
  toggleAllDay();
  expect(removeButtons()).toHaveLength(1);
  // Tolto a mano: non torna più.
  act(() => removeButtons()[0].click());
  toggleAllDay();
  toggleAllDay();
  expect(removeButtons()).toHaveLength(0);
  // Una nuova apertura riparte dal predefinito.
  act(() => useEditorStore.getState().close());
  openNew();
  expect(removeButtons()).toHaveLength(1);
});

it("un evento esistente non lo riceve, neanche cambiando Tutto il giorno", async () => {
  loadSettings();
  const calendar = (await calendarService.listCalendars()).find((c) => !c.read_only)!;
  const { event } = await calendarService.createEvent(
    {
      calendar_id: calendar.id, title: "Vecchio", description: null, location: null, start: "2026-10-06T10:00:00+02:00", end: "2026-10-06T11:00:00+02:00",
      timezone: "Europe/Rome", all_day: false, recurrence_rule: null, status: "busy", conference_url: null, color: null, icon: null, pattern: null,
    },
    [],
    [],
  );
  act(() => useEditorStore.getState().openExisting(event));
  await until(() => button("Salva"));
  toggleAllDay();
  toggleAllDay();
  expect(removeButtons()).toHaveLength(0);
});

it("l'editor aperto prima delle impostazioni le aspetta e si può chiudere", async () => {
  queryClient.removeQueries({ queryKey: keys.settings });
  let answer!: (s: Settings) => void;
  vi.spyOn(calendarService, "getSettings").mockImplementation(() => new Promise((r) => { answer = r; }));
  act(() => root.render(<QueryClientProvider client={queryClient} key="attesa"><EventEditor /></QueryClientProvider>));
  openNew();
  expect(button("Salva")).toBeUndefined();
  expect(host.textContent).not.toBe("");
  act(() => useEditorStore.getState().close());
  expect(host.textContent).toBe("");
  openNew();
  await act(async () => answer(SETTINGS));
  await until(() => button("Salva"));
  expect(removeButtons()).toHaveLength(1);
});

it("se le impostazioni non si leggono l'editor si apre con i default", async () => {
  queryClient.removeQueries({ queryKey: keys.settings });
  vi.spyOn(calendarService, "getSettings").mockRejectedValue(new Error("ipc"));
  act(() => root.render(<QueryClientProvider client={queryClient} key="errore"><EventEditor /></QueryClientProvider>));
  openNew();
  await until(() => button("Salva"));
  expect(removeButtons()).toHaveLength(0);
});

const quickAdd = (text: string) => {
  act(() => useUiStore.getState().setQuickAddOpen(true));
  const input = host.querySelector<HTMLInputElement>("[role=dialog] input")!;
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, text);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
};

it.each([
  ["Cena domani alle 20", POPUP_15],
  ["Ferie 12 ottobre", []],
])("Quick Add: %s", async (text, expected) => {
  loadSettings();
  const spy = vi.spyOn(calendarService, "createEvent");
  quickAdd(text);
  act(() => host.querySelector<HTMLFormElement>("form[role=dialog]")!.requestSubmit());
  await until(() => spy.mock.calls.length);
  expect(spy.mock.calls[0][2]).toEqual(expected);
});

it.each([
  ["Cena domani alle 20", 1],
  ["Ferie 12 ottobre", 0],
])("Quick Add › Altre opzioni: %s", async (text, count) => {
  loadSettings();
  quickAdd(text);
  act(() => host.querySelector<HTMLButtonElement>("form[role=dialog] button[type=button]")!.click());
  await until(() => button("Salva"));
  expect(removeButtons()).toHaveLength(count);
});
