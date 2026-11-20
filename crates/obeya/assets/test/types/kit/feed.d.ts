// Types for the tehas kit's feed.js.
export type Headers = Record<string, string> | (() => Record<string, string>);
export type Meta = { status: number; headers: Record<string, string | null>; date: number | null; at: number };
export function feed(
  src: string,
  options?: {
    every?: number;
    headers?: Headers;
    credentials?: RequestCredentials;
    parse?: "json" | "text";
    accept?: Record<number, any>;
    expose?: string[];
  },
): {
  src: string;
  data: () => any;
  error: () => unknown;
  at: () => number;
  meta: () => Meta | null;
  refresh: () => Promise<{ ok: true; status: number; data: any } | { ok: false; status: number; error: unknown }>;
  put: (value: any) => void;
};
