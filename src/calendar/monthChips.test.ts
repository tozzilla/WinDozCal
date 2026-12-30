import { describe, expect, it } from "vitest";
import { visibleChips } from "./monthChips";

describe("visibleChips", () => {
  it("riempie la cella e riserva una riga a \"+N altri\" solo quando serve", () => {
    expect(visibleChips(4, 134, false)).toBe(4);
    expect(visibleChips(5, 134, false)).toBe(3);
    expect(visibleChips(4, 134, true)).toBe(2);
    expect(visibleChips(3, 84, false)).toBe(1);
    expect(visibleChips(1, 40, true)).toBe(1);
  });
});
