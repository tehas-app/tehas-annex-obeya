// Types for the tehas kit's stream.js.
import type { Headers } from "./feed.js";
export type StreamEvent = { readonly type: string; readonly data: any; readonly id: string | null };
export function stream(
  src: string,
  options?: {
    format?: "sse" | "ndjson";
    headers?: Headers;
    credentials?: RequestCredentials;
    parse?: "json" | "text";
    hidden?: "keep" | "close";
    retry?: number;
    max?: number;
    on?: (event: StreamEvent) => void;
  },
): {
  src: string;
  state: () => "connecting" | "open" | "error" | "closed";
  error: () => unknown;
  status: () => number;
  reconnect: () => void;
};
