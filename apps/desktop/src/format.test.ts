import { describe, expect, it } from "vitest";
import { formatMetres } from "./format";

describe("formatMetres", () => {
  it("formats micrometres as metres with 3 decimals", () => {
    expect(formatMetres(25_900_000)).toBe("25.900 m");
    expect(formatMetres(0)).toBe("0.000 m");
    expect(formatMetres(1)).toBe("0.000 m");
  });
  it("rejects non-integers", () => {
    expect(() => formatMetres(1.5)).toThrow(RangeError);
    expect(() => formatMetres(NaN)).toThrow(RangeError);
  });
});
