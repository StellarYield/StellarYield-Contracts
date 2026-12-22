import { describe, expect, it } from "vitest";
import { serializeAmounts } from "./serializeAmounts.js";

describe("serializeAmounts", () => {
  it("converts bigint values to decimal strings", () => {
    expect(JSON.stringify(12345678901234567890n, serializeAmounts)).toBe(
      '"12345678901234567890"',
    );
  });

  it("converts bigint values in nested objects", () => {
    const value = { amount: 123n, nested: { amount: -456n } };

    expect(JSON.stringify(value, serializeAmounts)).toBe(
      '{"amount":"123","nested":{"amount":"-456"}}',
    );
  });

  it("converts bigint values in arrays", () => {
    expect(JSON.stringify([1n, { amount: 2n }], serializeAmounts)).toBe(
      '["1",{"amount":"2"}]',
    );
  });

  it("leaves non-bigint values unchanged", () => {
    const value = { count: 42, label: "amount", enabled: true, missing: null };

    expect(serializeAmounts("value", value)).toBe(value);
    expect(JSON.stringify(value, serializeAmounts)).toBe(
      '{"count":42,"label":"amount","enabled":true,"missing":null}',
    );
  });
});
