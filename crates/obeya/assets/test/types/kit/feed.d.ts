// Types for the tehas kit's feed.js.
export function feed(src: string, options?: { every?: number }): {
  src: string;
  data: () => any;
  error: () => unknown;
  at: () => number;
  refresh: () => void;
};
