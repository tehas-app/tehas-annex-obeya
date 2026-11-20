// Types for the tehas kit's Solid 2 (kit/vendor/solid.js), its fixed export
// list only, written by hand from the packages' own .d.ts files
// (solid-js 2.0.3, @solidjs/signals 2.0.3, @solidjs/web 2.0.3,
// @solidjs/html 2.0.1). tsc reads this in place of the bundle, which it
// cannot check (test/tsc.mjs).
export type Accessor<T> = () => T;
export type Setter<T> = (value: T | ((prev: T) => T)) => T;
export type Equals<T> = false | ((prev: T, next: T) => boolean);
export type Owner = object;
export type SetStore<T> = (fn: (draft: T) => T | void) => void;
export type Component = (props: any) => any;

export function createSignal<T>(value: T, options?: { equals?: Equals<T> }): [Accessor<T>, Setter<T>];
export function createMemo<T>(compute: (prev: T | undefined) => T, options?: { equals?: Equals<T> }): Accessor<T>;
export function createStore<T extends object>(init: T): [T, SetStore<T>];
export function createRoot<T>(init: (dispose: () => void) => T): T;
export function createEffect<T>(
  compute: (prev: T | undefined) => T,
  effect: ((value: T, prev?: T) => (() => void) | void) | {
    effect: (value: T, prev?: T) => (() => void) | void;
    error: (err: unknown, cleanup: () => void) => void;
  },
  options?: { defer?: boolean },
): void;
export function createRenderEffect<T>(compute: (prev: T | undefined) => T, effect: (value: T, prev?: T) => (() => void) | void): void;
export function onCleanup(fn: () => void): () => void;
export function onSettled(fn: () => void | (() => void)): void;
export function untrack<T>(fn: () => T): T;
export function flush(): void;
export function isPending(fn: () => unknown): boolean;
export function latest<T>(fn: () => T): T;
export function refresh(target: unknown): Promise<unknown>;
export function action<A extends unknown[], R>(fn: (...args: A) => Generator<unknown, R, any> | AsyncGenerator<unknown, R, any>): (...args: A) => Promise<R>;
export function createOptimistic<T>(value: T): [Accessor<T>, Setter<T>];
export function createOptimistic<T>(fn: (prev: T | undefined) => T, options?: { equals?: Equals<T> }): [Accessor<T>, Setter<T>];
export function createOptimisticStore<T extends object>(init: T): [T, SetStore<T>];
export function createOptimisticStore<T extends object>(fn: (draft: T) => T | void, seed: T): [T, SetStore<T>];
export function snapshot<T>(value: T): T;
export function getOwner(): Owner | null;
export function runWithOwner<T>(owner: Owner | null, fn: () => T): T;
export const For: Component;
export const Show: Component;
export const Switch: Component;
export const Match: Component;
export const Loading: Component;
export const Errored: Component;
export function render(fn: () => unknown, element: Element): () => void;
/** A node, or an array of nodes when the template has several at the top. */
export function html(strings: TemplateStringsArray, ...values: unknown[]): any;
