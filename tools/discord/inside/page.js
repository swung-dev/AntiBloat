// Beside Discord's page, in a room of its own: it puts the design on and keeps the sign-in in this window, and nothing else. It reads the names of the styles, never messages, names or the sign-in.
"use strict";
// Finds the parts of Discord's page. Its classes are a name and six letters that change with new versions, like "chat_z_gUBg". Those of one part of the program share their letters, so a part is found by names that stand together.
/** Our name for a part, and Discord's names that belong to it */
const PARTS = {
  signin: "characterBackground artwork logoWithText", box: "authBox authBoxExpanded centeringWrapper", app: "app layers", frame: "baseLayer animating bg", shell: "guilds sidebarList panels page", bar: "bar trailing winButtons leading", servers: "tree scroller unreadMentionsIndicatorTop", serveritem: "listItem tutorialContainer", pill: "item overlay", round: "circleIconButton circleIcon", home: "childWrapper childWrapperNoHoverBg", separator: "guildSeparator",
  serverhead: "guildDropdown headerContent inviteButton", channels: "sectionDivider unreadBar positionedContainer", row: "linkTop modeSelected iconContainer", category: "addButton mainContent wrapperCommon", badge: "numberBadge baseShapeRound", own: "accountPopoutButtonWrapper nameTag panelTitleContainer", audio: "audioButtonParent buttonChevron", panelbutton: "redGlow plated enabled",
  chat: "chatContent subtitleContainer channelTextArea", head: "upperContainer toolbar titleWrapper", search: "searchBar search icon", searchfield: "editor searchBar", messages: "messagesWrapper scrollerSpacer", msg: "messageListItem cozyMessage", body: "messageContent headerText username", markup: "markup codeContainer", divider: "endCap unreadPill divider", embed: "embedFull embedTitle", reaction: "reaction reactionBtn", field: "scrollableContainer textArea stickerButton",
  active: "standalone header content", grid: "tileSizer padColumn row", call: "callContainer channelChatWrapper", callpanel: "voiceButtonsContainer actionButtons connection", people: "membersWrap members", person: "memberInner lostPermission", dms: "privateChannels searchBar friendsButtonContainer", dmlist: "privateChannelsHeaderContainer headerText", friends: "peopleColumn nowPlayingColumn tabBody", dmrow: "interactiveSelected channelNameFade linkButton", peoplelist: "peopleListItem rowButton rowContent", menu: "submenu colorDanger focused", play: "activitiesContainer activitySuggestion", cubes: "wanderingCubes chasingDots item", bot: "botTagRegular botText", hint: "popoverRoot popoverGradientWrapper", toggle: "switchIndicator thumb container", slide: "grabber barFill markValue", unreadbar: "mentionsBar barText unreadIcon", newbar: "mentionColored mention unread bar", since: "newMessagesBar jumpToPresentBar", sell: "displayContainer bannerImage textContent",
};
const CLASS = /\.(-?[A-Za-z][\w-]*?)_([\w-]{6})(?![\w-])/g;
/** Discord's brand colour is a ground for white in our design (`deep` in `index.js`). Where Discord writes with it, it gets the colour of text, in the same place and with the same weight. */
const BRAND = /^var\(--(?:brand-\d+|background-brand|blurple-50)\)$/, WRITES = ["color", "fill", "stroke"];
/** And these grounds are the accent itself: white that is written on one becomes the colour that belongs on it */
const ACCENT = /^var\(--control-(?:primary|expressive)-background-\w+\)/, WHITE = /^var\(--white(?:-500)?\)$/;
const known = new WeakMap();
/** The names in a style sheet, by their letters, and what has to change in its rules. Each sheet is read once. */
const learn = sheet => {
  let k = known.get(sheet);
  if (k) return k;
  known.set(sheet, k = { names: new Map(), swap: "" });
  const take = rules => { for (const r of rules) {
    if (r.selectorText) {
      for (const [, n, h] of r.selectorText.matchAll(CLASS)) { let s = k.names.get(h); if (!s) k.names.set(h, s = new Set()); s.add(n); }
      const s = r.style, set = (n, v) => { k.swap += `${r.selectorText}{${n}:var(--b-${v})${s.getPropertyPriority(n) && "!important"}}\n`; };
      for (const n of WRITES) if (BRAND.test(s.getPropertyValue(n))) set(n, "ink");
      if (WHITE.test(s.getPropertyValue("color")) && ACCENT.test(s.getPropertyValue("background-color") || s.getPropertyValue("background"))) set("color", "on");
      // Every window that lies above the rest has the same corners
      if (s.getPropertyValue("box-shadow").includes("--shadow-border") && /^\dpx$/.test(s.getPropertyValue("border-radius"))) set("border-radius", "round");
    }
    if (r.cssRules?.length) take(r.cssRules);
  } };
  try { take(sheet.cssRules); } catch {}
  return k;
};
/** All names in these style sheets: letters to names */
const names = sheets => { const out = new Map(); for (const s of sheets) for (const [h, l] of learn(s).names) { let t = out.get(h); if (!t) out.set(h, t = new Set()); for (const n of l) t.add(n); } return out; };
/** The letters of each part. Discord has some parts twice, such as reactions and sliders: all of them are dressed. */
const find = all => { const out = {}; for (const [k, v] of Object.entries(PARTS)) { const l = v.split(" "); out[k] = [...all].filter(([, s]) => l.every(n => s.has(n))).map(f => f[0]); } return out; };
const PLACE = /@([a-z]+)\.([A-Za-z]+)/g;
/** Our styles with the real classes. In a list only the places go that are not there. */
const weave = (css, letters) => css.replace(/\/\*[\s\S]*?\*\//g, "").replace(/([^{}]+)\{([^{}]*)\}/g, (all, where, what) => {
  // Commas inside of brackets do not part a list
  const l = where.split(/,(?![^()]*\))/).map(s => s.trim()).flatMap(s => [...new Set([...s.matchAll(PLACE)].map(m => m[1]))].reduce((l, part) => l.flatMap(s => letters[part].map(x => s.replace(PLACE, (all, p, n) => p === part ? `.${n}_${x}` : all))), [s]));
  return l.length ? `${l.join(",")}{${what}}\n` : "";
});

if (/(^|\.)discord(app)?\.com$/.test(location.hostname)) {
  // Discord's own switch: signing in happens here, and not in the browser of the user
  localStorage.setItem("BrowserHandoffStore", "false");
  const { ipcRenderer } = require("electron"), ours = new CSSStyleSheet();
  let css = ipcRenderer.sendSync("hyper-design"), many = -1, text = "", soon;
  const wear = () => {
    const l = [...document.styleSheets];
    if (l.length === many) return;
    many = l.length;
    const now = (css.includes("--b-on:") ? l.map(s => learn(s).swap).join("") : "") + weave(css, find(names(l)));
    if (now !== text) ours.replaceSync(text = now);
    // Behind the styles of the page, so that ours win where both are equally exact
    if (!document.adoptedStyleSheets.includes(ours)) document.adoptedStyleSheets = [...document.adoptedStyleSheets, ours];
  };
  ipcRenderer.on("hyper-design", (_, now) => { css = now; many = -1; wear(); });
  // Discord loads the styles of a part when it is needed for the first time
  const later = () => { clearTimeout(soon); soon = setTimeout(wear, 120); };
  new MutationObserver(l => { for (const r of l) for (const n of r.addedNodes) if (n.nodeName === "STYLE" || n.nodeName === "LINK") { n.addEventListener("load", later, { once: true }); later(); } }).observe(document, { childList: true, subtree: true });
  addEventListener("DOMContentLoaded", later);
}
