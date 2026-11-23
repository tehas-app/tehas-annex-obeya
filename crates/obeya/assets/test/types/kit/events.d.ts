// Types for the tehas kit's events.js.
export type Envelope = {
  readonly api: 1;
  readonly source?: string;
  readonly event: string;
  readonly when: "after";
  readonly key: string;
  readonly at: string;
  readonly data: Record<string, unknown>;
};
export const names: readonly string[];
export const events: EventTarget;
export function raise(envelope: Envelope): void;
