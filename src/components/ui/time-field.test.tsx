import { act, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { setTimeFormat } from "@/utils/timeFormat";
import { TimeField } from "./time-field";

(globalThis as unknown as { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root;
let input: HTMLInputElement;
let current: string;

function Host({ initial }: { initial: string }) {
  const [value, setValue] = useState(initial);
  current = value;
  return <TimeField value={value} onChange={setValue} invalidMessage="Ora non valida" />;
}

const mount = (initial: string) => {
  act(() => root.render(<Host key={initial} initial={initial} />));
  input = document.querySelector("input")!;
};
const type = (text: string) =>
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, text);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
const press = (key: string) => {
  const e = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true });
  act(() => void input.dispatchEvent(e));
  return e;
};
const blur = () => act(() => void input.dispatchEvent(new FocusEvent("focusout", { bubbles: true })));

beforeEach(() => {
  const host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  document.body.replaceChildren();
  setTimeFormat("24h");
});

describe("TimeField", () => {
  it("mostra il formato scelto e segue il cambio, con valore sempre HH:MM", () => {
    mount("21:30");
    expect(input.value).toBe("21:30");
    act(() => setTimeFormat("12h"));
    expect(input.value).toBe("9:30 PM");
    expect(current).toBe("21:30");
  });

  it("comunica il valore mentre si scrive e riscrive il testo all'uscita e con Invio", () => {
    setTimeFormat("12h");
    mount("10:00");
    type("930");
    expect([input.value, current]).toEqual(["930", "09:30"]);
    blur();
    expect(input.value).toBe("9:30 AM");
    type("9pm");
    expect(press("Enter").defaultPrevented).toBe(false);
    expect([input.value, current]).toEqual(["9:00 PM", "21:00"]);
  });

  it("un testo non valido torna all'ultimo valore valido, non a quelli intermedi", () => {
    mount("10:00");
    for (const text of ["2", "21", "21:", "21:7", "21:75"]) type(text);
    expect(current).toBe("10:00");
    expect(press("Enter").defaultPrevented).toBe(true);
    expect(input.value).toBe("10:00");
  });

  it("un testo non valido resta all'uscita e blocca il modulo finché non si corregge", () => {
    mount("10:00");
    const fixes = [() => type("9:30"), () => press("ArrowUp"), () => press("Enter")];
    for (const fix of fixes) {
      type("9h30");
      blur();
      expect([input.value, input.validationMessage]).toEqual(["9h30", "Ora non valida"]);
      fix();
      expect(input.checkValidity()).toBe(true);
    }
  });

  it("le frecce spostano di 15 minuti senza superare la mezzanotte", () => {
    mount("23:40");
    press("ArrowUp");
    expect(current).toBe("23:55");
    press("ArrowUp");
    expect(current).toBe("23:59");
    mount("00:10");
    press("ArrowDown");
    expect(current).toBe("00:00");
    press("ArrowDown");
    expect(current).toBe("00:00");
  });
});
