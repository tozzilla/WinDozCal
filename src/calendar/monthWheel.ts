/**
 * Rotella nella vista Mese (ADR 027): decide quando un flusso di eventi `wheel` cambia mese.
 * Uno scatto di rotella cambia un mese; un gesto di touchpad ne cambia uno e la sua coda d'inerzia nessuno.
 */

/** Delta verticale, in pixel, che vale un mese. */
export const STEP_PX = 100;
/** Dopo un cambio nessun evento conta per questo tempo. */
export const BLOCK_MS = 250;
/** Silenzio dopo il quale il gesto è finito. */
export const PAUSE_MS = 200;
/** Tre righe (lo scatto standard di Windows) valgono un passo. */
const LINE_PX = 34;

export interface WheelSample {
  deltaX: number;
  deltaY: number;
  deltaMode: number;
  ctrlKey: boolean;
  shiftKey: boolean;
  /** Millisecondi, da una qualunque origine fissa. */
  timeStamp: number;
}

export interface WheelState {
  sum: number;
  lastEvent: number;
  lastStep: number;
  /** Il gesto ha già cambiato mese: fino alla pausa contano solo scatti interi. */
  stepped: boolean;
}

export const WHEEL_IDLE: WheelState = { sum: 0, lastEvent: -Infinity, lastStep: -Infinity, stepped: false };

/** Nuovo stato e mese da raggiungere: +1 successivo (giù), -1 precedente, 0 nessun cambio. */
export function wheelStep(state: WheelState, e: WheelSample): { state: WheelState; step: 1 | -1 | 0 } {
  // Ctrl è lo zoom, Shift lo scorrimento orizzontale: non fanno parte del gesto.
  if (e.ctrlKey || e.shiftKey || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return { state, step: 0 };
  const delta = e.deltaY * (e.deltaMode === 1 ? LINE_PX : e.deltaMode === 2 ? STEP_PX : 1);
  const now = e.timeStamp;
  if (now - state.lastStep < BLOCK_MS) return { state: { ...state, lastEvent: now }, step: 0 };

  const paused = now - state.lastEvent >= PAUSE_MS;
  const stepped = state.stepped && !paused;
  const keep = !paused && !stepped && Math.sign(state.sum) === Math.sign(delta);
  const sum = (keep ? state.sum : 0) + delta;
  if (Math.abs(sum) >= STEP_PX) return { state: { sum: 0, lastEvent: now, lastStep: now, stepped: true }, step: delta > 0 ? 1 : -1 };
  return { state: { ...state, sum: stepped ? 0 : sum, lastEvent: now, stepped }, step: 0 };
}
