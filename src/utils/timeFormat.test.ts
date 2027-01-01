import { afterEach, describe, expect, it } from "vitest";
import { setLanguage } from "@/i18n";
import { formatHour, formatMinutes, formatTime } from "./date";
import { parseTimeText, setTimeFormat } from "./timeFormat";

const at = (h: number, m = 0) => new Date(2026, 9, 6, h, m);

afterEach(() => {
  setTimeFormat("24h");
  setLanguage("it");
});

describe("formato orario (ADR 026)", () => {
  it("a 24 ore scrive sempre due cifre", () => {
    expect([at(0), at(9, 30), at(21, 5)].map(formatTime)).toEqual(["00:00", "09:30", "21:05"]);
    expect([0, 9, 13].map(formatHour)).toEqual(["00:00", "09:00", "13:00"]);
  });

  it("a 12 ore usa AM/PM, uguale in tutte le lingue", () => {
    setTimeFormat("12h");
    for (const lang of ["it", "en", "es", "fr", "de"] as const) {
      setLanguage(lang);
      expect([at(0), at(9, 30), at(12), at(21, 5)].map(formatTime)).toEqual(["12:00 AM", "9:30 AM", "12:00 PM", "9:05 PM"]);
    }
    expect([0, 9, 12, 13].map(formatHour)).toEqual(["12 AM", "9 AM", "12 PM", "1 PM"]);
  });

  it("la fine giornata è 24:00 a 24 ore e 12:00 AM a 12", () => {
    expect(formatMinutes(1440)).toBe("24:00");
    setTimeFormat("12h");
    expect(formatMinutes(1440)).toBe("12:00 AM");
  });
});

describe("parseTimeText", () => {
  it.each([
    ["21:30", "21:30"], ["9:30", "09:30"], ["930", "09:30"], ["2130", "21:30"], ["9", "09:00"], ["9pm", "21:00"],
    ["9:30 pm", "21:30"], ["9:30 p.m.", "21:30"], ["9:30 P. M.", "21:30"], ["12am", "00:00"], ["12 PM", "12:00"], [" 0:05 ", "00:05"],
  ])("legge %s", (text, value) => expect(parseTimeText(text)).toBe(value));

  it.each(["", "abc", "24:00", "9:60", "9:3", "13 pm", "0 am", "12345"])("rifiuta %j", (text) => expect(parseTimeText(text)).toBeNull());
});
