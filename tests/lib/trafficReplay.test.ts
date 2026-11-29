import { describe, expect, it, vi } from "vitest";
import type { TrafficReplayEvent, TrafficReplayPage } from "../../src/lib/api/types";
import {
  buildTrafficReplayCatalog,
  buildTrafficReplaySchedule,
  getRecordedCharge,
  loadTrafficReplayEvents,
  toReplayAttempt,
} from "../../src/lib/trafficReplay";

const event = (id: string, created_at: string, overrides: Partial<TrafficReplayEvent> = {}): TrafficReplayEvent => ({
  id, created_at, platform: "codex", client_key: "zcode", account_id: "account-1", account_name: "Account 1",
  success: 1, attempt: 1, duration_ms: 250, requested_model: "client-model", upstream_model: "wire-model",
  price_usd_micros: null, price_cny_micros: null, price_currency: null, price_source: null,
  ...overrides,
});

const page = (events: TrafficReplayEvent[], next_cursor: TrafficReplayPage["next_cursor"]): TrafficReplayPage => ({ events, next_cursor });

describe("traffic replay logic", () => {
  it("loads all pages in order and reports cumulative progress", async () => {
    const fetchPage = vi.fn()
      .mockResolvedValueOnce(page([event("b", "2026-11-29T00:00:02Z")], { created_at: "2026-11-29T00:00:02Z", id: "b" }))
      .mockResolvedValueOnce(page([event("a", "2026-11-29T00:00:01Z")], null));
    const progress: number[] = [];
    const result = await loadTrafficReplayEvents(fetchPage, "since", "until", (count) => progress.push(count));
    expect(result).toEqual({ status: "complete", events: [event("b", "2026-11-29T00:00:02Z"), event("a", "2026-11-29T00:00:01Z")] });
    expect(fetchPage).toHaveBeenNthCalledWith(2, {
      since: "since", until: "until", cursor: { created_at: "2026-11-29T00:00:02Z", id: "b" }, limit: 100,
    });
    expect(progress).toEqual([1, 2]);
  });

  it("does not return partial history as complete after cancellation", async () => {
    const fetchPage = vi.fn().mockResolvedValue(page([event("a", "2026-11-29T00:00:01Z")], { created_at: "2026-11-29T00:00:01Z", id: "a" }));
    const result = await loadTrafficReplayEvents(fetchPage, "since", "until", undefined, () => fetchPage.mock.calls.length > 0);
    expect(result).toEqual({ status: "cancelled", events: [] });
    expect(fetchPage).toHaveBeenCalledTimes(1);
  });

  it("sorts equal-time events stably and compresses gaps by the selected speed", () => {
    const rows = [event("b", "2026-11-29T00:00:10Z"), event("c", "2026-11-29T00:00:20Z"), event("a", "2026-11-29T00:00:10Z")];
    expect(buildTrafficReplaySchedule(rows, 2)).toEqual([
      { event: rows[2], delay_ms: 0 }, { event: rows[0], delay_ms: 0 }, { event: rows[1], delay_ms: 3000 },
    ]);
  });

  it.each([0.5, 1, 2, 4] as const)("uses %s× speed for short event gaps", (speed) => {
    const rows = [event("a", "2026-11-29T00:00:00Z"), event("b", "2026-11-29T00:00:01Z")];
    expect(buildTrafficReplaySchedule(rows, speed)[1].delay_ms).toBe(1000 / speed);
  });

  it("only returns a positive, currency-matched upstream charge", () => {
    expect(getRecordedCharge(event("usd", "2026-11-29T00:00:00Z", {
      price_usd_micros: 12500, price_currency: "usd", price_source: "upstream",
    }))).toEqual({ amount_micros: 12500, currency: "usd" });
    expect(getRecordedCharge(event("cny", "2026-11-29T00:00:00Z", {
      price_cny_micros: 900, price_currency: "CNY", price_source: "upstream",
    }))).toEqual({ amount_micros: 900, currency: "cny" });
    expect(getRecordedCharge(event("estimated", "2026-11-29T00:00:00Z", {
      price_usd_micros: 12500, price_currency: "USD", price_source: "estimated",
    }))).toBeNull();
    expect(getRecordedCharge(event("zero", "2026-11-29T00:00:00Z", {
      price_usd_micros: 0, price_currency: "USD", price_source: "upstream",
    }))).toBeNull();
    expect(getRecordedCharge(event("mismatch", "2026-11-29T00:00:00Z", {
      price_usd_micros: 12500, price_currency: "CNY", price_source: "upstream",
    }))).toBeNull();
  });

  it("builds the replay topology from history and preserves deleted account names", () => {
    const catalog = buildTrafficReplayCatalog([
      event("a", "2026-11-29T00:00:00Z", { account_id: "archived", account_name: "Old account" }),
      event("b", "2026-11-29T00:00:01Z", { account_id: "archived", account_name: "Renamed later", client_key: null }),
    ]);
    expect(catalog.accounts).toHaveLength(1);
    expect(catalog.accounts[0]).toMatchObject({ id: "archived", display_name: "Old account" });
    expect(catalog.accounts[0]).not.toHaveProperty("balance");
    expect(catalog.clients.some((client) => client.client_key === "unknown")).toBe(true);
  });

  it("converts a historical row without inventing its model or account identity", () => {
    expect(toReplayAttempt(event("legacy", "2026-11-29T00:00:00Z", {
      account_id: null, account_name: "Archived account", client_key: null, upstream_model: null,
    }))).toMatchObject({
      request_id: "legacy", attempt_id: "replay:legacy", credential_id: "history:legacy",
      credential_name: "Archived account", client_key: "unknown", upstream_model: null,
    });
  });
});
