// Types for the tehas kit's island.js (tehas host/docs/frontend.md).
export type Kind = StringConstructor | NumberConstructor | BooleanConstructor;
export type Ctx = {
  props: Record<string, any>;
  data: any;
  first: Node[];
  emit: (verb: string, detail?: any) => void;
  signal: AbortSignal;
};
export type Handle = { update?: (props: Record<string, any>) => void; unmount: () => void };
export type RenderModule = { mount: (host: HTMLElement, ctx: Ctx) => Handle };
export function island(name: string, spec: { props?: Record<string, Kind>; load: () => RenderModule | Promise<RenderModule> }): typeof HTMLElement;
export function readProps(el: Element, kinds: Record<string, Kind>): Record<string, any>;
export function attrName(name: string): string;
export function eventFor(el: Element, verb: string, detail?: any): CustomEvent;
