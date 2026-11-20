// Types for the tehas kit's request.js.
import type { Headers } from "./feed.js";
export function headersOf(headers: Headers | undefined): Record<string, string>;
export function keyOf(kind: string, src: string, options: Record<string, unknown>, fields: string[]): string;
export function dateOf(res: Response): number | null;
export function pickHeaders(res: Response, names?: string[]): Record<string, string | null>;
export function accepts(accept: Record<number, any> | undefined, status: number): boolean;
export function bodyOf(status: number, text: string, options?: { accept?: Record<number, any>; parse?: "json" | "text" }): any;
