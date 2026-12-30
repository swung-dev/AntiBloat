// Loaded first in every page of ours: what goes wrong there is written down
const { wrong } = ChromeUtils.importESModule("resource://bloat/problems.sys.mjs");
addEventListener("error", e => wrong(document.location.href, e.error ?? e.message), true);
addEventListener("unhandledrejection", e => wrong(document.location.href, e.reason));
