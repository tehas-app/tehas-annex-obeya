// Types for the tehas kit's stream.js.
import type { Headers } from "./feed.js";
export class StreamError extends Error {
  constructor(src: string, status: number, statusText: string | undefined, data: any);
  status: number;
  data: any;
}
export type StreamEvent = { readonly type: string; readonly data: any; readonly id: string | null };
export function stream(
  src: string,
  options?: {
    format?: "sse" | "ndjson";
    headers?: Headers;
    credentials?: RequestCredentials;
    parse?: "json" | "text";
    hidden?: "keep" | "close" | "live";
    retry?: number;
    max?: number;
    grow?: "double" | "fixed";
    ended?: number;
    broken?: "end";
    end?: number[] | ((status: number, type: string) => boolean);
    on?: (event: StreamEvent) => void;
  },
): {
  src: string;
  state: () => "connecting" | "open" | "error" | "closed";
  error: () => unknown;
  status: () => number;
  reconnect: () => void;
};
