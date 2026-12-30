// Finds the parts of Discord's page. Its classes are a name and six letters that change with new versions, like "chat_z_gUBg". Those of one part of the program share their letters, so a part is found by names that stand together.
/** Our name for a part, and Discord's names that belong to it */
export const PARTS = {
  signin: "characterBackground artwork logoWithText", box: "authBox authBoxExpanded centeringWrapper", app: "app layers", frame: "baseLayer animating bg", shell: "guilds sidebarList panels page", bar: "bar trailing winButtons leading", servers: "tree scroller unreadMentionsIndicatorTop", serveritem: "listItem tutorialContainer", pill: "item overlay", round: "circleIconButton circleIcon", home: "childWrapper childWrapperNoHoverBg", separator: "guildSeparator",
  serverhead: "guildDropdown headerContent inviteButton", channels: "sectionDivider unreadBar positionedContainer", row: "linkTop modeSelected iconContainer", category: "addButton mainContent wrapperCommon", badge: "numberBadge baseShapeRound", own: "accountPopoutButtonWrapper nameTag panelTitleContainer", audio: "audioButtonParent buttonChevron", panelbutton: "redGlow plated enabled",
  chat: "chatContent subtitleContainer channelTextArea", head: "upperContainer toolbar titleWrapper", search: "searchBar search icon", searchfield: "editor searchBar", messages: "messagesWrapper scrollerSpacer", msg: "messageListItem cozyMessage", body: "messageContent headerText username", markup: "markup codeContainer", divider: "endCap unreadPill divider", embed: "embedFull embedTitle", reaction: "reaction reactionBtn", field: "scrollableContainer textArea stickerButton",
  active: "standalone header content", grid: "tileSizer padColumn row", call: "callContainer channelChatWrapper", callpanel: "voiceButtonsContainer actionButtons connection", people: "membersWrap members", person: "memberInner lostPermission", dms: "privateChannels searchBar friendsButtonContainer", dmlist: "privateChannelsHeaderContainer headerText", friends: "peopleColumn nowPlayingColumn tabBody", dmrow: "interactiveSelected channelNameFade linkButton", peoplelist: "peopleListItem rowButton rowContent", menu: "submenu colorDanger focused", layers: "layerContainer clickTrapContainer", hint: "popoverRoot popoverGradientWrapper",
};
const CLASS = /\.(-?[A-Za-z][\w-]*?)_([\w-]{6})(?![\w-])/g;
/** All names in these style sheets: letters to names */
export const names = sheets => {
  const out = new Map(), take = rules => { for (const r of rules) { if (r.selectorText) for (const [, n, h] of r.selectorText.matchAll(CLASS)) { let s = out.get(h); if (!s) out.set(h, s = new Set()); s.add(n); } if (r.cssRules?.length) take(r.cssRules); } };
  for (const s of sheets) try { take(s.cssRules); } catch {}
  return out;
};
/** The letters of each part. One that fits twice is taken where most stands. */
export const find = all => { const out = {}; for (const [k, v] of Object.entries(PARTS)) { const l = v.split(" "), fits = [...all].filter(([, s]) => l.every(n => s.has(n))).sort((a, b) => b[1].size - a[1].size); if (fits.length) out[k] = fits[0][0]; } return out; };
const PLACE = /@([a-z]+)\.([A-Za-z]+)/g;
/** Our styles with the real classes. In a list only the places go that are not there. */
export const weave = (css, letters) => css.replace(/\/\*[\s\S]*?\*\//g, "").replace(/([^{}]+)\{([^{}]*)\}/g, (all, where, what) => {
  // Commas inside of brackets do not part a list
  const l = where.split(/,(?![^()]*\))/).map(s => s.trim()).filter(s => [...s.matchAll(PLACE)].every(m => letters[m[1]])).map(s => s.replace(PLACE, (_, p, n) => `.${n}_${letters[p]}`));
  return l.length ? `${l.join(",")}{${what}}\n` : "";
});
