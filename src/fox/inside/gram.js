// What BloatGram can do beyond Telegram. Runs in front of the part of Telegram's page that talks to its servers, and only if something of it is switched on.
// `on`: { ghost, kept, ads, copy }. Telegram puts up its parts for every account as `self.apiManager`, and that is where this looks in.
on => {
  const C = new BroadcastChannel("bloatgram"), LOW = 2 ** 32, MOST = 5000;
  const READ = { "messages.readHistory": 1, "messages.readMessageContents": 1, "channels.readHistory": 0, "channels.readMessageContents": 0, "messages.readDiscussion": 0, "stories.incrementStoryViews": 0, "stories.readStories": 2 };
  const SENDS = /^messages\.(sendMessage|sendMedia|sendMultiMedia|sendInlineBotResult|sendReaction)$/;
  const who = p => p?.user_id ?? -(p?.channel_id ?? p?.chat_id ?? 0);

  // Kept on this PC, beside what Telegram's page keeps there itself. key: account:peer:number
  const all = new Map();
  const open = new Promise((done, bad) => { const r = indexedDB.open("bloatgram", 1); r.onupgradeneeded = () => r.result.createObjectStore("kept"); r.onsuccess = () => done(r.result); r.onerror = () => bad(r.error); });
  const store = async f => { const d = await open; return new Promise((done, bad) => { const t = d.transaction("kept", "readwrite"), r = f(t.objectStore("kept")); t.oncomplete = () => done(r?.result); t.onerror = () => bad(t.error); }); };
  const ready = store(s => s.openCursor().onsuccess = e => { const c = e.target.result; if (c) { all.set(c.key, c.value); c.continue(); } }).catch(() => {});
  const mark = (k, v) => [k, v.gone ?? 0, v.was ?? []];
  const save = (k, v) => {
    all.delete(k); all.set(k, v);
    const old = all.size > MOST ? all.keys().next().value : null;
    if (old) all.delete(old);
    store(s => { if (old) s.delete(old); return s.put(v, k); }).catch(() => {});
    C.postMessage({ marks: [mark(k, v)] });
  };
  C.onmessage = async e => { if (e.data?.ask) { await ready; C.postMessage({ marks: [...all].map(([k, v]) => mark(k, v)) }); } };

  /** Whoever sent it wanted it to disappear: that stays so */
  const fleeting = m => !!(m.ttl_period || m.media?.ttl_seconds || m.media?.pFlags?.ttl_seconds);
  /** As it came from the server, so that the page can take it in once more */
  const bare = m => { const { mid, peerId, fromId, viaBotId, savedPeerId, fwdFromId, ...rest } = m; return structuredClone(rest); };

  const hook = api => {
    if (api.bloat) return;
    api.bloat = true;
    const n = api.accountNumber ?? 1, updates = api.apiUpdatesManager, messages = api.appMessagesManager, peers = api.appPeersManager, chats = api.appChatsManager, ids = api.appMessagesIdsManager;
    const real = api.invokeApi.bind(api), held = new Map(), mine = new Set(), key = (peer, id) => `${n}:${peer}:${id % LOW}`;
    api.invokeApi = (method, params = {}, options) => {
      if (on.ghost && method in READ) {
        // An answer shows that it was read, so then it may be said
        if (/readHistory|readDiscussion/.test(method)) held.set(who(params.peer ?? params.channel), [method, params]);
        return Promise.resolve(READ[method] === 1 ? { _: "messages.affectedMessages", pts: updates.updatesState?.pts ?? 0, pts_count: 0 } : READ[method] === 2 ? [] : true);
      }
      if (on.ghost && method === "messages.setTyping") return Promise.resolve(true);
      if (on.ghost && method === "account.updateStatus") return real(method, { ...params, offline: true }, options);
      if (on.ads && method === "messages.getSponsoredMessages") return Promise.resolve({ _: "messages.sponsoredMessagesEmpty" });
      if (on.ads && method === "contacts.getSponsoredPeers") return Promise.resolve({ _: "contacts.sponsoredPeersEmpty" });
      if (/\.deleteMessages$/.test(method)) for (const id of params.id ?? []) mine.add(key(params.channel ? who(params.channel) : 0, id));
      const r = real(method, params, options);
      if (on.ghost && SENDS.test(method)) r.then(() => { const h = held.get(who(params.peer)); held.delete(who(params.peer)); if (h) real(...h).catch(() => {}); return real("account.updateStatus", { offline: true }); }).catch(() => {});
      return on.kept && method === "messages.getHistory" ? r.then(a => back(a, params)) : r;
    };
    /** Puts kept messages back between the ones around them */
    const back = async (a, p) => {
      await ready;
      if (!Array.isArray(a?.messages)) return a;
      const peer = p.peer?._ === "inputPeerSelf" ? +api.appUsersManager.userId : who(p.peer), start = `${n}:${peer}:`, there = a.messages.map(m => m.id);
      const low = there.length < (p.limit ?? 0) ? 0 : Math.min(...there), high = p.offset_id || p.max_id ? Math.max(0, ...there) : Infinity;
      for (const [k, v] of all) if (v.gone && v.message && k.startsWith(start) && v.message.id > low && v.message.id < high && !there.includes(v.message.id)) { a.messages.push(structuredClone(v.message)); if (v.from && !a.users?.some(u => u.id === v.from.id)) a.users?.push(structuredClone(v.from)); }
      a.messages.sort((x, y) => y.id - x.id);
      return a;
    };
    const take = updates.saveUpdate.bind(updates);
    updates.saveUpdate = (u, options) => {
      try {
        if (on.copy && u.message?.pFlags) delete u.message.pFlags.noforwards;
        if (on.kept && /^updateDelete(Channel)?Messages$/.test(u._)) {
          const gone = u.messages.filter(id => !keep(u.channel_id, id));
          if (!gone.length) return;
          u = { ...u, messages: gone };
        } else if (on.kept && /^updateEdit(Channel)?Message$/.test(u._)) edited(u.message);
      } catch (e) { console.warn("BloatGram", String(e)); }
      return take(u, options);
    };
    const keep = (channel, id) => {
      if (mine.delete(key(channel ? -channel : 0, id))) return false;
      const mid = ids.generateMessageId(id, channel), m = channel ? messages.getMessageByPeer(-channel, mid) : messages.getMessageById(mid);
      if (m?._ !== "message" || fleeting(m)) return false;
      const from = m.fromId > 0 ? api.appUsersManager.getUser(m.fromId) : null, k = key(m.peerId, id);
      save(k, { ...all.get(k), gone: Math.floor(Date.now() / 1000), message: bare(m), from: from ? structuredClone(from) : null });
      return true;
    };
    const edited = m => {
      const peer = peers.getPeerId(m.peer_id), old = messages.getMessageByPeer(peer, ids.generateMessageId(m.id, m.peer_id?.channel_id));
      if (old?._ !== "message" || !old.message || old.message === m.message || fleeting(old)) return;
      const k = key(peer, m.id), v = all.get(k) ?? {};
      save(k, { ...v, was: [...(v.was ?? []), old.message].slice(-20) });
    };
    if (on.copy) {
      const one = chats.saveApiChat, many = messages.saveMessages;
      chats.saveApiChat = function (c, ...r) { if (c?.pFlags) delete c.pFlags.noforwards; return one.call(this, c, ...r); };
      messages.saveMessages = function (l, ...r) { for (const m of l ?? []) if (m?.pFlags) delete m.pFlags.noforwards; return many.call(this, l, ...r); };
    }
  };
  const before = Object.getOwnPropertyDescriptor(self, "apiManager");
  let it;
  Object.defineProperty(self, "apiManager", { configurable: true, get: () => it, set(v) { it = v; before?.set?.call(self, v); try { hook(v); } catch (e) { console.warn("BloatGram", String(e)); } } });
}
