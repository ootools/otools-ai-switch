import type { ActiveProxyAttempt, RecordedCharge, RouteProxyAccountSummary, TrafficReplayCursor, TrafficReplayEvent, TrafficReplayPage } from "./api/types";
import { agentClientInfo } from "./agentClients";
import type { TrafficCatalog } from "./trafficState";

export type TrafficReplayPageLoader = (input: {
  since: string;
  until: string;
  cursor: TrafficReplayCursor | null;
  limit: number;
}) => Promise<TrafficReplayPage>;

export type TrafficReplaySpeed = 0.5 | 1 | 2 | 4;

export async function loadTrafficReplayEvents(
  fetchPage: TrafficReplayPageLoader,
  since: string,
  until: string,
  onProgress?: (loaded: number) => void,
  isCancelled: () => boolean = () => false,
): Promise<{ status: "complete" | "cancelled"; events: TrafficReplayEvent[] }> {
  const events: TrafficReplayEvent[] = [];
  let cursor: TrafficReplayCursor | null = null;
  const seenCursors = new Set<string>();
  do {
    if (isCancelled()) return { status: "cancelled", events: [] };
    const page = await fetchPage({ since, until, cursor, limit: 100 });
    events.push(...page.events);
    onProgress?.(events.length);
    cursor = page.next_cursor;
    if (cursor) {
      const key = `${cursor.created_at}\u0000${cursor.id}`;
      if (seenCursors.has(key)) throw new Error("Traffic replay returned a repeated pagination cursor");
      seenCursors.add(key);
    }
  } while (cursor);
  if (isCancelled()) return { status: "cancelled", events: [] };
  return { status: "complete", events };
}

export function buildTrafficReplaySchedule(
  events: TrafficReplayEvent[],
  speed: TrafficReplaySpeed,
): Array<{ event: TrafficReplayEvent; delay_ms: number }> {
  const ordered = [...events].sort((left, right) => {
    const timeDelta = Date.parse(left.created_at) - Date.parse(right.created_at);
    if (Number.isFinite(timeDelta) && timeDelta !== 0) return timeDelta;
    return left.created_at.localeCompare(right.created_at) || left.id.localeCompare(right.id);
  });
  return ordered.map((event, index) => {
    if (index === 0) return { event, delay_ms: 0 };
    const elapsed = Date.parse(event.created_at) - Date.parse(ordered[index - 1].created_at);
    const delay = Number.isFinite(elapsed) && elapsed > 0 ? elapsed / speed : 0;
    return { event, delay_ms: Math.min(3000, delay) };
  });
}

export function getRecordedCharge(event: TrafficReplayEvent): RecordedCharge | null {
  if (event.price_source !== "upstream") return null;
  const currency = event.price_currency?.trim().toLowerCase();
  const amount = currency === "usd" ? event.price_usd_micros
    : currency === "cny" ? event.price_cny_micros : null;
  if ((currency !== "usd" && currency !== "cny") || !Number.isSafeInteger(amount) || amount === null || amount <= 0) return null;
  return { amount_micros: amount, currency };
}

export function buildTrafficReplayCatalog(events: TrafficReplayEvent[]): TrafficCatalog {
  const clients = new Map<string, TrafficCatalog["clients"][number]>();
  const accounts = new Map<string, RouteProxyAccountSummary>();
  for (const event of events) {
    const clientKey = event.client_key || "unknown";
    const knownClient = clients.get(clientKey);
    if (knownClient) {
      if (!knownClient.platforms.includes(event.platform)) knownClient.platforms.push(event.platform);
    } else {
      clients.set(clientKey, {
        client_key: clientKey,
        display_name: agentClientInfo(clientKey).label,
        platforms: [event.platform],
        file_status: "history",
      });
    }
    const id = event.account_id || `history:${event.id}`;
    if (!accounts.has(id)) accounts.set(id, {
      id, platform: event.platform, display_name: event.account_name?.trim() || event.account_id || "Unknown account",
      route_priority: 0, kind: "historical", status: "history", max_concurrency: 0, active_request_count: 0,
    });
  }
  return { clients: [...clients.values()], accounts: [...accounts.values()] };
}

export function toReplayAttempt(event: TrafficReplayEvent): ActiveProxyAttempt {
  return {
    request_id: event.id,
    attempt_id: `replay:${event.id}`,
    platform: event.platform,
    client_key: event.client_key || "unknown",
    credential_id: event.account_id || `history:${event.id}`,
    credential_name: event.account_name?.trim() || event.account_id || "Unknown account",
    requested_model: event.requested_model,
    upstream_model: event.upstream_model,
    started_at: event.created_at,
  };
}
