// Whether what goes out leaves through a VPN: Windows says which adapter it would take.
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { ctypes: "resource://gre/modules/ctypes.sys.mjs" });
const NAMES = /mullvad|wireguard|wintun|openvpn|tap-|tunnel|\btun\b|vpn|proton|nord|surfshark|expressvpn|warp|tailscale|zerotier|private internet/i;
let ask = null;
export const Vpn = {
  /** Spaces that may only go out through a VPN */ spaces: new Set(), at: 0, was: false, name: "",
  look() {
    const c = lazy.ctypes;
    if (!ask) {
      const d = c.open("iphlpapi.dll"), B = c.uint8_t.array(860), best = d.declare("GetBestInterface", c.winapi_abi, c.uint32_t, c.uint32_t, c.uint32_t.ptr), row = d.declare("GetIfEntry", c.winapi_abi, c.uint32_t, B.ptr);
      ask = () => {
        const i = c.uint32_t(0);
        // The adapter for an address out there. Nothing is sent.
        if (best(0x01010101, i.address())) return null;
        const b = new B(), u32 = at => c.cast(b.addressOfElement(at), c.uint32_t.ptr).contents;
        c.cast(b.addressOfElement(512), c.uint32_t.ptr).contents = i.value;
        if (row(b.address())) return null;
        const n = Math.min(u32(600), 256);
        return { type: u32(516), name: Array.from({ length: n }, (_, k) => b[604 + k]).filter(Boolean).map(x => String.fromCharCode(x)).join("") };
      };
    }
    return ask();
  },
  up() {
    if (Date.now() - this.at < 1000) return this.was;
    const a = this.look();
    this.at = Date.now();
    this.name = a?.name ?? "";
    // 6 is a cable, 71 is Wi-Fi. A tunnel is neither, or says so in its name.
    return this.was = !!a && (NAMES.test(a.name) || a.type !== 6 && a.type !== 71 && a.type !== 243 && a.type !== 244);
  },
};
