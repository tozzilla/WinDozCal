import { expect, it } from "vitest";
import { WHEEL_IDLE, wheelStep, type WheelSample } from "./monthWheel";

/** Passi prodotti da una sequenza di `[ms, deltaY, altri campi]`. */
function steps(events: [number, number, Partial<WheelSample>?][]): number[] {
  let state = WHEEL_IDLE;
  return events.map(([timeStamp, deltaY, rest]) => {
    const next = wheelStep(state, { deltaX: 0, deltaMode: 0, ctrlKey: false, shiftKey: false, timeStamp, deltaY, ...rest });
    state = next.state;
    return next.step;
  });
}

it("uno scatto di rotella cambia un mese, giù avanti e su indietro", () => {
  expect(steps([[0, 100], [400, 100], [800, -120]])).toEqual([1, 1, -1]);
});

it("girando in fretta conta al massimo uno scatto ogni 250 ms", () => {
  expect(steps([[0, 100], [80, 100], [220, 100], [260, 100], [300, 100]])).toEqual([1, 0, 0, 1, 0]);
});

it("i delta piccoli si sommano fino alla soglia e una pausa li azzera", () => {
  expect(steps([[0, 40], [20, 40], [40, 40]])).toEqual([0, 0, 1]);
  expect(steps([[0, 60], [250, 60]])).toEqual([0, 0]);
});

it("la coda d'inerzia del touchpad non cambia altri mesi, un gesto nuovo sì", () => {
  const swipe = Array.from({ length: 60 }, (_, i): [number, number] => [i * 16, Math.max(2, 60 - i)]);
  expect(steps(swipe).filter(Boolean)).toEqual([1]);
  expect(steps([...swipe, [1200, 60], [1216, 60]]).filter(Boolean)).toEqual([1, 1]);
});

it("il cambio di verso azzera la somma ma non il blocco", () => {
  expect(steps([[0, 60], [20, -60], [40, -60]])).toEqual([0, 0, -1]);
  expect(steps([[0, 100], [100, -100], [200, -20], [300, -60], [320, -60]])).toEqual([1, 0, 0, 0, 0]);
});

it("normalizza righe e pagine", () => {
  expect(steps([[0, 3, { deltaMode: 1 }]])).toEqual([1]);
  expect(steps([[0, -1, { deltaMode: 2 }]])).toEqual([-1]);
});

it("ignora Ctrl, Shift e i gesti orizzontali", () => {
  expect(steps([[0, 100, { ctrlKey: true }], [10, 100, { shiftKey: true }], [20, 100, { deltaX: 150 }]])).toEqual([0, 0, 0]);
});
