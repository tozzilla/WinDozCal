/** Misure in px della cella del Mese: numero del giorno con i margini, riga di evento, etichetta della festività. */
const CELL_HEADER = 31;
const CHIP_ROW = 22;
const HOLIDAY_ROW = 16;
/** Prima della misura (e dove non c'è layout) si parte da tre righe. */
const DEFAULT_ROWS = 3;

/**
 * Eventi da mostrare in una cella alta `rowHeight`: tutti se ci stanno, altrimenti una riga resta a "+N altri",
 * così nessun evento viene tagliato a metà.
 */
export function visibleChips(total: number, rowHeight: number, holiday: boolean): number {
  const free = rowHeight - CELL_HEADER - (holiday ? HOLIDAY_ROW : 0);
  const rows = rowHeight > 0 ? Math.max(1, Math.floor(free / CHIP_ROW)) : DEFAULT_ROWS;
  return total <= rows ? total : rows - 1;
}
