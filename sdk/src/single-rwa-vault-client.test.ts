import { describe, it, expect } from "vitest";
import { scValToNative } from "@stellar/stellar-sdk";
import { SingleRwaVaultClient } from "./single-rwa-vault-client.js";
import type { SorobanOperation } from "./transaction.js";

const CONTRACT_ID = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD2KM";
const ADDR = "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7";

/** Decode the contract method name and native argument values from a built operation. */
function invoked(op: SorobanOperation): { method: string; args: unknown[] } {
  const invoke = op.body().invokeHostFunctionOp().hostFunction().invokeContract();
  return {
    method: String(invoke.functionName()),
    args: invoke.args().map((arg) => scValToNative(arg)),
  };
}

describe("SingleRwaVaultClient views", () => {
  const client = new SingleRwaVaultClient(CONTRACT_ID);

  it("builds capacity view operations", () => {
    expect(client.maxDepositHeadroom(ADDR)).toBeDefined();
    expect(client.lockUpRemaining(ADDR)).toBeDefined();
    expect(client.sharePriceBps()).toBeDefined();
  });

  it("builds claim preview view operations", () => {
    expect(client.pendingYieldBreakdown(ADDR, 10)).toBeDefined();
    expect(client.previewClaimYieldRange(ADDR, 1, 5)).toBeDefined();
    expect(client.estimateClaimCostHint(ADDR)).toBeDefined();
  });

  it("builds eligibility view operations", () => {
    expect(client.canDeposit(ADDR, 1000n)).toBeDefined();
    expect(client.canRedeem(ADDR, 500n)).toBeDefined();
    expect(client.canWithdraw(ADDR, 1000n)).toBeDefined();
    expect(client.canRequestEarlyRedemption(ADDR, 200n)).toBeDefined();
  });
});

describe("SingleRwaVaultClient epoch history views", () => {
  const client = new SingleRwaVaultClient(CONTRACT_ID);

  it("getEpochRange invokes get_epoch_range with start and end", () => {
    expect(invoked(client.getEpochRange(1, 5))).toEqual({
      method: "get_epoch_range",
      args: [1, 5],
    });
  });

  it("convertToShares invokes convert_to_shares with assets", () => {
    expect(invoked(client.convertToShares(1200n))).toEqual({
      method: "convert_to_shares",
      args: [1200n],
    });
  });

  it("convertToAssets invokes convert_to_assets with shares", () => {
    expect(invoked(client.convertToAssets(800n))).toEqual({
      method: "convert_to_assets",
      args: [800n],
    });
  });

  it("getEpochMetadata invokes get_epoch_metadata with the epoch", () => {
    expect(invoked(client.getEpochMetadata(3))).toEqual({
      method: "get_epoch_metadata",
      args: [3],
    });
  });

  it("pricePerShareHistory invokes price_per_share_history with the epoch", () => {
    expect(invoked(client.pricePerShareHistory(2))).toEqual({
      method: "price_per_share_history",
      args: [2],
    });
  });

  it("activity views invoke get_epoch_activity, get_lifetime_activity, and last_interaction_epoch", () => {
    expect(invoked(client.getEpochActivity(4))).toEqual({
      method: "get_epoch_activity",
      args: [4],
    });
    expect(invoked(client.getLifetimeActivity())).toEqual({
      method: "get_lifetime_activity",
      args: [],
    });
    expect(invoked(client.lastInteractionEpoch(ADDR)).method).toBe("last_interaction_epoch");
  });

  it("fee views invoke operator_fee_bps and estimate_early_redemption_fee", () => {
    expect(invoked(client.operatorFeeBps())).toEqual({
      method: "operator_fee_bps",
      args: [],
    });
    expect(invoked(client.estimateEarlyRedemptionFee(500n))).toEqual({
      method: "estimate_early_redemption_fee",
      args: [500n],
    });
  });

  it("shortfall and funding target wrappers encode method and args", () => {
    const shortfall = invoked(client.resolveYieldShortfall(ADDR, ADDR, 250n));
    expect(shortfall.method).toBe("resolve_yield_shortfall");
    expect(shortfall.args[2]).toBe(250n);

    const target = invoked(client.setFundingTargetWithReason(ADDR, 10000n, "expand"));
    expect(target.method).toBe("set_funding_target_with_reason");
    expect(target.args[1]).toBe(10000n);
    expect(target.args[2]).toBe("expand");
  });

  it("emergency multisig wrappers encode method and args", () => {
    const signers = invoked(client.setEmergencySigners(ADDR, [ADDR], 1));
    expect(signers.method).toBe("set_emergency_signers");
    expect(signers.args[2]).toBe(1);

    expect(invoked(client.proposeEmergencyWithdraw(ADDR, ADDR)).method).toBe(
      "propose_emergency_withdraw",
    );
    expect(invoked(client.approveEmergencyWithdraw(ADDR, 7))).toEqual({
      method: "approve_emergency_withdraw",
      args: [expect.any(String), 7],
    });
    expect(invoked(client.executeEmergencyWithdraw(ADDR, 7))).toEqual({
      method: "execute_emergency_withdraw",
      args: [expect.any(String), 7],
    });
  });
});
