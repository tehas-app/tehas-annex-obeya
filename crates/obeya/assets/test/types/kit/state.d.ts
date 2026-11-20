// Types for the tehas kit's state.js.
export function shared<T>(key: string, make: () => T): T;
export function release(key: string): void;
export function resetPage(): void;
export function pageStore<S extends object, A extends Record<string, (...args: any[]) => any>>(
  name: string,
  spec: { state: () => S; actions: (set: (fn: (draft: S) => S | void) => void, state: S) => A },
): () => { readonly state: S; readonly actions: A };
