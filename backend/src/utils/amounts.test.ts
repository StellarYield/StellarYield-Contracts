import { describe, expect, it } from "vitest";
import { fromDecimal, toDecimal } from "./amounts.js";

describe("toDecimal", () => {
  it("formats zero at the requested precision", () => {
    expect(toDecimal(0n, 7)).toBe("0.0000000");
    expect(toDecimal(0n, 0)).toBe("0");
  });

  it("preserves the sign of negative amounts", () => {
    expect(toDecimal(-12345678n, 7)).toBe("-1.2345678");
  });

  it("formats the maximum signed i128 without losing precision", () => {
    expect(toDecimal(170141183460469231731687303715884105727n, 7)).toBe(
      "17014118346046923173168730371588.4105727",
    );
  });

  it("pads and retains exactly the requested fractional precision", () => {
    expect(toDecimal(1n, 3)).toBe("0.001");
    expect(toDecimal(1200n, 4)).toBe("0.1200");
  });
});

describe("fromDecimal", () => {
  it("parses zero at the requested precision", () => {
    expect(fromDecimal("0.00", 2)).toBe(0n);
    expect(fromDecimal("0", 0)).toBe(0n);
  });

  it("preserves negative values", () => {
    expect(fromDecimal("-1.23", 2)).toBe(-123n);
  });

  it("parses the maximum signed i128 without losing precision", () => {
    expect(fromDecimal("170141183460469231731687303715884105727", 0)).toBe(
      170141183460469231731687303715884105727n,
    );
  });

  it("pads fractional digits and rejects excess precision", () => {
    expect(fromDecimal("1.2", 3)).toBe(1200n);
    expect(() => fromDecimal("1.234", 2)).toThrow(
      'Fractional part "234" exceeds maximum allowed decimals of 2',
    );
  });
});
