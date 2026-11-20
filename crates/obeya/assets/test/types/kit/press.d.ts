// Types for the tehas kit's press.js.
import type { Headers } from "./feed.js";
export class PressError extends Error {
  constructor(src: string, status: number, statusText: string | undefined, data: unknown);
  status: number;
  data: any;
}
export function press(
  src: string,
  options?: {
    method?: string;
    headers?: Headers;
    body?: unknown;
    credentials?: RequestCredentials;
    parse?: "json" | "text";
    accept?: Record<number, any>;
    expose?: string[];
    signal?: AbortSignal;
  },
): Promise<{ status: number; ok: boolean; data: any; headers: Record<string, string | null>; date: number | null }>;
