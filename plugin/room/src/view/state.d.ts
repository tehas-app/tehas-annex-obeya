// Types for the kit's page store (the tehas kit's host/fun/kit/state.js,
// vendored at the tag vendor/tehas/MANIFEST names): its export list only,
// written by hand from the file's own JSDoc. A tsc that resolves
// ./state.js reads this file in its place. It is never served; the build
// copies the vendored file itself into dist/view.

/**
 * The value of `key` for this page, made by `make` once; every later
 * call gets the same value.
 * @param {string} key @param {() => T} make
 */
export function shared<T>(key: string, make: () => T): T;
/** Disposes the value of `key`; the next `shared(key)` makes it again. */
export function release(key: string): void;
/** Disposes all the page's state, for a test. */
export function resetPage(): void;

/**
 * A named page store: `use()` gives `{ state, actions }`, the store read
 * reactively and the actions that alone write it. The first `use()` on
 * the page makes it; a second definition of the name must have the same
 * actions.
 */
export function pageStore<S extends object, A extends Record<string, (...args: never[]) => unknown>>(
  name: string,
  spec: { state: () => S; actions: (set: (fn: (draft: S) => S | void) => void, state: S) => A },
): () => { state: S; actions: A };
