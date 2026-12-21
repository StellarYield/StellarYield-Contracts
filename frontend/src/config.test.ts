import { afterEach, describe, expect, it, vi } from "vitest";
import { parseExtraVaults } from "./config";

describe("parseExtraVaults", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("keeps valid contract IDs and preserves their order", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const isValidContract = (address: string) => address === "CVALID" || address === "CVALID2";

    expect(parseExtraVaults(" CVALID, CVALID2 ", isValidContract)).toEqual(["CVALID", "CVALID2"]);
    expect(warn).not.toHaveBeenCalled();
  });

  it("skips invalid entries and warns with the offending value", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});

    expect(parseExtraVaults("CVALID,not-a-contract,CVALID2", (address) => address.startsWith("CVALID"))).toEqual(["CVALID", "CVALID2"]);
    expect(warn).toHaveBeenCalledOnce();
    expect(warn).toHaveBeenCalledWith(expect.stringContaining("not-a-contract"));
    expect(warn).toHaveBeenCalledWith(expect.stringContaining("VITE_EXTRA_VAULTS"));
  });

  it("ignores blank entries without warning", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});

    expect(parseExtraVaults(" ,  ,\t", () => false)).toEqual([]);
    expect(warn).not.toHaveBeenCalled();
  });
});
