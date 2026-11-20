// Module hooks for driver-built.js: each page the driver opens imports the
// page's modules afresh, as a browser does on each load. The tehas kit
// keeps state per page in its modules (the page's owner, its stores, the
// islands it defines on the window that is there when they load), so a page
// must not share them with the page before it. A module imported with
// `?obeya-page=<n>` passes that mark on to every module of the repository
// it imports, the kit's among them.

const ROOT = new URL("../../", import.meta.url).href;
const ORACLE = new URL("./", import.meta.url).href;

export async function resolve(specifier, context, next) {
  const r = await next(specifier, context);
  const parent = context.parentURL ? new URL(context.parentURL) : null;
  const mark = parent && parent.searchParams.get("obeya-page");
  if (mark && r.url.startsWith(ROOT) && !r.url.startsWith(ORACLE) && !r.url.includes("/node_modules/") && !r.url.includes("?")) {
    return { ...r, url: r.url + "?obeya-page=" + mark };
  }
  return r;
}
