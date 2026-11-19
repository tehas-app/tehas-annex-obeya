// Types for the tehas kit's parts.js.
import type { Ctx, Handle } from "./island.js";
export function view(component: (props: Record<string, any>, ctx: Ctx) => unknown): (host: HTMLElement, ctx: Ctx) => Required<Handle>;
export function ago(atMs: number, nowMs: number, locale?: string): string;
export function toMs(at: number | string): number;
export function now(): number;
export function message(error: unknown): string;
export function TimeAgo(props: { at: number | string }): any;
export function Empty(props: { text: string }): any;
export function Busy(props: { when: boolean; label?: string }): any;
export function Failed(props: { error: unknown; retry?: (e: Event) => void; label?: string }): any;
export function Guard(props: { retry?: (e: Event) => void; fallback?: unknown; children?: unknown }): any;
