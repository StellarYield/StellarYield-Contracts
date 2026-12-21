import { describe, expect, it } from "vitest";
import { TvlPubSub, type VaultTvlUpdatePayload } from "./tvlPubSub.js";

const update: VaultTvlUpdatePayload = {
  contractId: "VAULT1",
  tvlUsd: "123.45",
  snapshotAt: "2025-01-01T00:00:00.000Z",
};

describe("TvlPubSub", () => {
  it("delivers a published update to multiple subscribers", async () => {
    const pubSub = new TvlPubSub();
    const first = pubSub.asyncIterator();
    const second = pubSub.asyncIterator();
    const firstUpdate = first.next();
    const secondUpdate = second.next();

    pubSub.publish(update);

    await expect(firstUpdate).resolves.toEqual({ value: update, done: false });
    await expect(secondUpdate).resolves.toEqual({ value: update, done: false });

    await first.return?.();
    await second.return?.();
  });

  it("delivers only matching updates to a contract subscription", async () => {
    const pubSub = new TvlPubSub();
    const subscription = pubSub.asyncIterator("VAULT1");
    const pendingUpdate = subscription.next();

    pubSub.publish({ ...update, contractId: "VAULT2" });
    pubSub.publish(update);

    await expect(pendingUpdate).resolves.toEqual({ value: update, done: false });
    await subscription.return?.();
  });

  it("unsubscribes and resolves pending reads as complete", async () => {
    const pubSub = new TvlPubSub();
    const subscription = pubSub.asyncIterator();
    const pendingUpdate = subscription.next();

    await subscription.return?.();

    await expect(pendingUpdate).resolves.toEqual({
      value: undefined,
      done: true,
    });
    expect(pubSub.listenerCount("vaultTvlUpdated")).toBe(0);
  });
});
