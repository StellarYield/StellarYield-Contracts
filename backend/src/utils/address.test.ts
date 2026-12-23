import { describe, expect, it } from "vitest";
import { Keypair, StrKey } from "@stellar/stellar-sdk";
import { classifyAddress } from "./address.js";

describe("classifyAddress", () => {
  it("classifies valid G and C addresses", () => {
    expect(classifyAddress(Keypair.random().publicKey())).toBe("account");

    const contract = StrKey.encodeContract(Buffer.alloc(32, 1));
    expect(classifyAddress(contract)).toBe("contract");
  });

  it("rejects invalid checksums", () => {
    const account = Keypair.random().publicKey();
    const replaced = account.endsWith("A") ? "B" : "A";
    expect(classifyAddress(`${account.slice(0, -1)}${replaced}`)).toBe("invalid");

    const contract = StrKey.encodeContract(Buffer.alloc(32, 2));
    const contractReplaced = contract.endsWith("A") ? "B" : "A";
    expect(classifyAddress(`${contract.slice(0, -1)}${contractReplaced}`)).toBe("invalid");
  });

  it("rejects wrong lengths", () => {
    expect(classifyAddress("G")).toBe("invalid");
    expect(classifyAddress("C".repeat(55))).toBe("invalid");
  });

  it("rejects empty input", () => {
    expect(classifyAddress("")).toBe("invalid");
  });
});
