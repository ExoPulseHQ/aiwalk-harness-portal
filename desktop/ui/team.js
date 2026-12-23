// Team access: who you are on GitHub, what that reaches, and asking for more. Every OS gets this page.

const LABEL = { 4: "Admin", 3: "Write", 2: "Write", 1: "Read", 0: "No access" };
const teamPage = () => document.getElementById("team");
// core is the owners' team, machine-* the machines' extras and merge-* the merge rights: not layers to tick or join
const layerTeam = t => t.slug !== "core" && !/^(machine|merge)-/.test(t.slug);

// Each level has a glyph; its tooltip says what the level allows.
const LEVEL_SAYS = { Admin: ["shield", "Admin: opens the repo and changes who else can"], Write: ["pencil", "Write: opens the repo and changes its files"],
  Read: ["eye", "Read: opens and downloads the repo, no changes"], "No access": ["lock", "No access: ask an owner"] };
// A level: its glyph alone (the access tree), "worded" with its glyph (a vault's heading), or "plain" words (dialogs).
function pill(rank, look = "glyph", tip) {
  const word = LABEL[rank], [name, says] = LEVEL_SAYS[word];
  if (look === "glyph") return glyph("perm p" + rank, name, word, says);
  const p = el("span", "perm p" + rank);
  p.append(...(look === "worded" ? [icon(name)] : []), word);
  p.dataset.tip = tip || says;
  return p;
}
// The icon and words before a line of the identity block.
const lineLabel = (text, name) => { const l = el("span", "label"); l.append(icon(name), text); return l; };

// A person in a list: the profile name over the login chip, or the login alone (as the title chip) with a second line
// that says there is no profile name, so every person row has the same two lines.
function personRow(login, name, ...right) {
  const known = name && name !== login;
  const r = kind(item(known ? name : login, known ? chip(login) : "No display name on GitHub", null, ...right), "user-round");
  if (!known) r.querySelector(".title").classList.add("chip");
  return r;
}

// Who may use a thing, as one wrapping line of people grouped by why: the reason is a quiet label said once, the
// person is the chip. people: [{login, name, why: [group, ...], rm: {tip, run(button)} | null}], groups in `order`.
// Added-by-hand people carry their own remove mark; `pick` (a select whose first option names the act) opens from a
// "+" at the end of the line. Used for who can connect to a machine and who can merge on a repo.
function whoLine(people, order, pick, label) {
  const line = el("div", "who-line"); line.setAttribute("role", "list"); line.setAttribute("aria-label", label);
  const groups = new Map(order.map(g => [g, []]));
  people.forEach(p => { const g = p.why[0]; if (!groups.has(g)) groups.set(g, []); groups.get(g).push(p); });
  groups.forEach((ps, g) => {
    if (!ps.length) return;
    const grp = el("span", "who-g"); grp.setAttribute("role", "listitem");
    grp.append(el("span", "who-k", g));
    ps.forEach(p => {
      const c = chip(p.login, [p.name !== p.login ? p.name : "", p.why.length > 1 ? `also ${p.why.slice(1).join(", ")}` : ""].filter(Boolean).join(", ") || p.login);
      c.tabIndex = 0;
      if (p.rm) {
        const x = el("button", "x"); x.type = "button"; x.append(icon("x"));
        x.dataset.tip = p.rm.tip; x.setAttribute("aria-label", p.rm.tip);
        x.onclick = e => { e.stopPropagation(); p.rm.run(x); };
        c.classList.add("has-x"); c.append(x);
      }
      grp.append(c);
    });
    line.append(grp);
  });
  if (!people.length) line.append(el("span", "who-k", "Nobody yet"));
  if (pick) {
    const wrap = el("span", "who-add"), b = iconButton("user-plus", pick.options[0].text, "small ghost add", true);
    pick.hidden = true;
    // closed by a press anywhere else or by Escape, not by losing focus: the app's own window (WebKitGTK) takes
    // focus away from a select the moment its list opens, so closing on blur made the picker vanish as it was used
    const close = () => { pick.hidden = true; b.hidden = false; document.removeEventListener("pointerdown", away, true); };
    const away = e => { if (!wrap.contains(e.target)) close(); };
    b.onclick = e => { e.stopPropagation(); pick.hidden = false; b.hidden = true; pick.focus(); document.addEventListener("pointerdown", away, true); try { pick.showPicker(); } catch {} };
    pick.addEventListener("keydown", e => { if (e.key === "Escape") { close(); b.focus(); } });
    wrap.append(b, pick); line.append(wrap);
  }
  return line;
}

// The badge: the signed-in person, how this computer is signed in, and Sign out.
function badge(s) {
  const b = el("div", "badge");
  const who = el("div", "who");
  // the name in the display treatment over the login chip; without a profile name, the login alone, as the chip
  if (s.name) who.append(el("div", "name", s.name), chip(s.user)); else who.append(el("div", "name chip", s.user));
  const methods = el("div", "methods claude-line");
  const a = s.accounts.find(x => x.active) || {};
  // the way in use keeps its words; the other ways to sign in are their icon
  const way = (m, word, cls, mark, other) => a.method === m ? stateText(el("span", "method " + cls), mark, word)
    : glyph("method m-off", other, word, `${word}: another way to sign in, not in use`);
  methods.append(lineLabel("GitHub", "github"),
    way("account", "GitHub account", "m-account", "check", "user-round"),
    way("temporary", "Temporary credential", "m-temporary", "circle-alert", "clock"),
    glyph("method m-off", "key-round", "Security key", "Security key: another way to sign in, not in use"));
  if (a.protocol) methods.append(el("span", "sub", `git over ${a.protocol.toUpperCase()}`));
  who.append(methods, labLine(s), ...(onPhone() ? [sealedLines(false, s.user, teamPeople(s), s.vaults)]
      : [claudeLine(), gstackLine(), sealedLines(s.vaults.some(v => v.access && (v.access.people[s.user] || {}).grants === null), s.user, teamPeople(s), s.vaults)]));
  const out = iconButton("log-out", "Sign out of GitHub", "ghost small", true);
  out.onclick = async () => {
    const others = s.accounts.filter(x => !x.active).map(x => x.login);
    if (await ask(`Sign out ${s.user} on this computer?`, (others.length ? `${others.join(", ")} stays signed in and takes over.`
        : "git and this app stop reaching your team's repos until you sign in again.") + " Nothing on GitHub changes.",
      [["cancel", "Cancel"], ["out", "Sign out", true]]) !== "out") return;
    try { await working(out, "Signing out", () => invoke("sign_out", { login: s.user })); termsNow = null; toast(`Signed out ${s.user}`); } catch (e) { toast(`Could not sign out: ${e}`); }
    loadTeam();
  };
  const actions = el("div", "actions");
  // gh keeps several accounts; one is active for git and this app
  const others = s.accounts.filter(x => !x.active);
  if (others.length) {
    const pick = el("select");
    pick.append(new Option("Switch GitHub account", ""), ...others.map(x => new Option(x.login, x.login)));
    pick.onchange = async () => {
      pick.disabled = true;
      try { await invoke("switch_account", { login: pick.value }); termsNow = null; toast(`Now using ${pick.value}; step 2 signs this account in to the machines`); labSignInNext = true; }
      catch (e) { toast(`Could not switch: ${e}`); }
      loadTeam();
    };
    actions.append(pick);
  }
  const add = iconButton("user-plus", "Add a GitHub account", "ghost small", true);
  add.onclick = () => teamPage().replaceChildren(signInView(null, "add"));
  actions.append(add, out);
  who.append(actions);
  b.append(who);
  return b;
}

// Sign-in is one thing in two steps: 1 GitHub (gh, for repos), 2 the machines (Cloudflare Access, its own
// GitHub sign-in in the browser, because Access cannot take gh's token). Both must be the same person, so step 2 lives
// here next to step 1, shows whom Cloudflare knows, and is redone whenever the GitHub account changes.
// While a browser sign-in runs, the place `where` offers its address to copy: the browser may not have opened (a bare
// remote desktop), or the person may rather sign in on their phone. Either way the app hears the answer.
// `text` as a QR code to scan with a phone (the backend draws it): a sign-in started on this computer can be
// approved on the phone, with nothing typed here. Nothing on a phone, which is the device that would do the scanning.
async function qrOf(text) {
  const box = el("div", "qr");
  if (onPhone()) return box;
  try {
    const svg = new DOMParser().parseFromString(await invoke("qr", { text }), "image/svg+xml").documentElement;
    if (svg.nodeName === "svg") { svg.setAttribute("role", "img"); svg.setAttribute("aria-label", "QR code of the sign-in address"); box.append(document.importNode(svg, true)); }
  } catch {}
  return box;
}

async function withAddress(where, run) {
  const stop = await listen("access-url", async e => {
    const url = e.payload, b = el("button", "small", "Copy the sign-in address");
    b.prepend(icon("copy"));
    b.onclick = ev => { ev.stopPropagation(); navigator.clipboard.writeText(url).then(() => toast("Copied. Paste it into any browser, on this computer or another."), () => toast(url)); };
    // a button with its words, not an icon in a sentence: it was missed when it mattered
    where.replaceChildren(el("div", "sub", "Waiting for the sign-in. If no browser opened, or to sign in from a phone:"), b, await qrOf(url));
  });
  try { return await run(); } finally { stop(); where.replaceChildren(); }
}

function labLine(s) {
  const tunnels = myTunnels(s);
  // let in machine by machine (an intern, a guest): machines are asked without the browser, and one that says no
  // stays without a sign-in, so nothing is retried on its own for it
  const quietOne = !!s.guest || outsider((s.vaults.find(v => v.access) || {}).access, s.user);
  const line = el("div", "claude-line");
  // shown with no machine to sign in to as well: the sign-in is then how Cloudflare gets to know the person, so an
  // owner can let them in without asking for their email
  let topped = false;
  const state = el("span", "method m-off"), msg = el("span", "sub");
  line.append(lineLabel("Machines", "server"), state, msg);
  const step2 = async (b, elsewhere) => {
    msg.textContent = "";
    // the machines are signed in to one after another: a ring fills as each one is done
    const ring = el("span", "ring"), count = el("span");
    const show = (done, total, now) => {
      ring.style.setProperty("--p", total ? 100 * done / total : 0);
      ring.dataset.tip = `${done} of ${total} machines signed in`;
      count.textContent = now ? ` ${done} of ${total}, now ${now}` : ` ${done} of ${total}`;
    };
    show(0, tunnels.length, "");
    state.className = "method m-off"; state.replaceChildren(ring, count);
    const stop = await listen("lab-progress", e => show(...e.payload));
    // what the step came to is kept past the repaint: it used to be wiped at once, so a step that could not finish
    // (or finished with no machine) looked as if the button did nothing
    let said = "";
    try { said = await withAddress(msg, () => working(b, "Step 2 of 2: waiting for the browser", () => invoke("access_login", { tunnels, quiet: quietOne, elsewhere: !!elsewhere }))) || ""; }
    catch (e) { said = String(e); }
    stop();
    window.dispatchEvent(new Event("lab-signed-in"));
    paint(said);
  };
  const paint = async said => {
    line.querySelectorAll("button").forEach(b => b.remove());
    state.className = "method m-off"; state.replaceChildren(el("span", "spinner"));
    const id = await invoke("lab_identity", { tunnels });
    if (!id) {
      state.textContent = "Step 2 of 2 not done";
      msg.textContent = typeof said === "string" && said ? said : "A browser opens with your GitHub account; no Cloudflare account is needed.";
      const b = el("button", "small", "Finish signing in"); b.dataset.primary = 1;
      b.onclick = () => step2(b);
      // the address by itself, for a phone or another browser: nothing is opened on this computer
      const other = iconButton("copy", "Get the sign-in address, to open on a phone or in another browser", "small ghost", true);
      other.onclick = () => step2(other, true);
      line.append(b, other);
      todo("Machines", true);
      if (labSignInNext) { labSignInNext = false; step2(b); }
      return;
    }
    const until = new Date(id.expires * 1000).toLocaleString([], { weekday: "short", hour: "2-digit", minute: "2-digit" });
    if (id.matches === false) {
      // someone else's GitHub account in the browser: the machines would see a different person than this app
      state.className = "method m-temporary"; stateText(state, "circle-alert", id.email, "Signed in as ");
      msg.textContent = `That is not ${s.user}. Sign out of GitHub in the browser (or use the right account there), then sign in again.`;
      const b = el("button", "small", "Sign in again");
      b.onclick = async () => { await invoke("lab_sign_out"); step2(b); };
      line.append(b);
      todo("Machines", true);
      return;
    }
    // a machine added or split off since the last sign-in: the team sign-in covers it without the browser
    if (id.missing && !topped && !quietOne) { topped = true; const b = el("button", "small", "Finish signing in"); b.dataset.primary = 1; line.append(b); return step2(b); }
    state.className = "method m-key"; stateText(state, "check", id.email, "Signed in as ");
    todo("Machines", false);
    if (quietOne) {   // the way to ask the machines again after an owner lets this person in to one more
      const b = el("button", "small", "Check my machines"); b.onclick = () => step2(b); line.append(b);
    }
    msg.textContent = `until ${until}, ` + (id.matches ? `same person as @${s.user}` : `not checked against @${s.user}: this GitHub sign-in predates the email check, sign out and in once`);
  };
  paint();
  return line;
}

// Claude Code on this computer: the team's vault workflow runs through it, so the badge says whether it is ready.
function claudeLine() {
  const line = el("div", "claude-line");
  const label = lineLabel("Claude Code", "square-terminal");
  const state = el("span", "method m-off"); state.append(el("span", "spinner"));
  const msg = el("span", "sub");
  line.append(label, state, msg);
  const PLAN = { max: "Max", pro: "Pro", team: "Team", enterprise: "Enterprise" };
  const paint = async () => {
    const c = await invoke("claude_state");
    line.querySelectorAll("button").forEach(b => b.remove());
    if (!c.path) {
      state.className = "method m-off"; state.textContent = "Not installed";
      const b = el("button", "small", "Install Claude Code");
      b.onclick = () => run(b, "Installing", "claude_install");
      line.append(b);
    } else if (!c.signed_in) {
      state.className = "method m-temporary"; stateText(state, "circle-alert", `Installed ${c.version}, not signed in`);
      const b = el("button", "small", "Sign in to Claude");
      b.onclick = () => {
        // the browser often ends on "Paste this into Claude Code": the code goes in here
        const code = el("input"); code.placeholder = "Code from the browser, if it shows one"; code.autocomplete = "off"; code.spellcheck = false;
        code.setAttribute("aria-label", "The code the browser shows after signing in to Claude"); code.style.flex = "1 1 220px";
        const send = el("button", "small", "Send code");
        const go = async () => { if (!code.value.trim()) return code.focus(); try { await invoke("claude_code", { code: code.value }); code.value = ""; toast("Code sent to Claude"); } catch (e) { toast(String(e)); } };
        send.onclick = go; code.onkeydown = e => { if (e.key === "Enter") go(); };
        line.append(code, send);
        run(b, "Waiting for the browser", "claude_login").finally(() => { code.remove(); send.remove(); });
      };
      line.append(b);
    } else {
      state.className = "method m-key";
      const plan = PLAN[c.plan] ? `, ${PLAN[c.plan]} plan` : "";
      if (c.method) stateText(state, "check", (c.method === "claude.ai" ? "Claude.ai" : c.method) + plan, "Signed in with ");
      else stateText(state, "check", `Signed in${plan}`);
      msg.textContent = c.version;
    }
    todo("Claude Code", !!c.path && !c.signed_in);
    // installed, but a terminal would say "command not found": say where it is and offer the line that fixes it
    line.querySelectorAll(".path-note").forEach(n => n.remove());
    if (c.path && c.in_terminal === false) {
      const note = el("p", "sub path-note"); note.style.cssText = "flex-basis: 100%; margin: 4px 0 0";
      const copy = iconButton("copy", "Copy the line that adds it", "small ghost", true);
      copy.onclick = () => navigator.clipboard.writeText(c.path_fix).then(() => toast("Copied. Paste it in a terminal once, then open a new terminal."), () => toast(c.path_fix));
      note.append(`A terminal does not find "claude" yet: it is at ${c.path}. One line adds it `, copy);
      line.append(note);
    }
  };
  async function run(b, label, cmd) {
    msg.textContent = "";
    const stop = await listen("claude-step", e => { msg.textContent = e.payload; });
    try { toast(await working(b, label, () => invoke(cmd))); } catch (e) { msg.textContent = e; }
    stop(); paint();
  }
  paint();
  return line;
}

// gstack: an optional skill suite (reviews, investigations, QA). Install it with the button, or tick the box to have it
// installed on its own once Claude Code is there (remembered on this computer).
let gstackTried = false;
function gstackLine() {
  const line = el("div", "claude-line");
  const state = el("span", "method m-off"); state.append(el("span", "spinner"));
  const msg = el("span", "sub");
  const auto = el("input"); auto.type = "checkbox"; auto.checked = localStorage.getItem("gstack-auto") === "1";   // off unless ticked: optional, not required
  const autoLabel = el("label", "sub"); autoLabel.append(auto, " Install with Claude Code");
  auto.onchange = () => { localStorage.setItem("gstack-auto", auto.checked ? "1" : "0"); paint(); };
  line.append(lineLabel("gstack", "wrench"), state, msg);
  async function install(b) {
    gstackTried = true; msg.textContent = ""; state.className = "method m-temporary"; state.replaceChildren(el("span", "spinner"), " Installing");
    const stop = await listen("gstack-step", e => { msg.textContent = e.payload; });
    try { toast(b ? await working(b, "Installing", () => invoke("gstack_install")) : await invoke("gstack_install")); } catch (e) { msg.textContent = e; }
    stop(); paint();
  }
  const paint = async () => {
    line.querySelectorAll("button, label").forEach(b => b.remove());
    const [has, c] = await Promise.all([invoke("gstack_state"), invoke("claude_state")]);
    if (has) { state.className = "method m-key"; stateText(state, "check", "Installed"); msg.textContent = ""; return; }
    state.className = "method m-off"; state.textContent = "Not installed";
    if (!c.path) { msg.textContent = "Installs after Claude Code"; line.append(autoLabel); return; }
    const b = el("button", "small", "Install gstack"); b.onclick = () => install(b);
    line.append(b, autoLabel);
    if (auto.checked && !gstackTried) install(null);
  };
  paint();
  return line;
}

// Sealed notes (*.age, sealed.rs): one line per vault on this computer that has a keyring, or (to owners) that could
// start one; and, to owners, a new key board when one is plugged in. Unlock asks the hardware key's PIN once (Windows
// asks it in its own window); Obsidian then opens that vault's sealed notes until Lock, the key is unplugged, or this
// app quits. A board still on the PIN it was handed out with asks for the holder's own first.
let firstPinAsked = false;
function sealedLines(owner, user, people, vaults) {
  const box = el("div");
  const copies = Object.entries(local.copies || {}).map(([repo, path]) => ({ path, name: (vaults.find(v => v.repo === repo) || {}).name || repo.split("/").pop() }));
  copies.forEach((v, i) => box.append(sealedLine(owner, user, people, v, i === 0, copies.length > 1)));
  return box;
}

const KIND = { yubikey: "YubiKey", board: "board" };
const keyKind = k => KIND[k.kind] || "key";
// Windows asks the PIN itself; elsewhere this app does
const askingPin = () => OS !== "windows";

function sealedLine(owner, user, people, vault, first, named) {
  const path = vault.path;
  const line = el("div", "claude-line"), msg = el("span", "sub");
  line.hidden = true;
  // asked of the key once, and again after an action: each question flickers its light
  let busy = false, force = null;
  const paint = async () => {
    if (busy || !line.isConnected && line.dataset.drawn) return;
    line.dataset.drawn = 1;
    const s = await invoke("sealed_state", { path }).catch(() => null);
    if (!s) return line.hidden = true;
    const board = owner && first && !s.yubikey_only && await invoke("sealed_new_board").catch(() => false);
    const parts = [lineLabel(named ? `Sealed notes, ${vault.name}` : "Sealed notes", "file-lock")];
    if (s.keyring && (await keyHolders(path)).has(String(user).toLowerCase())) parts.push(keyGlyph(owner));
    if (s.yubikey_only) parts.push(glyph("tag", "shield", "YubiKeys only", "YubiKeys only: this vault's key is sealed for YubiKeys and opens with one"));
    if (!s.keyring) {
      if (!owner) return line.hidden = true;
      // an owner starts sealed notes in a vault that has none, with their plugged-in key as its first holder
      const start = el("button", "small ghost", "Start sealed notes");
      start.onclick = async () => {
        const only = el("input"); only.type = "checkbox"; only.checked = /corp/i.test(vault.name);
        const lab = el("label", "sub"); lab.append(only, " Only YubiKeys may hold this vault's key");
        if (await ask(`Start sealed notes in ${vault.name}?`, "A new group key is made for this vault and sealed for the key you plug in, which becomes its first holder. Others join through Give access.",
          [["cancel", "Cancel"], ["go", "Start", true]], lab) !== "go") return;
        const dev = await pickKey("Start with which key?", null);
        if (dev === undefined) return;
        const pin = askingPin() ? await askPin() : "";
        if (pin === null) return;
        msg.textContent = ""; busy = true;
        try { toast(await working(start, TOUCH, () => invoke("sealed_create", { path, pin, dev, yubikeysOnly: only.checked }))); } catch (e) { msg.textContent = e; } finally { busy = false; paint(); }
      };
      parts.push(start);
    } else {
      if (force === null) force = !s.unlocked && await invoke("sealed_key", { dev: null }).catch(() => false);
      const state = s.unlocked ? stateText(el("span", "method m-key"), "lock-open", "Unlocked") : stateText(el("span", "method m-off"), "lock", "Locked");
      const b = el("button", "small", s.unlocked ? "Lock" : force ? "Choose your PIN" : "Unlock");
      const go = async () => {
        msg.textContent = ""; busy = true;
        try {
          if (s.unlocked) return await invoke("sealed_lock", { path });
          const dev = await pickKey("Unlock with which key?", null);
          if (dev === undefined) return;
          // asked again on each click: the key may have been plugged in, unplugged or handed out since
          force = await invoke("sealed_key", { dev });
          const pin = force ? await newPin("", dev) : askingPin() ? await askPin() : "";
          if (pin !== null) {
            await working(b, TOUCH, () => invoke("sealed_unlock", { path, pin, dev }));
            // a phone: the service whose notification keeps Android from stopping the app while unlocked
            if (onPhone() && window.aiwalkFiles) window.aiwalkFiles.work("Sealed notes unlocked", await invoke("sealed_keepalive"));
          }
        } catch (e) { msg.textContent = e; } finally { busy = false; force = null; paint(); }
      };
      b.onclick = go;
      parts.push(state, b, welcomeButton(s, path, people, msg));
      // keys set up since the keyring was last sealed get access from an unlocked owner
      const h = owner && s.unlocked ? await invoke("sealed_holders", { path }).catch(() => null) : null;
      const waiting = h ? h.keys.filter(k => !k.working) : [];
      if (h && (waiting.length || h.removed)) {
        const give = el("button", "small", "Give access");
        give.onclick = async () => {
          // each new key is bound to its holder here, and who added it is said: a key slipped in by hand stands out
          const box = el("div", "seal-list"), picks = [];
          for (const k of waiting) {
            const wrong = h.yubikey_only && k.kind !== "yubikey";
            const row = el("div", "seal-row" + (k.by_app && !wrong ? "" : " warn")), sel = el("select");
            sel.append(new Option("Who holds this key?", ""), ...people.map(p => new Option(p.name && p.name !== p.login ? `${p.name} (${p.login})` : p.login, p.login)));
            sel.value = people.some(p => p.login === k.account) ? k.account : "";
            sel.disabled = wrong;
            const said = wrong ? "not a YubiKey, and this vault takes YubiKeys only"
              : k.added_by ? (k.by_app ? `set up by ${k.added_by} in this app` : `added by hand by ${k.added_by}, not through this app`) : "added on this computer, not shipped yet";
            row.append(el("span", "sub", `${keyKind(k)} ${k.fp.slice(0, 8)}: ${said}`), sel);
            box.append(row); picks.push([k, sel]);
          }
          if (h.removed) box.append(el("p", "sub", `${h.removed} key${h.removed > 1 ? "s" : ""} taken off the list lose${h.removed > 1 ? "" : "s"} access from now on.`));
          if (await ask("Give these keys access?", "Choose who holds each key. Each one opens every sealed note once the keyring is sealed for it and shipped, and its holder is recorded with it.",
            [["cancel", "Cancel"], ["give", "Give access", true]], box) !== "give") return;
          if (picks.some(([, sel]) => !sel.value)) return msg.textContent = "Choose who holds each key, then give access again.";
          msg.textContent = ""; busy = true;
          try { toast(await working(give, "Sealing the keyring", () => invoke("sealed_reseal", { path, assign: picks.map(([k, sel]) => [k.fp, sel.value]) }))); } catch (e) { msg.textContent = e; } finally { busy = false; paint(); }
        };
        parts.push(stateText(el("span", "method m-temporary"), "circle-alert", waiting.length ? `${waiting.length} key${waiting.length > 1 ? "s" : ""} waiting for access` : "Keys taken off the list"), give);
      }
      // a key that needs no flashing (a YubiKey): owners add it here, and choose its holder in Give access
      if (owner) {
        const add = iconButton("plus", "Add a key I already have", "small ghost", true);
        add.onclick = async () => {
          msg.textContent = "";
          // a key with no PIN yet gets one here: typed twice, so a slip does not lock its holder out
          const plugged = await invoke("sealed_devices");
          const dev = await pickKey("Which key do you add?", plugged.unlocked_by);
          if (dev === undefined) return;
          let hasPin;
          try { hasPin = await invoke("sealed_key_has_pin", { dev }); } catch (e) { return msg.textContent = e; }
          const pin = !askingPin() ? "" : hasPin ? await askKeyPin() : await askNewKeyPin("");
          if (pin === null) return;
          busy = true;
          try { toast(await working(add, TOUCH, () => invoke("sealed_add_key", { path, pin, dev }))); } catch (e) { msg.textContent = e; } finally { busy = false; force = null; paint(); }
        };
        parts.push(add);
      }
      // the first time a handed-out key is seen, ask for the holder's own PIN without waiting for a click
      if (force && !firstPinAsked) { firstPinAsked = true; setTimeout(go, 0); }
    }
    if (board) {
      const setup = el("button", "small", "Set up the new key");
      setup.onclick = async () => {
        if (await ask("Set up the new key?", "The board plugged in is flashed with the team's key firmware, given the PIN keys are handed out with, and registered for sealed notes: touch it when it blinks. Who holds it is chosen in Give access; its holder picks their own PIN the first time they unlock.",
          [["cancel", "Cancel"], ["go", "Set up", true]]) !== "go") return;
        msg.textContent = ""; busy = true;
        try { toast(await working(setup, "Flashing, then touch the key's BOOT button", () => invoke("sealed_setup_board", { path: s.keyring ? path : null }))); } catch (e) { msg.textContent = e; } finally { busy = false; force = null; paint(); }
      };
      parts.push(stateText(el("span", "method m-temporary"), "circle-alert", "New key board plugged in"), setup);
    }
    line.hidden = false; line.replaceChildren(...parts, msg);
    // follow the app: it locks by itself when the key is unplugged, and an owner sees a new board when it appears
    if (s.unlocked || owner) setTimeout(() => { if (line.isConnected) paint(); }, s.unlocked ? 500 : 2000);
  };
  paint();
  return line;
}

// The vault's sealed welcome page, always there to try: decrypted here when unlocked (this key and computer read
// sealed notes) with the group around it, and a plain "no access" when locked, the way a sealed note answers.
function welcomeButton(s, path, people, msg) {
  const w = iconButton("mail-open", "Welcome", "small ghost");
  w.onclick = async () => {
    if (!s.unlocked) return ask("No access", "This page is sealed. Unlock sealed notes with your key, then open Welcome again.", [["ok", "Close", true]]);
    let html;
    try { html = await invoke("sealed_welcome", { path }); } catch (e) { return msg.textContent = e; }
    if (!html) return msg.textContent = "This vault has no welcome page.";
    const f = el("iframe", "welcome-frame"); f.setAttribute("sandbox", ""); f.srcdoc = html;
    const [h, plugged] = await Promise.all([invoke("sealed_holders", { path }).catch(() => null), invoke("sealed_devices").catch(() => null)]);
    const box = el("div"), facts = el("dl", "welcome-facts");
    const fact = (k, v) => facts.append(el("dt", null, k), el("dd", null, v));
    const by = plugged && plugged.keys.find(d => d.id === plugged.unlocked_by);
    fact("Unlocked with", by ? by.name : "this computer's key");
    fact("Vault", path);
    if (h && h.yubikey_only) fact("Keys allowed", "YubiKeys only");
    if (h) {
      const working = h.keys.filter(k => k.working), waiting = h.keys.length - working.length;
      fact("Keys", `${working.length} working${waiting ? `, ${waiting} waiting for access` : ""}`);
      box.append(f, facts, el("h3", null, "Holders"), holderRows(h, people));
    } else box.append(f, facts);
    ask("Sealed notes are unlocked", "Decrypted on this computer with your key:", [["ok", "Close", true]], box);
  };
  return w;
}

// Every key on a vault's list as rows: holder, working or waiting, kind, fingerprint and who set it up; first, who
// sealed the keyring last, marked when that was not through this app.
function holderRows(h, people) {
  const rows = el("div", "list");
  if (h.sealed_by) rows.append(h.sealed_in_app ? el("p", "sub", `Keyring last sealed by ${h.sealed_by} in this app.`)
    : stateText(el("p", "method m-temporary"), "circle-alert", `Keyring last sealed by ${h.sealed_by} outside this app: check that it was meant.`));
  for (const k of h.keys) {
    const who = people.find(p => p.login.toLowerCase() === (k.account || "").toLowerCase());
    const state = k.working ? keyGlyph(who ? who.owner : false) : stateText(el("span", "method m-temporary"), "circle-alert", "Waiting for access");
    const by = k.added_by ? (k.by_app ? `set up by ${k.added_by}` : `added by hand by ${k.added_by}`) : "not shipped yet";
    const note = el("span", "sub", `${keyKind(k)} ${k.fp.slice(0, 8)}, ${by}`);
    rows.append(k.account ? personRow(k.account, who ? who.name : "", state, note)
      : kind(item("Not given to anyone yet", "An owner with a key chooses its holder in Give access", null, state, note), "key-round"));
  }
  return rows;
}

// Where to touch: a YubiKey has no button, only its gold ring; the team's boards use their BOOT button.
const TOUCH = "Touch the key: a YubiKey's gold ring, a board's BOOT button";

// The accounts holding a working key for sealed notes in the vault at `path` (any vault here when none is given).
async function keyHolders(path) {
  for (const p of path ? [path] : Object.values(local.copies || {})) {
    const h = await invoke("sealed_holders", { path: p }).catch(() => null);
    if (h && h.keys.length) return new Set(h.keys.filter(k => k.working && k.account).map(k => k.account.toLowerCase()));
  }
  return new Set();
}
const keyGlyph = owner => owner
  ? glyph("tag", "key-round", "Owner with key", "Owner with key: holds a key for sealed notes, and can set up new keys and give them access")
  : glyph("tag", "key-round", "Member with key", "Member with key: holds a key for sealed notes, and can read and write them");

// The organisation's own people (members and owners, not outside interns or guests), for choosing a key's holder.
function teamPeople(s) {
  const a = (s.vaults.find(v => v.access) || {}).access;
  if (!a) return [];
  return Object.entries(a.people).filter(([, p]) => !p.outside).map(([login, p]) => ({ login, name: p.name || login, owner: p.grants === null }))
    .sort((x, y) => (y.owner - x.owner) || x.name.localeCompare(y.name));
}

// Owners' People page: every key for sealed notes, per vault, whose it is and whether it works yet.
async function keysSection(people, vaults) {
  const sec = el("div", "section"), head = el("header");
  head.append(el("h2", null, "Keys for sealed notes"), info("Each holder's key opens every sealed note in that vault. A key works once an owner with a key gives it access; new keys are set up on Team access."));
  sec.append(head);
  let any = false;
  for (const [repo, p] of Object.entries(local.copies || {})) {
    const h = await invoke("sealed_holders", { path: p }).catch(() => null);
    if (!h || !h.keys.length) continue;
    any = true;
    const name = (vaults.find(v => v.repo === repo) || {}).name || repo;
    sec.append(el("h3", null, h.yubikey_only ? `${name} (YubiKeys only)` : name), holderRows(h, people));
  }
  return any ? sec : el("span");
}

// A PIN field with its label and a button that shows or hides what was typed.
function pinField(label) {
  const box = el("label", "pin-field"), row = el("span", "pin-row"), input = el("input");
  input.type = "password"; input.autocomplete = "off";
  const eye = iconButton("eye", "Show PIN", "small ghost", true); eye.type = "button";
  eye.onclick = () => {
    const show = input.type === "password"; input.type = show ? "text" : "password";
    const words = show ? "Hide PIN" : "Show PIN";
    eye.replaceChildren(icon(show ? "eye-off" : "eye")); eye.setAttribute("aria-label", words); eye.dataset.tip = words;
  };
  row.append(input, eye); box.append(el("span", "sub", label), row);
  box.value = () => input.value;
  return box;
}
async function askPin() {
  const f = pinField("PIN");
  return await ask("Unlock sealed notes", "Enter your key's PIN, then touch the key. Sealed notes then open in Obsidian until you lock them or quit this app.",
    [["cancel", "Cancel"], ["unlock", "Unlock", true]], f) === "unlock" && f.value() || null;
}
const ADD_KEY_SAYS = "For a key that needs no flashing, such as a YubiKey. Touch it when it blinks; other keys may stay plugged in. Its holder is chosen in Give access.";
async function askKeyPin() {
  const f = pinField("The key's PIN");
  return await ask("Add a key you already have?", ADD_KEY_SAYS, [["cancel", "Cancel"], ["add", "Add key", true]], f) === "add" && f.value() || null;
}
async function askNewKeyPin(reason) {
  const a = pinField("New PIN for this key, at least 4 characters"), again = pinField("New PIN again");
  const box = el("div", "pin-fields"); box.append(a, again);
  if (await ask("Add a key you already have?", (reason ? reason + " " : "") + "This key has no PIN yet; the one you type becomes its PIN. " + ADD_KEY_SAYS,
    [["cancel", "Cancel"], ["add", "Add key", true]], box) !== "add") return null;
  if (a.value().length < 4) return askNewKeyPin("The PIN needs at least 4 characters.");
  if (a.value() !== again.value()) return askNewKeyPin("The two PINs were different.");
  return a.value();
}

// Which plugged-in key to use: null when there is only one (the app takes it), undefined when cancelled. `not` is the
// key that unlocked: it is listed last and not chosen first, since adding a key means the other one.
async function pickKey(title, not) {
  const { keys } = await invoke("sealed_devices");
  if (keys.length < 2) return null;
  const sel = el("select");
  const label = d => `${d.name}${d.id === not ? " (unlocked the notes)" : ""}`;
  keys.slice().sort((a, b) => (a.id === not) - (b.id === not)).forEach(d => sel.append(new Option(label(d), d.id)));
  const box = el("label", "pin-field"); box.append(el("span", "sub", "Keys plugged in"), sel);
  return await ask(title, "More than one security key is plugged in.", [["cancel", "Cancel"], ["ok", "Use this key", true]], box) === "ok" ? sel.value : undefined;
}

// A key just handed out carries the shared PIN and refuses to work until it gets one of the holder's own.
async function newPin(reason = "", dev = null) {
  const a = pinField("New PIN, at least 4 characters"), again = pinField("New PIN again");
  const box = el("div", "pin-fields"); box.append(a, again);
  if (await ask("Choose your own PIN", (reason ? reason + " " : "") + "This key still has the PIN it was handed out with. Choose your own; you will use it to unlock sealed notes from now on.",
    [["cancel", "Cancel"], ["set", "Change PIN", true]], box) !== "set") return null;
  if (a.value().length < 4) return newPin("The new PIN needs at least 4 characters.", dev);
  if (a.value() !== again.value()) return newPin("The two new PINs were different.", dev);
  await invoke("sealed_change_pin", { old: null, new: a.value(), dev });
  toast(`PIN changed. ${TOUCH} to unlock.`);
  return a.value();
}

// A member asks for more on one repo: pick read or write, add a note, it lands as an issue the owners see.
function requestControl(a, repo, rank) {
  const pending = a.requests.find(r => r.repo === repo);
  if (pending) return el("span", "tag", `Requested ${pending.level}`);
  const wrap = el("span", "req"), btn = el("button", "small ghost", "Request access");
  btn.onclick = () => {
    const level = el("select");
    if (rank < 1) level.append(new Option("Read", "read"));
    level.append(new Option("Write", "write"));
    const note = el("input"); note.placeholder = "What you need it for";
    const send = el("button", "small", "Send request"), msg = el("span", "sub");
    send.onclick = async () => {
      try { await working(send, "Sending", () => invoke("request_access", { org: a.org, repo, level: level.value, note: note.value })); toast("Request sent to the owners"); await loadTeam(); }
      catch (e) { msg.textContent = `GitHub refused: ${e}`; }
    };
    wrap.replaceChildren(level, note, send, msg);
    note.focus();
  };
  wrap.append(btn);
  return wrap;
}

// Set by vaultSection for owners: clicking a permission opens who-can-open-this for that repo.
let editAccess = null;

function node(title, where, rank, repo, extra, group) {
  const n = el("div", "node" + (group ? " group" : ""));
  n.append(el("span", "title", title), el("span", "where", where || ""));
  if (repo) {
    let p = pill(rank);
    if (editAccess) {
      // an owner changes who can open the repo from its level: a real button, so keyboard and screen readers reach it
      const ed = editAccess, word = LABEL[rank];
      p = el("button", `perm p${rank} glyph edit`); p.type = "button";
      p.append(icon(LEVEL_SAYS[word][0]), el("span", "sr", word));
      p.dataset.tip = `${LEVEL_SAYS[word][1]}. Click to change who can open it.`;
      p.setAttribute("aria-label", `${word}. Who can open ${repo}`);
      p.onclick = () => ed(repo);
    }
    n.append(p);
    const x = extra(repo, rank); if (x) n.append(x);
  }
  return n;
}

// The interns the People list last read (outside collaborators and people invited to single repos), so the
// who-can-open dialog can show them without asking GitHub again.
let internsNow = [];

// Owners: everyone's level on one repo, changed in place. `code` is the repo's row from pr_permissions when it is
// a code repo: the levels then come from that row, and members can also be given the right to merge.
async function accessDialog(a, repo, code) {
  const codeLevel = l => !code ? null : code.merge.includes(l) ? 3 : code.write.includes(l) ? 2 : code.read.includes(l) ? 1 : 0;
  const box = el("div", "access-list");
  const msg = el("p", "sub");
  let changed = false;   // the page is read again only when something was changed here
  // one row with a level to pick; `after(level)` keeps the caller's own record in step
  const row = (title, sub, tag, now, login, after) => {
    const r = el("div", "item"), text = el("div", "text");
    text.append(el("div", "title", title), el("div", "sub", sub));
    r.append(text);
    if (tag) r.append(el("span", "tag", tag));
    const pick = el("select");
    [["0", "No access"], ["1", "Read"], ["2", code ? "Write, opens pull requests" : "Write"]].forEach(([v, l]) => pick.append(new Option(l, v)));
    // merging is membership of the repo's merge team, which GitHub keeps to members of the organisation
    if (code && !tag) pick.append(new Option("Can merge", "3"));
    pick.value = String(now);
    pick.onchange = async () => {
      pick.disabled = true; msg.textContent = "";
      const spin = el("span", "spinner"); pick.before(spin);
      try {
        const to = +pick.value;
        if (to === 3) toast(await invoke("merge_right", { org: a.org, repo, login, add: true }));
        else {
          if (now === 3 && code.extra.includes(login)) await invoke("merge_right", { org: a.org, repo, login, add: false });
          toast(await invoke("set_access", { org: a.org, repo, login, level: to }));
        }
        now = to; after(now); changed = true;
      }
      catch (e) { msg.textContent = e; pick.value = String(now); }
      spin.remove(); pick.disabled = false;
    };
    r.append(pick);
    return r;
  };
  // people outside the organisation come first, under their own heading: listed after a dozen members they were
  // below the fold of the dialog and looked as if they could not be chosen at all
  const members = [];
  Object.entries(a.people).sort(([, x], [, y]) => x.name.localeCompare(y.name)).forEach(([login, p]) => {
    if (p.outside) return;   // interns have their own rows; a member's row could put them on a team
    if (p.grants === null) {
      const r = el("div", "item"), text = el("div", "text");
      text.append(el("div", "title", p.name === login ? login : p.name), el("div", "sub", login));
      r.append(text, pill(4, "plain", "Owners can open every repo"));
      return members.push(r);
    }
    members.push(row(p.name === login ? login : p.name, login, null, codeLevel(login) ?? Math.min(p.grants[repo] || 0, 2), login, level => { p.grants[repo] = level; }));
  });
  // interns are outside the organisation: their access is per repo, given here like anyone's. The list is the
  // People page's; opened from Team access before that page was ever shown, it was empty and no intern was offered
  if (!internsNow.length) await invoke("org_people", { org: a.org }).then(p => { internsNow = p.interns || []; }, () => {});
  const RANK = { admin: 2, maintain: 2, write: 2, triage: 1, read: 1 };
  if (internsNow.length) box.append(el("div", "access-group", "Interns and guests"));
  internsNow.forEach(i => {
    const has = i.repos.find(r => r.repo === repo);
    const now = has ? (RANK[has.level] ?? 1) : 0;
    box.append(row(i.login, has && has.invite ? `${i.login}, invited, not accepted yet` : i.login, "Intern", now, i.login, level => {
      i.repos = i.repos.filter(r => r.repo !== repo);
      if (level) i.repos.push({ repo, level: level === 2 ? "write" : "read", invite: null });
    }));
  });
  if (internsNow.length) box.append(el("div", "access-group", "Members"));
  box.append(...members, msg);
  await ask(`Who can open ${repo}`, code ? "Changes apply on GitHub as soon as you pick them. Someone outside the organisation gets an invitation to accept first."
    : "Changes apply on GitHub as soon as you pick them.", [["done", "Done", true]], box);
  if (changed && !code) loadTeam();
  return changed;
}

function tree(t, grants, extra) {
  const li = el("li");
  const rank = t.repo ? (grants === null ? 4 : (grants[t.repo] || 0)) : 0;
  li.append(node(t.title, t.detail, rank, t.repo, extra, t.children.length));
  if (t.children.length) {
    const ul = el("ul");
    t.children.forEach(c => ul.append(tree(c, grants, extra)));
    li.append(ul);
  }
  return li;
}

// Set after step 1 (GitHub) succeeds or the account switches, so the badge runs step 2 at once.
let labSignInNext = false;

// Machines, one row each, and whether this computer can connect to it right now. Members only ever
// connect through Cloudflare (Access for the GitHub sign-in, a tunnel for SSH), never to a machine's address.
// Which project lives where is the vault plugin's job; here only the machine matters.
// guest: {remove(host)} for a guest's own machines (no vault rules: no who-line, a sign-in per row, a remove mark).
function machinesSection(machines, org, user, guest) {
  const sec = el("div", "section");
  const head = el("header");
  const again = iconButton("refresh-cw", "Check again", "small ghost", true);
  const title = el("h2", null, "Reachable now");
  title.append(info("Whether this computer can reach each machine right now, through Cloudflare. The team's machines, reached only through Cloudflare after you sign in with GitHub. Click a machine for its hardware and desktops."));
  head.append(title, el("span", "grow"), again);
  sec.append(head);
  const hosts = [...new Map(machines.map(m => [m.host, m])).values()];
  const byHost = Object.fromEntries(hosts.map(m => [m.host, m]));
  // vault rules `hidden`: no row of its own (minerva, the way to the HPC), still checked for the machines behind it
  const listed = hosts.filter(m => !m.hidden);
  // owners: the people let in by email (interns), read once for all machines
  const guests = org && (org.people[user] || {}).grants === null ? machineGuests(org.org, hosts.map(m => m.host), Object.keys(org.people).filter(l => !org.people[l].outside)) : null;
  const carries = h => machines.filter(m => m.host === h && m.repo).map(m => m.repo).join(", ");
  const list = el("div", "list"), pills = {}, meters = {}, specs = {}, signIns = {}, blocks = {};
  // ssh per machine: the heading's button (only where this computer can start a terminal), the copyable line in the
  // opened card, the account, and why the last button press failed
  const sshBtns = {}, sshRows = {}, sshAcct = {}, sshFail = {};
  let sshAliases = false;   // "Set up connections" is current here, so plain `ssh account@host` works as well
  const live = new Set();   // machines whose status page answered: signed in and reachable, whatever an older check said
  let lastState = null;
  const look = {}, diskLow = {};   // per host: what its state chip says, and a disk running out (for the opening strip)
  // the hidden ones still get detached parts, so the status and checks can paint them like any other
  hosts.filter(m => !listed.includes(m)).forEach(m => { pills[m.host] = el("span"); meters[m.host] = el("span"); specs[m.host] = el("div"); look[m.host] = "checking"; });
  listed.forEach(m => {
    const p = el("span", "perm checking"); p.append(el("span", "spinner"));
    pills[m.host] = p; look[m.host] = "checking";
    const right = [];
    let rmMark = null;   // a guest's own machine: removed from the list at the row's end
    if (m.sometimes) { const t = el("span", "tag worded"); t.append(icon("moon"), "Often off"); t.dataset.tip = "Often off: this machine is switched off at times"; right.push(t); }
    if (m.via) right.push(el("span", "tag", `Through ${m.via}`));
    meters[m.host] = el("span", "meters");
    // signing in to this one machine, from its row, through the browser: for a guest, who has no team sign-in covering
    // the others, and for anyone else let in machine by machine, as the sure way when the quiet asking found nothing
    if ((guest || outsider(org, user)) && m.tunnel && !m.via) {
      // two ways in: this computer's browser, or the address by itself, to copy into any browser or scan with a
      // phone (a computer whose browser will not open, or one the person does not want to sign in to GitHub on)
      const both = signIns[m.host] = el("span", "sign-ins"); both.hidden = true;
      const b = el("button", "small", "Sign in"), other = iconButton("copy", "Get the sign-in address, to open on a phone or in another browser", "small ghost", true);
      const start = (ctl, elsewhere) => async e => {
        e.stopPropagation();
        const note = el("span", "sub"); both.after(note);
        try { toast(await withAddress(note, () => working(ctl, elsewhere ? "Waiting for the other device" : "Waiting for the browser", () => invoke("access_login", { tunnels: [m.tunnel], elsewhere })))); }
        catch (err) { refusedNote(m.host, true); toast(String(err)); }
        note.remove();
        window.dispatchEvent(new Event("lab-signed-in"));
      };
      b.onclick = start(b, false); other.onclick = start(other, true);
      both.append(b, other);
      right.push(both);
    }
    if (guest) {
      rmMark = iconButton("x", `Remove ${m.host} from this list`, "small ghost row-act", true);
      rmMark.onclick = e => { e.stopPropagation(); guest.remove(m.host); };
    }
    // a machine with its own tunnel can be reached by ssh: members as the account the vault's rules name (else ntk),
    // a guest as the account its desktops run as, once known
    // a machine behind another (the HPC behind minerva): the jump machine's terminal, going on with ssh -t <host>
    const jump = m.via && byHost[m.via], door = m.tunnel && !m.via ? m : jump && jump.tunnel && !guest ? jump : null;
    if (door) {
      sshAcct[m.host] = door.user || (guest ? null : "ntk");
      sshRows[m.host] = el("div", "spec hw"); sshRows[m.host].hidden = true;
      if (canOpenTerminal()) {
        const b = sshBtns[m.host] = iconButton("square-terminal", "", "small ghost", true); b.hidden = true;
        b.onclick = async e => {
          e.stopPropagation(); sshFail[m.host] = null;
          try { toast(await working(b, "", () => invoke("open_ssh", { tunnel: door.tunnel, user: sshAcct[m.host], onward: door === m ? null : m.host }))); }
          catch (err) { sshFail[m.host] = String(err); }
          paintSsh(m.host);
        };
        right.push(b);
      }
    }
    const row = kind(item(m.host, [m.note, carries(m.host) && `Carries ${carries(m.host)}`].filter(Boolean).join(". ") || null, null, ...right, p, ...(rmMark ? [rmMark] : [])), "server");
    row.classList.add("machine", "click");
    row.querySelector(".title").classList.add("chip");
    row.querySelector(".text").append(meters[m.host]);   // live numbers sit under the name, the right side keeps the status
    // the row is a disclosure: open by default, it shows who may connect (always known) and, once the machine
    // answers, its hardware and desktops; a click or Enter or Space folds it
    const detail = el("div", "specs"); detail.id = `specs-${m.host}`;
    specs[m.host] = el("div");
    detail.append(specs[m.host]);
    if (org) detail.append(whoCanConnect(m.host, machines, org, user, guests));
    row.tabIndex = 0; row.setAttribute("role", "button"); row.setAttribute("aria-expanded", "true"); row.setAttribute("aria-controls", detail.id);
    const fold = () => { detail.hidden = !detail.hidden; row.setAttribute("aria-expanded", String(!detail.hidden)); };
    row.onclick = fold;
    row.onkeydown = e => { if (e.target === row && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); fold(); } };
    list.append(row, detail);
    blocks[m.host] = [row, detail];
  });
  // Machines this person can use come first, then the ones that need something from them, then the rest; within a
  // group the vault's own order stays. Only when the order really changes, and never under someone typing or picking.
  const RANK = { up: 0, "sign-in": 1, checking: 1, down: 2, "no-tunnel": 2, refused: 3, none: 3 };
  const sortByReach = () => {
    const now = [...list.children].filter(c => c.classList.contains("machine")).map(c => Object.keys(blocks).find(h => blocks[h][0] === c));
    const want = hosts.map(m => m.host).filter((h, i, a) => a.indexOf(h) === i && blocks[h])
      .map((h, i) => [h, RANK[look[h]] ?? 2, i]).sort((a, b) => a[1] - b[1] || a[2] - b[2]).map(x => x[0]);
    if (want.join() === now.join() || (list.contains(document.activeElement) && /^(SELECT|INPUT)$/.test(document.activeElement.tagName))) return;
    want.forEach(h => list.append(...blocks[h]));
  };
  // a state chip: a glyph when all is as it should be, words where it deviates
  const LOOK = { up: ["s-ok", "check", "Can connect"], down: ["p0 s-bad", "x", "Can't connect"], "no-tunnel": ["p0 s-bad", "x", "Tunnel not set up"],
                 "sign-in": ["s-warn", "circle-alert", guest || outsider(org, user) ? "Not signed in" : "Finish sign-in on Team access"], none: ["p0", "lock", "No access"],
                 refused: ["p0 s-bad", "lock", "Not let in"] };
  const setLook = (host, key) => {
    const p = pills[host], [cls, name, word] = LOOK[key] || LOOK.down;
    look[host] = LOOK[key] ? key : "down";
    p.className = "perm " + cls;
    if (key === "up" || key === "none") {
      p.classList.add("glyph"); p.tabIndex = 0;
      p.replaceChildren(icon(name), el("span", "sr", word));
      p.dataset.tip = key === "up" ? `Can connect: this computer reaches ${host} now, through Cloudflare` : LEVEL_SAYS["No access"][1];
    } else { p.removeAttribute("tabindex"); delete p.dataset.tip; p.replaceChildren(icon(name), word); }
    if (signIns[host]) signIns[host].hidden = key !== "sign-in";
    if (guest && key === "refused") refusedNote(host, false);
    paintSsh(host);
  };
  // The heading's SSH button and the card's line to copy, for a machine the person may reach now (up, or a sign-in
  // away: the command signs in first). The line is also where a failed button press lands, its sentence above it.
  function paintSsh(host) {
    const r = sshRows[host], b = sshBtns[host], acct = sshAcct[host];
    if (!r) return;
    const reach = look[host] === "up" || look[host] === "sign-in";
    r.hidden = !reach;
    if (b) {
      b.hidden = !reach || !acct;
      if (acct) { const via = byHost[host] && byHost[host].via, words = via ? `Open a terminal on ${host} through ${via}` : `Open your session on ${host}: it keeps running when the window closes`; b.setAttribute("aria-label", words); b.dataset.tip = words; }
    }
    if (!reach) return;
    // the copied command opens the person's lasting session too; plain ssh stays for those who set up connections
    const m = byHost[host], line = m.via ? `aiwalk-setup ssh ${acct || "ACCOUNT"}@${m.via} ssh -t ${host}` : `aiwalk-setup ssh --session ${acct || "ACCOUNT"}@${host}`;
    const k = el("span", "k"), v = el("div"), copy = iconButton("copy", `Copy the ssh command for ${host}`, "small ghost", true);
    k.append(icon("square-terminal"), el("span", "sr", "SSH")); k.dataset.tip = "SSH";
    copy.style.marginLeft = "8px";
    copy.onclick = e => { e.stopPropagation(); navigator.clipboard.writeText(line).then(() => toast(`Copied the ssh command for ${host}`), () => toast(line)); };
    // the account's name is not put on the page (a shared screen, a screenshot); it travels only in what is copied
    v.append(el("span", "sub", "ssh command"), copy);
    if (!acct) v.append(el("span", "sub", " Replace ACCOUNT with the account the owner named."));
    r.replaceChildren(k, v);
    // the failure sentence spans the row above the line, so the SSH mark stays level with the command
    if (sshFail[host]) { const w = el("p", "warn"); w.style.cssText = "margin: 0; grid-column: 1 / -1"; w.append(icon("circle-alert"), sshFail[host]); r.prepend(w); }
    if (!r.isConnected) specs[host].append(r);
  }
  // a guest whom Access turns away: say so on the row, with the email Access knows this account by when it can tell
  const refusedNote = async (host, signIn) => {
    const line = el("p", "ask-line");
    line.append(icon("lock"), `${signIn ? "Sign-in was not finished. If the browser said this account may not come in, an" : "An"} owner has not let this account in to ${host}, or has taken it out again.`);
    specs[host].replaceChildren(line);
    const id = await invoke("lab_identity", { tunnels: hosts.map(m => m.tunnel).filter(Boolean) }).catch(() => null);
    if (id && id.email) line.append(` Access knows this account as ${id.email}: give the owner that address.`);
  };
  // the page's opening strip, from the same states
  const paintOpening = () => {
    const page = document.getElementById("machines");
    if (!sec.isConnected) return;
    const of = k => hosts.map(m => m.host).filter(h => look[h] === k);
    // a machine with no tunnel yet is not set up, which is not the same as down: it is said quietly, not in red
    const up = of("up"), off = of("none"), bad = of("down"), unset = of("no-tunnel"), refused = of("refused");
    if (of("checking").length === hosts.length)
      return setOpening(page, ["wait", "Checking the machines.", [], [{ icon: "circle-dashed", text: "Checking", tone: "calm", tip: "Checking the machines" }]]);
    const warns = hosts.map(m => m.host).filter(h => diskLow[h]).map(h => [h, diskLow[h]]);
    const items = [], detail = [];
    if (up.length) { items.push({ icon: "server", num: up.length, chips: up, tip: `${up.length === 1 ? "1 machine is" : `${up.length} machines are`} up: ${up.join(", ")}` });
      detail.push(`Within reach: ${up.join(", ")}.`); }
    if (off.length) { const t = `${plural(off.length, "other needs", "others need")} access from an owner`; items.push({ icon: "lock", num: off.length, unit: "no access", tone: "calm", tip: t }); detail.push(` ${t}.`); }
    warns.forEach(([h, w]) => { items.push({ icon: "circle-alert", chips: [h], text: w, tone: "warn", tip: `${h}: ${w}` }); detail.push(` ${h}: ${w}.`); });
    if (refused.length) { const t = `Not let in: ${refused.join(", ")}`; items.push({ icon: "lock", chips: refused, text: "not let in", tone: "warn", tip: t }); detail.push(` ${t}.`); }
    if (unset.length) { const t = `Not set up yet: ${unset.join(", ")}`; items.push({ icon: "circle-dashed", num: unset.length, unit: "not set up", tone: "calm", tip: t }); detail.push(` ${t}.`); }
    if (bad.length) {
      items.push({ icon: "circle-x", chips: bad, text: "down", tone: "bad", tip: `Cannot be reached: ${bad.join(", ")}` });
      return setOpening(page, ["bad", `${bad.length} of ${plural(hosts.length, "machine")} cannot be reached.`, [...detail, ` Down: ${bad.join(", ")}.`], items]);
    }
    const lead = up.length === 1 ? "1 machine is up." : `${up.length} machines are up.`;
    const looks = warns.length + refused.length;
    setOpening(page, [looks ? "warn" : "ok", looks ? lead.replace(".", `, ${looks} ${looks === 1 ? "needs" : "need"} a look.`) : lead, detail, items]);
  };
  queueMicrotask(paintOpening);
  const help = el("div");
  sec.append(help, list);

  // a machine reached through another one shares that one's way in
  const way = m => byHost[m.via] || m;
  const check = async () => {
    Object.entries(pills).forEach(([h, p]) => { look[h] = "checking"; p.className = "perm checking"; p.removeAttribute("tabindex"); delete p.dataset.tip; p.replaceChildren(el("span", "spinner")); });
    paintOpening();
    const targets = [...new Map(hosts.map(m => [way(m).host, way(m).tunnel || null])).entries()];
    // someone let in machine by machine: an owner may have let them in since the last look, so each machine is asked
    // again (without the browser) before its state is read; without this a new permission never showed
    if (outsider(org, user)) await invoke("access_login", { tunnels: targets.map(([, t]) => t).filter(Boolean), quiet: true }).catch(() => {});
    const state = await working(again, "Checking", () => invoke("reachable", { machines: targets }));
    for (const h of Object.keys(state)) if (live.has(h)) state[h] = "up";
    lastState = state;
    // for someone who is not a member, a machine with no sign-in after signing in is one that does not let them in
    hosts.forEach(m => setLook(m.host, ruledOut(org, way(m).host, machines, user) ? "none" : state[way(m).host]));
    sortByReach();
    paintOpening();
    await showHelp(state);
  };

  // what this computer still needs: the ssh aliases (the sign-in itself is step 2 on the badge)
  async function showHelp(state) {
    help.replaceChildren();
    const ssh = onPhone() ? null : await invoke("ssh_status", { machines });
    if (ssh === "missing") {
      const b = el("button", "small", "Set up connections");
      b.onclick = async () => {
        if (await ask("Set up connections on this computer?", "The app adds the machines to your SSH settings (~/.ssh/config) as one marked block, so ssh <account>@host-20 goes through Cloudflare. The rest of the file stays as it is, and the old file is kept as config.bak.",
          [["cancel", "Cancel"], ["ok", "Set up connections", true]]) !== "ok") return;
        try { toast(await working(b, "Setting up", () => invoke("ssh_setup", { machines }))); } catch (e) { toast(e); }
        showHelp(state);
      };
      help.append(item("Connections are not set up on this computer", "Needed once, so ssh knows to go through Cloudflare.", null, b));
    } else if (ssh === "current") {
      help.append(el("p", "sub", "Connections are set up on this computer."));
    }
    if (sshAliases !== (ssh === "current")) { sshAliases = ssh === "current"; hosts.forEach(m => paintSsh(m.host)); }
    pickPrimary(document.getElementById("machines"));
  }
  // live numbers from each machine's status page, every 15 s while this page is on screen
  const bar = (label, pct, title) => {
    const b = el("span", "meter-mini"); b.dataset.tip = title;
    const v = Math.max(0, Math.min(100, pct || 0));
    const fill = el("i"); fill.style.width = `${v}%`;
    if (v >= 85) fill.className = "hot";
    const track = el("span", "track"); track.append(fill);
    b.append(el("span", "k", label), track, el("span", "v", `${Math.round(v)}%`));
    return b;
  };
  const gb = x => x == null ? "?" : `${Math.round(x)} GB`;
  const status = async () => {
    const tunnels = hosts.filter(m => m.tunnel).map(m => [m.host, m.tunnel]);
    if (!tunnels.length) return;
    const [all, open] = await Promise.all([invoke("machine_status", { tunnels }), invoke("forwards")]);
    for (const [host, s] of Object.entries(all)) {
      const g = s.gpus || [];
      const gpu = g.length ? Math.max(...g.map(x => x.util || 0)) : null;
      // its status page answered through Cloudflare, so this computer is signed in and the tunnel is up
      live.add(host);
      setLook(host, "up");
      const memPct = s.mem_gb ? 100 * s.mem_used_gb / s.mem_gb : 0;
      meters[host].replaceChildren(bar("CPU", s.cpu_pct, `CPU ${s.cpu_pct}% of ${s.threads} threads, load ${s.load.join(" ")}`),
        bar("RAM", memPct, `Memory ${s.mem_used_gb} of ${s.mem_gb} GB in use`),
        ...(gpu == null ? [] : [bar("GPU", gpu, g.map(x => `${x.name}: ${x.util}%, ${Math.round(x.mem_used_mb / 1024)}/${Math.round(x.mem_total_mb / 1024)} GB`).join("\n"))]));
      // hardware: [label, its icon, which of several, value]; the label is its icon, the words in its tooltip
      const d = [["Processor", "cpu", "", `${s.cpu} (${s.threads} threads)`], ["Memory", "memory-stick", "", `${s.mem_used_gb} of ${s.mem_gb} GB in use`],
        ...g.map((x, i) => ["GPU", "gpu", g.length > 1 ? String(i) : "", `${x.name}, ${x.util}% busy, ${(x.mem_used_mb / 1024).toFixed(1)} of ${Math.round(x.mem_total_mb / 1024)} GB, ${x.temp_c} °C`]),
        // every disk the machine reports (older host tools report the system disk alone)
        ...((s.disks && s.disks.length ? s.disks : [{ mount: "/", free_gb: s.disk_free_gb, total_gb: s.disk_gb }])
          .map(d => ["Disk", "hard-drive", "", `${gb(d.free_gb)} free of ${gb(d.total_gb)}${d.mount === "/" ? "" : ` at ${d.mount}`}`])), ["System", "server-cog", "", `${s.os}, up ${Math.round(s.uptime_h / 24)} days, ${s.users} signed in`]];
      specs[host].replaceChildren(...d.map(([k, name, n, v]) => {
        const r = el("div", "spec hw"), label = el("span", "k");
        label.append(icon(name), el("span", "sr", n ? `${k} ` : k), n);
        label.dataset.tip = n ? `${k} ${n}` : k;
        r.append(label, el("span", null, v)); return r; }));
      diskLow[host] = s.disk_free_gb != null && s.disk_free_gb < 20 ? `disk almost full, ${gb(s.disk_free_gb)} left` : null;
      if (diskLow[host]) { const w = el("p", "warn"); w.append(icon("circle-alert"), `Disk almost full: ${gb(s.disk_free_gb)} left.`); specs[host].append(w); }
      if (guest && !sshAcct[host]) sshAcct[host] = ((s.desktops || []).find(d => d.kind !== "rdp") || {}).user || null;
      if (sshRows[host]) { specs[host].append(sshRows[host]); paintSsh(host); }
      if (s.host_tools && !onPhone()) specs[host].append(hostTools(byHost[host], s.host_tools));
      if (sshAcct[host] && !onPhone() && hosts.some(x => x.host !== host && x.tunnel && sshAcct[x.host])) specs[host].append(sendFiles(byHost[host]));
      if (owner && !onPhone()) specs[host].append(repoKeys(byHost[host]));
      // shown with no desktop running too (a machine just restarted has none), or there is nowhere to start the first
      // one from; a guest whose account on the machine is not known yet cannot start one, so sees the row only once one runs
      if (((s.desktops || []).length || sshAcct[host]) && !onPhone()) specs[host].append(desktopList(byHost[host], s.desktops || [], open));
      // a cluster reached through this machine (rooster through horse) comes in the same answer
      if (s.cluster) hosts.filter(x => x.via === host).forEach(x => clusterView(x.host, s.cluster));
    }
    // a check that finished before these numbers arrived may still be asking for a sign-in
    if (lastState && [...live].some(h => lastState[h] !== "up")) { live.forEach(h => lastState[h] = "up"); showHelp(lastState); }
    paintOpening();
  };
  // Whether the machine runs the exo, exo-status.py and exo-desktop this app carries; owners can copy them over.
  const owner = org && (org.people[user] || {}).grants === null;
  function hostTools(m, line) {
    const r = el("div", "row"), msg = el("span", "sub");
    r.append(el("span", null, line));
    if (owner) {
      const b = iconButton("wrench", "Update host tools", "small ghost", true);
      b.onclick = async e => {
        e.stopPropagation(); msg.textContent = "";
        const account = m.user || "ntk";
        if (await ask(`Update host tools on ${m.host}?`, `The app copies exo, exo-status.py, exo-desktop and exo-term into ~/.local/bin of ${account} and restarts the status page. Desktops and running work are left alone.`,
          [["cancel", "Cancel"], ["ok", "Update host tools", true]]) !== "ok") return;
        try { toast(await working(b, "Updating", () => invoke("update_host_tools", { tunnel: m.tunnel, user: account }))); status(); }
        catch (err) { msg.textContent = err; }
      };
      r.append(b, msg);
    }
    return r;
  }
  // A folder from this machine straight to another over the team's own network (send.rs): the files do not come out
  // through Cloudflare and back. Asked in a dialog, since the card is redrawn every 15 s and would empty a field.
  function sendFiles(m) {
    const r = el("div", "row"), b = iconButton("arrow-up-from-line", "Send files", "small ghost", true);
    r.append(el("span", null, "Send a folder to another machine"), b);
    b.onclick = async e => {
      e.stopPropagation();
      const box = el("div", "invite"), path = el("input"), dest = el("input"), to = el("select");
      const field = (label, input) => { const f = el("label", "field"); f.append(el("span", "label", label), input); return f; };
      [path, dest].forEach(i => { i.autocomplete = "off"; i.spellcheck = false; });
      path.placeholder = "~/emg_data/S02"; dest.placeholder = "emg_data/";
      hosts.filter(x => x.host !== m.host && x.tunnel && sshAcct[x.host]).forEach(x => to.append(new Option(x.host, x.host)));
      box.append(field(`Folder or file on ${m.host}`, path), field("To", to), field("Into this folder there", dest));
      if (await ask(`Send files from ${m.host}`, `${m.host} copies them straight to the other machine, not through this computer. The other machine lets ${m.host} write into that one folder for this transfer only. Every file is compared after it arrives.`,
        [["cancel", "Cancel"], ["ok", "Send", true]], box) !== "ok" || !path.value.trim() || !dest.value.trim()) return;
      const t = byHost[to.value];
      try { toast(await working(b, "Sending", () => invoke("send_files", { fromTunnel: m.tunnel, fromUser: sshAcct[m.host], path: path.value, toTunnel: t.tunnel, toUser: sshAcct[t.host], dest: dest.value }))); }
      catch (err) { toast(String(err)); }
    };
    return r;
  }
  // Each team repo a machine uses (a submodule's too) has a key of its own, so the shared account fetches and pushes as
  // the repo, not as a person (repokeys.rs). Owners check them and issue the missing ones. The last check is kept per
  // machine, since the card is redrawn every 15 s.
  const keyRows = {};
  const why = k => !k.key ? "no key on the machine" : !k.alias ? "no ssh alias for its key" : !k.routed ? "its address still goes to GitHub as a person"
    : k.registered === false ? "the key is not on GitHub" : k.registered === null ? "you cannot read this repo's keys" : "";
  function repoKeys(m) {
    const r = el("div"), head = el("div", "row"), title = el("span"), v = el("div"), account = m.user || "ntk";
    const check = iconButton("refresh-cw", "Check repo keys", "small ghost", true);
    check.onclick = async e => {
      e.stopPropagation();
      try { keyRows[m.host] = await working(check, "Checking", () => invoke("repo_keys", { tunnel: m.tunnel, user: account, org: org.org })); }
      catch (err) { keyRows[m.host] = { error: String(err) }; }
      paint();
    };
    const paint = () => {
      const rows = keyRows[m.host], lines = [];
      title.textContent = !rows || rows.error ? "Repo keys" : `Repo keys: ${rows.filter(k => k.ok).length} of ${rows.length} in place`;
      if (!rows) lines.push(el("span", "sub", "Not checked yet"));
      else if (rows.error) { const w = el("p", "warn"); w.append(icon("circle-alert"), rows.error); lines.push(w); }
      else if (!rows.length) lines.push(el("span", "sub", "No team repo on this machine"));
      else for (const k of rows) {
        const line = el("div", "row");
        line.append(icon(k.ok ? "circle-check" : "circle-alert"), el("span", null, k.ok ? k.repo : `${k.repo}: ${why(k)}`));
        line.dataset.tip = k.used.join("\n");
        if (!k.ok && k.registered !== null) {
          const b = iconButton("key-round", "Issue key", "small ghost", false);
          b.onclick = async e => {
            e.stopPropagation();
            if (await ask(`Issue a key for ${k.repo} on ${m.host}?`, `The machine makes ~/.ssh/deploy_${k.name} for ${account} if it has none, adds github-${k.name} to its ~/.ssh/config and sends ${k.repo}'s addresses through it. GitHub gets the public key as ${k.repo}'s deploy key, with write access, so work can be pushed from the machine.`,
              [["cancel", "Cancel"], ["ok", "Issue key", true]]) !== "ok") return;
            try { toast(await working(b, "Issuing", () => invoke("issue_repo_key", { tunnel: m.tunnel, user: account, host: m.host, repo: k.repo, urls: k.urls }))); }
            catch (err) { toast(err); }
            check.click();
          };
          line.append(b);
        }
        lines.push(line);
      }
      v.replaceChildren(...lines);
    };
    paint();
    head.append(title, check);
    r.append(head, v);
    return r;
  }
  // A SLURM cluster: totals as meters, then each node and the queues. The reading is at most a minute old.
  function clusterView(host, c) {
    const sum = k => c.nodes.reduce((a, n) => a + (n[k] || 0), 0);
    const [gu, gt, cu, ct] = ["gpu_used", "gpu_total", "cpu_used", "cpu_total"].map(sum);
    meters[host].replaceChildren(bar("GPU", gt ? 100 * gu / gt : 0, `${gu} of ${gt} GPUs allocated`),
      bar("CPU", ct ? 100 * cu / ct : 0, `${cu} of ${ct} cores allocated`),
      el("span", "sub", `${c.running} jobs running, ${c.pending} waiting`));
    const when = t => !t || t === "N/A" || t === "Unknown" ? "unknown" : new Date(t).toLocaleString([], { month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit" });
    const q = o => Object.entries(o || {}).map(([k, v]) => `${k} ${v}`).join(", ") || "none";
    const rows = [...c.nodes.map(n => [n.name, `GPU ${n.gpu_used}/${n.gpu_total}, CPU ${n.cpu_used}/${n.cpu_total}, ${n.state.toLowerCase()}${n.reason ? ` (${n.reason})` : ""}`]),
      ["Running", q(c.running_by_queue)], ["Waiting", q(c.pending_by_queue)],
      // the account this machine signs in with: its own jobs (running ones end by their limit, waiting ones show SLURM's
      // estimated start and why they wait) and its space on the shared /home
      ...(c.jobs || []).map(j => [`${c.user || "Mine"} ${j.id}`, j.state === "RUNNING"
        ? `${j.name}, ${j.queue} on ${j.where}, ${j.elapsed} of ${j.limit}, ends by ${when(j.end)}`
        : `${j.name}, ${j.queue}, ${j.state.toLowerCase()} (${j.where}), starts ${when(j.start)}`]),
      ...(c.user && c.jobs && !c.jobs.length ? [[c.user, "no jobs"]] : []),
      ...(c.home ? [[`${c.home.mount}`, `${c.used_gb != null ? `${c.user || "mine"} uses ${c.used_gb} GB, ` : ""}${c.home.free_gb} of ${c.home.total_gb} GB free (shared)`]] : []),
      ["Updated", c.time ? new Date(c.time * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) : "?"]];
    specs[host].replaceChildren(...rows.map(([k, v]) => { const r = el("div", "spec"); r.append(el("span", "k", k), el("span", null, v)); return r; }));
  }
  // Each VNC desktop listens on the machine itself only; opening one forwards a local port to it through
  // Cloudflare, and the person's own VNC viewer connects to 127.0.0.1:<that port>.
  function desktopList(m, desktops, open) {
    const box = el("div", "desktops");
    const head = el("div", "row"), msg = el("span", "sub");
    const add = iconButton("plus", "New desktop", "small ghost", true);
    add.onclick = async e => {
      e.stopPropagation(); msg.textContent = "";
      try { toast(`Desktop ${await working(add, "Starting", () => invoke("desktop", { tunnel: m.tunnel, user: desktops[0]?.user || sshAcct[m.host] || "ntk", action: "start", display: 0 }))} is ready`); status(); }
      catch (err) { msg.textContent = err; }
    };
    head.append(el("span", "k", "Desktops"), add, msg);
    box.append(head);
    desktops.forEach(d => {
      const r = el("div", "desk"), msg = el("span", "sub"), num = +d.display.slice(1);
      // the machine's own screen sharing over RDP is one more row: nothing to start or close, its sign-in is the machine's
      const rdp = d.kind === "rdp";
      const name = rdp ? "Screen sharing (RDP)" : `${d.display}  ${d.geometry || ""}  (${d.user})${d.socket ? "" : "  password"}`;
      const show = port => {
        r.replaceChildren(icon(rdp ? "screen-share" : "monitor"), el("span", "desk-name", name));
        // closing ends the desktop for everyone on it, since desktops are shared by the account; disconnecting only
        // stops this computer's view: two different glyphs, and tooltips that say the difference
        const close = iconButton("power", `Close desktop ${d.display}: ends it for everyone on it`, "small ghost", true);
        const acts = el("span", "acts");
        close.onclick = async e => {
          e.stopPropagation();
          if (await ask(`Close desktop ${d.display} on ${m.host}?`, "Anyone working on this desktop loses it, along with any unsaved work in it.",
            [["cancel", "Cancel"], ["close", "Close desktop", true]]) !== "close") return;
          try {
            await invoke("close_forward", { host: m.host, display: num });
            toast(await working(close, "Closing", () => invoke("desktop", { tunnel: m.tunnel, user: d.user, action: "stop", display: num })));
            status();
          } catch (err) { msg.textContent = err; r.append(msg); }
        };
        if (!port) {
          const b = el("button", "small ghost", "Open desktop");
          b.onclick = async e => {
            e.stopPropagation();
            try { show(await working(b, "Connecting", () => invoke("open_forward", { host: m.host, tunnel: m.tunnel, user: d.user, display: num, socket: d.socket || null, port: d.port || null }))); }
            catch (err) { msg.textContent = err; r.append(msg); }
          };
          acts.append(b, ...(rdp ? [] : [close]));
          r.append(acts);
          return;
        }
        const addr = `127.0.0.1:${port}`;
        const copy = iconButton("copy", `Copy ${addr}`, "small ghost", true), view = iconButton("external-link", "Open viewer");
        const stop = iconButton("unplug", rdp ? "Disconnect: it keeps running" : `Disconnect from ${d.display}: it keeps running`, "small ghost", true);
        copy.onclick = e => { e.stopPropagation(); navigator.clipboard.writeText(addr).then(() => toast(`Copied ${addr}`), () => toast(addr)); };
        view.onclick = e => { e.stopPropagation(); invoke("open_viewer", { port, kind: d.kind || "vnc" }); };
        stop.onclick = async e => { e.stopPropagation(); await invoke("close_forward", { host: m.host, display: num }); show(null); };
        acts.append(copy, view, stop, ...(rdp ? [] : [close]));
        r.append(el("span", "sub", rdp ? "RDP at" : "VNC at"), el("strong", "cmd", addr), acts);
      };
      show(open[`${m.host}:${num}`]);
      box.append(r);
    });
    return box;
  }

  const timer = setInterval(() => { if (!sec.isConnected) return clearInterval(timer); if (current === "machines" && !document.hidden) status(); }, 15000);
  again.onclick = () => { check(); status(); };
  const onLab = () => { if (!sec.isConnected) return window.removeEventListener("lab-signed-in", onLab); check(); status(); };
  window.addEventListener("lab-signed-in", onLab);
  check(); status();
  return sec;
}

// Owners: open requests from everyone, approve (grant and close) or decline (close).
function requestsSection(a) {
  if (!a.requests.length) return el("p", "quiet", "No access requests waiting. New ones show up here.");
  const sec = el("div", "section");
  const head = el("header");
  head.append(el("h2", null, `Waiting for you (${a.requests.length})`));
  sec.append(head);
  const list = el("div", "list");
  a.requests.forEach(r => {
    const msg = el("span", "sub");
    const note = r.body.split("\n").slice(3).join(" ").replace(/<!--.*?-->/g, "").trim();
    const act = (cmd, label, ghost) => {
      const b = el("button", "small" + (ghost ? " ghost" : ""), label);
      b.onclick = async e => {
        e.stopPropagation();
        const others = [...b.parentElement.querySelectorAll("button")].filter(x => x !== b);
        others.forEach(x => x.disabled = true);
        try { await working(b, cmd === "approve_request" ? "Approving" : "Declining", () => invoke(cmd, cmd === "approve_request" ? { org: a.org, number: r.number, repo: r.repo, level: r.level } : { org: a.org, number: r.number })); toast(cmd === "approve_request" ? `${r.author} now has ${r.level} on ${r.repo}` : "Request declined"); await loadTeam(); }
        catch (err) { msg.textContent = `GitHub refused: ${err}`; others.forEach(x => x.disabled = false); }
      };
      return b;
    };
    list.append(kind(item([chip(r.author), ` asks for ${r.level} on ${r.repo}`], note || null, null, msg,
      act("approve_request", "Approve"), act("decline_request", "Decline", true)), "inbox"));
  });
  sec.append(list);
  return sec;
}

function teamsList(a, login, person) {
  const sec = el("div");
  sec.append(el("h3", null, `Teams for ${person.name}`), el("p", "sub", "Ticking a team adds them on GitHub right away."));
  const list = el("div", "list"), msg = el("p", "sub");
  a.teams.filter(layerTeam).forEach(t => {
    const sw = switchBox(t.members.includes(login), async (on, box) => {
      box.disabled = true;
      const spin = el("span", "spinner"); box.before(spin);
      try { await invoke("set_team", { org: a.org, team: t.slug, login, member: on }); await loadTeam(login); }
      catch (e) { box.checked = !on; box.disabled = false; msg.textContent = `GitHub refused: ${e}`; }
      finally { spin.remove(); }
    });
    list.append(item(t.slug, t.repos.map(([r, rank]) => `${r} ${LABEL[rank].toLowerCase()}`).join(", "), null, sw));
  });
  sec.append(list, msg);
  return sec;
}

// Somebody who cannot open a vault yet gets one way forward: ask the owners. If even that cannot reach them
// (the account is on no team, so it cannot see the request repo), say who has to act.
function askForVault(v, orgs) {
  const box = el("div", "ask");
  const owner = v.repo.split("/")[0];
  // requests travel inside an organisation; a vault kept under a person's own account has no request repo
  if (!orgs.has(owner)) {
    box.append(el("p", null, `This account cannot open ${v.name}. It belongs to ${owner} personally, so ask ${owner} to add you on GitHub.`));
    return box;
  }
  const msg = el("p", "sub");
  const b = el("button", "small", "Ask the owners for access");
  b.onclick = async () => {
    msg.textContent = "";
    try {
      await working(b, "Sending", () => invoke("request_access", { org: v.repo.split("/")[0], repo: v.repo.split("/")[1], level: "read", note: `Asked from aIwalk Harness Portal: cannot open ${v.name} yet.` }));
      toast("Request sent to the owners"); loadTeam();
    } catch (e) {
      msg.textContent = /not found|404|could not resolve/i.test(String(e))
        ? "Your account is not on a team yet, so requests cannot reach the owners. Ask an owner to add you to the team."
        : `GitHub refused: ${e}`;
    }
  };
  box.append(el("p", null, `This account cannot open ${v.name} yet.`), b, msg);
  return box;
}

// One collapsible section per vault; the summary line says where it is and what you can do, even when folded.
function vaultSection(v, user, viewAs, orgs) {
  const sec = el("details", "section vault");
  const key = "open:" + v.repo;
  try { sec.open = localStorage.getItem(key) !== "0"; } catch { sec.open = true; }
  sec.ontoggle = () => { try { localStorage.setItem(key, sec.open ? "1" : "0"); } catch {} };
  const summary = el("summary");
  const head = el("header");
  const here = local.copies[v.repo];
  head.append(el("h2", null, v.name),
    here ? glyph("tag", "monitor-check", onPhone() ? "On this phone" : "On this computer", `${onPhone() ? "On this phone" : "On this computer"}: a copy of this vault is here`)
         : glyph("tag", "cloud", "Not downloaded", "Not downloaded: it stays on GitHub until you download it"),
    pill(Math.min(v.permission, 4), "worded"), el("span", "grow"));
  summary.append(head);
  sec.append(summary);
  const body = el("div", "vault-body");
  sec.append(body);
  if (!v.permission) { if (here) body.append(downloadRow(v)); body.append(askForVault(v, orgs)); return sec; }
  body.append(downloadRow(v));
  const a = v.access;
  if (!a) {
    // one repo, not split: what counts is the permission on the repo itself
    body.append(el("p", "sub", "This vault is one repo, so your access is the same everywhere in it."));
    return sec;
  }
  const owner = (a.people[user] || {}).grants === null;
  const docs = el("ul", "tree"), teams = el("div");
  const show = login => {
    const person = a.people[login] || { name: login, grants: {} };
    // only a member looking at their own view can ask for more
    const extra = (repo, rank) => !owner && login === user && rank < 2 ? requestControl(a, repo, rank) : null;
    editAccess = owner ? repo => accessDialog(a, repo) : null;   // pills are editable for owners, in every re-render
    docs.replaceChildren(tree(a.tree, person.grants, extra));
    editAccess = null;
    // teams are for members: putting an intern on one would invite them into the organisation
    teams.replaceChildren(owner && person.grants !== null && !person.outside && a.teams.length ? teamsList(a, login, person) : "");
  };
  const tools = el("div", "row view-as"), docsHead = el("h3", null, "Documents");
  if (owner) {   // owners may look through any member's eyes
    const pick = el("select");
    // me, then members, then interns and guests, each by name
    Object.keys(a.people).sort((x, y) => (x !== user) - (y !== user) || !!a.people[x].outside - !!a.people[y].outside || a.people[x].name.localeCompare(a.people[y].name))
      .forEach(l => pick.append(new Option(l === user ? "Me" : (a.people[l].name === l ? l : `${a.people[l].name} (${l})`) + (a.people[l].outside ? ", not a member" : ""), l)));
    pick.onchange = () => show(pick.value);
    if (viewAs in a.people) pick.value = viewAs;
    const label = el("label", "sub", "View as ");
    label.append(pick);
    docsHead.append(info("Click a permission to choose who can open that repo."));
    tools.append(label);
  }
  show(viewAs in a.people ? viewAs : user);
  body.append(docsHead, tools, docs, teams);
  return sec;
}

// mode: undefined for the first sign-in, "add" for another account, "owner" to add the permission owners' tools need
function signInView(error, mode) {
  const box = el("div", "empty");
  const TEXT = {
    add: ["Add another GitHub account", "The page that opens approves whichever account your browser is signed in to. Sign in to the other account there first, or use a private window. The new account becomes the active one; switch back from the badge."],
    owner: ["Unlock the owner tools", "Inviting people, changing roles and moving people between teams need GitHub's permission to manage the organisation. Approve it once with your owner account; members never need it."],
  }[mode] || ["Sign in with GitHub", "Your team access follows your GitHub account. Signing in has two steps in the browser: GitHub for the repos, then the same account for the machines."];
  box.append(el("h1", null, TEXT[0]));
  const code = el("p", "sub"), btn = el("button", null, mode === "owner" ? "Approve on GitHub" : "Sign in with GitHub");
  btn.dataset.primary = 1;
  btn.onclick = async () => {
    code.textContent = "";
    const stop = await listen("gh-code", e => {
      const copy = iconButton("copy", `Copy ${e.payload}`, "small ghost", true);
      copy.style.marginLeft = "8px";
      copy.onclick = () => navigator.clipboard.writeText(e.payload).then(() => toast(`Copied ${e.payload}`), () => toast(e.payload));
      const hint = el("span");
      code.replaceChildren("Enter this code on the GitHub page that just opened, then approve: ", el("strong", "cmd", e.payload), copy, hint);
      // copied for the person when the system allows it without a click
      navigator.clipboard.writeText(e.payload).then(() => hint.textContent = " It is already copied, so pasting works.", () => {});
    });
    // the same page with the code already in it, to scan: approved on the phone, nothing typed on this computer
    const stopPage = await listen("gh-page", async e => { code.append(el("div", "sub", onPhone() ? "" : "Or scan this with a phone and approve there:"), await qrOf(e.payload)); });
    let why = "";
    const stopLine = await listen("gh-line", e => { why = e.payload; });
    const ok = await working(btn, mode === "owner" ? "Waiting for GitHub" : "Step 1 of 2: waiting for GitHub", () => invoke("sign_in", { owner: mode === "owner" }));
    stop(); stopLine(); stopPage();
    if (ok) { labSignInNext = mode !== "owner"; termsNow = null; loadTeam(); } else code.textContent = why || "Sign-in was not finished. Try again.";
  };
  // the first sign-in: the strip says what is missing; adding an account or the owner tools keep their explanation
  if (mode) box.append(el("p", "lede", TEXT[1]));
  else setOpening(box, ["warn", "You are not signed in.", ["Nothing is connected yet: no vaults, no machines.", TEXT[1]],
    [{ icon: "github", text: "Not signed in", tone: "warn", tip: "You are not signed in: no vaults, no machines yet" }]]);
  box.append(btn, code);
  if (mode) { const back = el("button", "ghost", "Cancel"); back.style.marginLeft = "8px"; back.onclick = () => loadTeam(); btn.after(back); }
  if (error && !/not logged|auth login/i.test(error)) box.append(el("p", "sub", error));
  pickPrimary(box);
  return box;
}

// This computer's copy of a vault: download it, bring it up to date, open it in Obsidian.
let local = { copies: {}, obsidian: true };
// On a phone, a job that takes a while starts the app's foreground service first (WorkService.kt): under its
// notification Android lets the job go on with the app off the screen or the screen off. The service stops by
// itself when the job ends. Nothing on a computer.
let workFile = null;
async function kept(label, work) {
  const A = window.aiwalkFiles;
  if (A && A.work) {
    try { workFile = workFile || await invoke("work_file"); A.work(label, workFile); } catch {}
  }
  return work();
}

const stages = {};   // repo -> the stage box of a running download or update, kept across re-renders
listen("vault-progress", e => {
  const [repo, f, text] = e.payload;
  if (stages[repo]) stages[repo].set(f, text);
});

function downloadRow(v) {
  if (onPhone()) return phoneRow(v);
  const path = local.copies[v.repo];
  const msg = el("span", "sub");
  // a long git job: the button says what it is doing and a stage box under the text follows its steps
  const busy = (b, label, work) => async () => {
    msg.textContent = "";
    stages[v.repo] = stage(label);
    text.append(stages[v.repo]);
    try { toast(await working(b, label, work)); } catch (e) { msg.textContent = e; }
    delete stages[v.repo];
    await refreshLocal(); loadTeam();
  };
  // the vault gets its own folder inside the one picked
  const into = parent => parent.replace(/[\\/]+$/, "") + (parent.includes("\\") ? "\\" : "/") + v.repo.split("/").pop();
  const text = el("div", "text");
  const useCopy = path ? iconButton("folder-open", "Change folder", "small ghost", true) : el("button", "small ghost", "Use a copy I already have");
  useCopy.onclick = async () => {
    const p = await invoke("pick_folder", { title: `Pick the folder that holds your copy of ${v.name}` });
    if (!p) return;
    try { toast(await working(useCopy, "Checking that folder", () => invoke("vault_link", { repo: v.repo, path: p }))); await refreshLocal(); loadTeam(); return; }
    catch (e) { if (!/^No copy of/.test(String(e))) return msg.textContent = e; }
    // nothing there yet: the picked folder is where the vault should live, so offer a download into it
    const dest = into(p);
    const other = path ? ` The copy in ${path} stays where it is; delete it yourself once you no longer need it.` : "";
    if (await ask(`Download ${v.name} into ${p}?`, `There is no copy there yet. A new one goes to ${dest}.${other}`,
      [["cancel", "Cancel"], ["get", "Download here", true]]) !== "get") return;
    await busy(useCopy, "Downloading", () => invoke("vault_download", { repo: v.repo, dest }))();
  };
  if (path) {
    const update = iconButton("arrow-down-to-line", "Get latest"), open = iconButton("external-link", "Open in Obsidian", "small");
    open.dataset.primary = 1;
    update.onclick = busy(update, "Getting the latest", () => invoke("vault_update", { repo: v.repo, path }));
    open.disabled = !local.obsidian;
    open.onclick = () => invoke("vault_open", { path });
    const box = el("div", "place");
    text.append(el("div", "title", "On this computer"), el("div", "sub path", path), msg);
    if (stages[v.repo]) text.append(stages[v.repo]);
    const buttons = el("div", "buttons");
    buttons.append(useCopy, update, open);
    box.append(text, buttons);
    return box;
  }
  if (!v.permission) return el("span");
  const box = el("div");
  const where = el("span", "cmd");
  const sub = el("div", "sub");
  sub.append("Goes to ", where, ". Large files such as papers stay on GitHub until you open them.");
  (chosen[v.repo] ? Promise.resolve(chosen[v.repo]) : invoke("default_folder", { repo: v.repo })).then(p => where.textContent = p);

  const get = el("button", "small", "Download");
  get.onclick = busy(get, "Downloading", () => invoke("vault_download", { repo: v.repo, dest: chosen[v.repo] || null }));
  const change = iconButton("folder-open", "Change folder", "small ghost", true);
  change.onclick = async () => {
    const parent = await invoke("pick_folder", { title: `Where should ${v.name} go?` });
    if (!parent) return;
    chosen[v.repo] = into(parent);
    where.textContent = chosen[v.repo];
  };
  box.className = "place";
  text.append(el("div", "title", "Not on this computer yet"), sub, msg);
  if (stages[v.repo]) text.append(stages[v.repo]);
  const buttons = el("div", "buttons");
  buttons.append(change, useCopy, get);
  box.append(text, buttons);
  return box;
}
const chosen = {};

// "3 hours ago", as git writes a commit's age.
function ago(seconds) {
  const d = Math.max(0, Date.now() / 1000 - seconds);
  const [n, unit] = d < 90 ? [Math.round(d), "second"] : d < 5400 ? [Math.round(d / 60), "minute"] : d < 129600 ? [Math.round(d / 3600), "hour"]
    : d < 86400 * 45 ? [Math.round(d / 86400), "day"] : [Math.round(d / (86400 * 30)), "month"];
  return `${n} ${unit}${n === 1 ? "" : "s"} ago`;
}

// The commit message as git wants it: the line, a blank line, the details wrapped at 72 (the plugin's commitMessage).
function commitMessage(subject, body) {
  const sub = subject.trim(), b = body.trim();
  if (!b) return sub;
  const wrap = para => { const out = []; let line = "";
    for (const w of para.split(/\s+/)) { if (line && (line + " " + w).length > 72) { out.push(line); line = w; } else line = line ? `${line} ${w}` : w; }
    if (line) out.push(line); return out.join("\n"); };
  return `${sub}\n\n${b.split(/\n\s*\n/).map(wrap).join("\n\n")}`;
}

// A sheet: the dialog for a job with a long list in it. On a phone it is the whole screen, with a head that stays,
// one part that scrolls and the actions at the bottom where a thumb reaches; on a wide window it is a two-part
// window, as the vault plugin lays the same pages out on a computer. `box` is the content (its own parts decide what
// scrolls), `actions` the element that holds the job's own buttons at the bottom; closing is the mark in the corner.
function sheet(title, sub, box, actions) {
  const d = document.getElementById("dialog");
  const done = ask(title, sub, [["close", "Close", true]], box);
  d.className = "sheet";
  const foot = d.querySelector(":scope > .buttons"), close = foot.querySelector("button");
  const x = iconButton("x", "Close", "small ghost sheet-x", true);
  x.onclick = () => close.click();
  d.querySelector("h3").append(x);
  close.hidden = true;
  foot.prepend(actions);
  // nothing is typed into until the person chooses to: a field in focus as the sheet opens brings a phone's keyboard
  // up over half of it
  d.tabIndex = -1; d.focus();
  return done.finally(() => { d.className = ""; d.removeAttribute("tabindex"); });
}

// A file's name that breaks where a person would break it: after an underscore, a hyphen or a dot, not mid-word.
function breakable(name, cls) {
  const sp = el("span", cls);
  name.split(/(?<=[_\-.])/).forEach((part, i) => { if (i) sp.append(document.createElement("wbr")); sp.append(part); });
  return sp;
}

// Sync vault on a phone: the vault plugin's Sync vault page (ship.ts), with this app doing the git. First what the
// team pushed, to bring in; then this phone's changes, ticked file by file and uploaded as one commit described in
// one line. The same files are held back, the same two checks run before anything is uploaded (phonegit.rs).
// The line and the Upload button stay at the bottom of the screen, whatever the length of the list above them.
// Left to a computer: sorting the changes into several commits, drafting the line and mending links, which are
// Claude Code's work there.
async function syncDialog(v, path) {
  const box = el("div", "syncv"), who = el("div", "sync-who"), scroll = el("div", "sheet-scroll"), inbox = el("div", "sync-in"),
    head = el("div", "sync-head"), body = el("div", "sync-body"), out = el("pre", "sync-out"), compose = el("div", "sheet-actions sync-compose");
  who.append(icon("user-round"), `Signed in as ${lastTeam && lastTeam.user || "nobody"}`);
  out.hidden = true;
  scroll.append(inbox, head, body, out,
    el("p", "sub", "Sorting changes into several commits and drafting the line are Claude Code's work on a computer; a phone uploads one commit at a time."));
  box.append(who, scroll);
  const me = new Set([lastTeam && lastTeam.user, lastTeam && lastTeam.name].filter(Boolean));
  const listOf = (rows, most) => {
    const list = el("div", "sync-list");
    rows.slice(0, most).forEach(r => { const li = el("div", "sync-inrow"); li.append(el("span", "sub", `${me.has(r.who) ? "you" : r.who}, ${ago(r.when)}`), el("span", null, r.what)); li.title = r.hash; list.append(li); });
    if (rows.length > most) list.append(el("div", "sub", `and ${rows.length - most} more`));
    return list;
  };

  // ---------- in: what teammates pushed ----------
  async function incoming() {
    const top = el("div", "sync-inhead"), t = el("span", null, "Checking GitHub for teammates' changes");
    top.append(icon("cloud"), t);
    inbox.replaceChildren(top);
    let got;
    try { got = await invoke("vault_incoming", { path }); } catch (e) { t.textContent = `Could not reach GitHub: ${e}`; return; }
    const [rows, all] = got;
    if (!rows.length) {
      const now = new Date();
      t.textContent = `Nothing new from teammates. Up to date with GitHub, checked ${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;
      const again = el("button", "small ghost", "Check again");
      again.onclick = () => { incoming(); scan(); };
      top.append(again);
      if (all.length) {
        // "up to date" must not read as "nobody did anything": what arrived already is listed; a tick adds your own
        let mine = false; try { mine = localStorage.getItem("sync-mine") === "1"; } catch {}
        const recent = mine ? all : all.filter(r => !me.has(r.who));
        const line = el("div", "sync-recent"), lab = el("label"), tick = el("input");
        tick.type = "checkbox"; tick.checked = mine;
        tick.onchange = () => { try { localStorage.setItem("sync-mine", tick.checked ? "1" : "0"); } catch {} incoming(); };
        lab.append(tick, " Show mine too");
        line.append(el("span", null, `${mine ? "Everyone's work" : "Teammates' work"} from the last two days, already on this phone (${recent.length})`), lab);
        inbox.append(line, listOf(recent, 8));
      }
      return;
    }
    const n = `${rows.length} change${rows.length === 1 ? "" : "s"}`;
    t.textContent = `${n} from teammates not on this phone yet`;
    const get = el("button", "small", `Bring in ${n}`);
    get.onclick = async () => {
      out.hidden = true;
      stages[v.repo] = stage("Bringing them in"); inbox.append(stages[v.repo]);
      try { toast(await working(get, "Bringing them in", () => kept("Bringing in the team's changes", () => invoke("vault_update", { repo: v.repo, path })))); }
      catch (e) { out.textContent = String(e); out.hidden = false; }
      delete stages[v.repo];
      await incoming(); await scan();
    };
    inbox.append(listOf(rows, 12), get);
  }

  // ---------- out: what changed here ----------
  const LABEL = { changed: "changed", new: "new", deleted: "deleted", renamed: "renamed", conflict: "conflict" };
  const GROUPS = [["changed", "Changed"], ["new", "New, not in git yet"], ["empty", "Empty files"], ["held", "Held back"]];
  async function scan() {
    head.replaceChildren(el("span", "sync-section", "Your changes"));
    compose.replaceChildren();
    body.replaceChildren(el("p", "sub", "Looking at what changed on this phone"));
    let changes;
    try { changes = await invoke("vault_changes", { path }); } catch (e) { body.replaceChildren(el("p", "sub", `Could not read the changes: ${e}`)); return; }
    if (!changes.length) { body.replaceChildren(el("p", "sub", "Nothing to upload. Every change on this phone is already on GitHub.")); return; }
    // a large file is left for the person to tick on purpose
    let picked = new Set(changes.filter(c => c.group === "changed" && !c.big).map(c => c.path));
    const count = el("span", "sub"), all = el("button", "small ghost", "Select all"), none = el("button", "small ghost", "Select none"), what = el("div", "sync-what");
    // the title over its count, so the two selectors fit beside them on a phone
    what.append(el("span", "sync-section", "Your changes"), count);
    head.replaceChildren(what, all, none);
    const list = el("div", "sync-list"), boxes = new Map();
    GROUPS.forEach(([g, title]) => {
      const rows = changes.filter(c => c.group === g);
      if (!rows.length) return;
      const gh = el("div", "sync-group");
      gh.append(el("span", null, title), el("span", "sub", String(rows.length)));
      if (g === "empty") {
        // files made by accident (an Untitled.md never written in): to the vault's own trash, so a wrong press can be undone
        const del = el("button", "small ghost", "Move to trash");
        del.onclick = async () => {
          try { const k = await working(del, "Moving", () => invoke("vault_trash", { path, files: rows.map(r => r.path) })); toast(`Moved ${k} empty file${k === 1 ? "" : "s"} to the trash`); }
          catch (e) { toast(`Could not move them: ${e}`); }
          scan();
        };
        gh.append(del);
      }
      list.append(gh);
      rows.forEach(c => {
        const row = el("label", "sync-row" + (c.locked ? " locked" : "")), tick = el("input"), name = el("span", "sync-path");
        tick.type = "checkbox"; tick.checked = picked.has(c.path); tick.disabled = c.locked || g === "empty";
        tick.onchange = () => { tick.checked ? picked.add(c.path) : picked.delete(c.path); paint(); };
        boxes.set(c.path, tick);
        const at = c.path.lastIndexOf("/");
        name.append(breakable(c.path.slice(at + 1), "cmd"));
        // where it is and what happened to it, on one quiet line under the name: a column of its own took a third
        // of a phone's width and broke the names mid-word
        name.append(el("span", "sub", [at > 0 ? c.path.slice(0, at) : "", c.why || LABEL[c.code] || c.code].filter(Boolean).join(", ")));
        row.append(tick, name);
        // over 30 MB: git keeps every version of a file for good, so it is ticked on purpose or not at all
        if (c.big) { const big = el("span", "tag", `${Math.round(c.big)} MB`); big.dataset.tip = "A large file, left unticked: tick it if it belongs in git, which keeps every version for good."; row.append(big); }
        list.append(row);
      });
    });
    // everything that can be ticked; a login token stays locked whatever is pressed
    const pickable = changes.filter(c => !c.locked && c.group !== "empty").map(c => c.path);
    const setPicked = paths => { picked = new Set(paths); boxes.forEach((x, k) => { x.checked = picked.has(k); }); paint(); };
    all.onclick = () => setPicked(pickable);
    none.onclick = () => setPicked([]);
    const msg = el("textarea"), details = el("textarea"), more = el("button", "small ghost", "Add details"), one = el("button", "small", "Upload as one commit");
    msg.rows = 1; msg.spellcheck = false; msg.placeholder = "docs(L6): add the M3 roster (JGR-EL)";
    msg.setAttribute("aria-label", "The ticked files as one commit, described in one line");
    details.rows = 2; details.spellcheck = false; details.hidden = true; details.placeholder = "Details: what changed and why, for whoever reads the history later";
    details.setAttribute("aria-label", "Details");
    // the details are for the few commits that need them: one press away, so the line and the button stay in reach
    more.onclick = () => { details.hidden = false; more.hidden = true; details.focus(); };
    one.dataset.primary = 1;
    const reset = () => { one.classList.remove("armed"); one.textContent = picked.size === 1 ? "Upload 1 file" : `Upload ${picked.size} files`; };
    const paint = () => { count.textContent = `${picked.size} of ${changes.length} ticked`; one.disabled = !picked.size || !msg.value.trim(); if (!one.classList.contains("armed")) reset(); };
    // a box as tall as its text, so a long line is read whole before it is uploaded
    const grow = t => { t.style.height = "auto"; t.style.height = `${Math.min(t.scrollHeight + 2, 140)}px`; };
    msg.oninput = () => { one.classList.remove("armed"); paint(); grow(msg); };
    details.oninput = () => grow(details);
    one.onclick = async () => {
      // the line is what lands in the shared history: one explicit look at it before it does
      const line = msg.value.trim();
      if (!one.classList.contains("armed")) { one.classList.add("armed"); one.textContent = `Commit "${line.slice(0, 34)}${line.length > 34 ? "…" : ""}"?`; return; }
      out.hidden = true;
      const files = changes.filter(c => picked.has(c.path)).map(c => c.path);
      stages[v.repo] = stage("Uploading"); body.prepend(stages[v.repo]);
      try {
        toast(await working(one, "Uploading", () => kept("Uploading", () => invoke("vault_send", { repo: v.repo, path, message: commitMessage(line, details.value), files }))));
        delete stages[v.repo];
        await incoming(); await scan();
      } catch (e) {
        // nothing was uploaded and nothing here changed: the reason stays on the page, the ticks and the line too
        stages[v.repo].remove(); delete stages[v.repo];
        out.textContent = String(e); out.hidden = false; out.scrollIntoView({ block: "nearest" });
        one.classList.remove("armed"); paint();
      }
    };
    const actions = el("div", "sync-go");
    actions.append(more, one);
    compose.replaceChildren(msg, details, actions);
    body.replaceChildren(list);
    paint();
  }

  incoming(); scan();
  await sheet("Sync vault", "", box, compose);
}

// Get a file on a phone: the vault plugin's Papers page (papers.ts), with this app doing the fetching. The papers
// by shelf, in the plugin's two states (on GitHub and not downloaded, downloaded), each with its size and how many
// notes link to it, from the vault's own paper list; download one, all of a shelf, or the ones notes link to;
// remove one again. Below them, in a copy made small, the other files left on GitHub.
// The shelves are a strip to swipe on a phone and the plugin's rail down the left on a wide window; the two
// downloads that take many papers stay at the bottom of the screen.
// Resolves {files, everything} when the person asked for a download, else null.
function papersDialog(path, papers, [left, lazy]) {
  const box = el("div", "getfile"), status = el("p", "sub gf-status"), shelves = el("div", "shelves"), find = el("input"),
    body = el("div", "papers sheet-scroll"), acts = el("div", "sheet-actions");
  find.type = "search"; find.placeholder = "Search by author, year or title"; find.setAttribute("aria-label", "Search the papers");
  shelves.setAttribute("role", "group"); shelves.setAttribute("aria-label", "Shelves");
  const others = left.filter(f => !lazy.some(d => f.startsWith(d + "/")));
  const mb = bytes => (bytes / 1048576).toFixed(1);
  const pretty = f => f.split("/").pop().replace(/\.pdf$/i, "").replace(/_/g, " ");
  // a shelf is the folder a paper is in, under the papers' own folder: "Papers/05_Foundation_Methods/x.pdf"
  const shelfOf = pp => { const parts = pp.path.split("/"); return parts.length > 2 ? parts[1] : ""; };
  const shelfName = d => d.replace(/^\d+_/, "").replace(/_/g, " ");
  const names = [...new Set(papers.map(shelfOf).filter(Boolean))].sort();
  let shelf = "", job = null;
  const ask_ = (files, everything) => { job = { files, everything: !!everything }; document.getElementById("dialog").close("get"); };
  const group = (title, sub, n) => { const g = el("div", "sync-group"); g.append(el("span", null, title), el("span", "sub", String(n))); g.dataset.tip = sub; return g; };
  const meta = pp => `${mb(pp.bytes)} MB${pp.notes ? `, ${pp.notes} ${pp.notes === 1 ? "note" : "notes"}` : ""}`;
  // the shelves are drawn once: redrawn with every keystroke, the strip jumped back to its start under the finger
  const chips = [["", "All"], ...names.map(d => [d, shelfName(d)])].map(([d, label]) => {
    const c = el("button", "small ghost shelf"), n = d ? papers.filter(pp => shelfOf(pp) === d).length : papers.length;
    c.append(el("span", null, label), el("span", "sub", String(n)));
    c.onclick = () => { shelf = d; draw(); c.scrollIntoView({ inline: "nearest", block: "nearest" }); };
    return [d, c];
  });
  shelves.append(...chips.map(([, c]) => c));
  shelves.hidden = names.length < 2;
  box.classList.toggle("no-shelves", shelves.hidden);
  const draw = () => {
    const words = find.value.toLowerCase().split(/\s+/).filter(Boolean);
    const hit = papers.filter(pp => (!shelf || shelfOf(pp) === shelf) && words.every(w => pp.path.toLowerCase().includes(w)));
    const here = papers.filter(pp => pp.here);
    status.textContent = papers.length ? `${here.length} of ${papers.length} papers on the phone, ${mb(here.reduce((t, pp) => t + pp.bytes, 0))} MB` : "";
    chips.forEach(([d, c]) => c.setAttribute("aria-pressed", String(shelf === d)));
    const cloud = hit.filter(pp => !pp.here), have = hit.filter(pp => pp.here);
    body.replaceChildren();
    acts.replaceChildren();
    if (papers.length && !hit.length) body.append(el("p", "sub", "Nothing here."));
    if (cloud.length) {
      // the two downloads of many papers, of what is listed now (the shelf, the search): the larger one last, as the
      // confirming button is in every dialog
      const linked = cloud.filter(pp => pp.notes > 0);
      if (linked.length && linked.length < cloud.length) {
        const some = el("button", "small ghost", `Download the ${linked.length} linked from notes`);
        some.onclick = () => ask_(linked.map(pp => pp.path));
        acts.append(some);
      }
      const all = el("button", "small", cloud.length === 1 ? `Download it (${mb(cloud[0].bytes)} MB)` : `Download all ${cloud.length} (${mb(cloud.reduce((t, pp) => t + pp.bytes, 0))} MB)`);
      all.onclick = () => ask_(cloud.map(pp => pp.path));
      acts.append(all);
      body.append(group("On GitHub, not downloaded", "Listed for everyone; download the ones you need.", cloud.length));
      cloud.slice(0, 60).forEach(pp => {
        const row = el("button", "ghost small file");
        row.append(el("span", "name", pretty(pp.path)), el("span", "sub", `Get ${meta(pp)}`));
        row.onclick = () => ask_([pp.path]);
        body.append(row);
      });
      if (cloud.length > 60) body.append(el("p", "sub", `and ${cloud.length - 60} more: pick a shelf or search to narrow them.`));
    }
    if (have.length) {
      body.append(group("Downloaded", "On this phone and up to date with GitHub.", have.length));
      have.slice(0, 60).forEach(pp => {
        const row = el("div", "paper-here"), name = el("button", "ghost small file"), rm = el("button", "small ghost", "Remove");
        name.append(el("span", "name", pretty(pp.path)), el("span", "sub", `${meta(pp)}, opens in Obsidian`));
        name.onclick = () => { const A = window.aiwalkFiles; if (A && A.open) A.open(`obsidian://open?path=${encodeURIComponent(`${path}/${pp.path}`)}`); };
        rm.onclick = async () => {
          try { await working(rm, "Removing", () => invoke("vault_drop", { path, files: [pp.path] })); pp.here = false; toast(`${pretty(pp.path)} is off the phone; it stays on GitHub`); draw(); }
          catch (e) { toast(String(e)); }
        };
        row.append(name, rm);
        body.append(row);
      });
    }
    // a copy made small also leaves other large files on GitHub: slide decks, Word files, large figures
    const more = others.filter(f => words.every(w => f.toLowerCase().includes(w)));
    if (more.length && !shelf) {
      const g = group("Other files left on GitHub", "This copy was made with the notes and small files only.", more.length);
      const whole = el("button", "small ghost", more.length === 1 ? "Get it" : `Get all ${more.length}`);
      whole.onclick = () => ask_(more, !words.length);
      g.append(whole);
      body.append(g);
      more.slice(0, 40).forEach(f => {
        const row = el("button", "ghost small file");
        row.append(breakable(f.split("/").pop(), "name"), el("span", "sub", f.includes("/") ? f.slice(0, f.lastIndexOf("/")) : ""));
        row.onclick = () => ask_([f]);
        body.append(row);
      });
    }
    if (!papers.length && !others.length) body.append(el("p", "sub", lazy.length ? "The paper list is not on the phone yet: press Sync vault and bring in the team's changes, then open this again." : "Every file of this vault is on the phone."));
    body.scrollTop = 0;
  };
  find.oninput = draw; draw();
  box.append(status, find, shelves, body);
  return sheet("Get a file", "Papers stay on GitHub until you ask for them.", box, acts).then(() => job);
}

// The phone's copy: always Documents/aIwalk/<repo> in shared storage, the only kind of folder Obsidian for Android
// opens (phonegit.rs). No folder picker and no "use a copy" there; Android asks for "All files access" first.
function phoneRow(v) {
  const path = local.copies[v.repo];
  const box = el("div", "place"), text = el("div", "text"), msg = el("span", "sub"), buttons = el("div", "buttons");
  const run = (b, label, work) => async () => {
    msg.textContent = "";
    stages[v.repo] = stage(label);
    text.append(stages[v.repo]);
    try { toast(await working(b, label, () => kept(label, work))); } catch (e) { msg.textContent = e; }
    delete stages[v.repo];
    await refreshLocal(); loadTeam();
  };
  const folder = `Documents/aIwalk/${v.repo.split("/").pop()}`;
  if (path) {
    // the same page as the vault plugin's Sync vault on a computer: the team's changes in, the ticked ones out
    const sync = iconButton("refresh-cw", "Sync vault", "small");
    sync.dataset.primary = 1;
    sync.onclick = async () => { await syncDialog(v, path); await refreshLocal(); loadTeam(); };
    const title = el("div", "title", "On this phone");
    title.append(info(`In Obsidian, choose Open folder as vault and pick ${folder}. Papers are not on the phone until you get them with Get a file; what you send does not touch them.`));
    text.append(title, el("div", "sub path", path), msg);
    // papers (and, in a copy made small, files over 2 MB) are left on GitHub; any of them comes by itself, to its place
    const fetchOne = iconButton("folder-open", "Get a file", "small");
    fetchOne.onclick = async () => {
      msg.textContent = "";
      const got = await working(fetchOne, "Looking", () => Promise.all([invoke("vault_papers", { path }), invoke("vault_left", { path })])).catch(e => { msg.textContent = e; return null; });
      if (!got) return;
      const job = await papersDialog(path, got[0], got[1]);
      if (job) await run(fetchOne, job.files.length === 1 ? "Getting the file" : `Getting ${job.files.length} files`, () => invoke("vault_fetch", { repo: v.repo, path, files: job.files, everything: job.everything }))();
    };
    buttons.append(sync, fetchOne);
  } else if (!v.permission) {
    return el("span");
  } else if (!filesOk()) {
    const allow = el("button", "small", "Allow");
    allow.onclick = () => { if (window.aiwalkFiles) window.aiwalkFiles.ask(); else msg.textContent = "This phone did not offer the setting. Allow All files access for this app in Android's settings."; };
    text.append(el("div", "title", "Not on this phone yet"),
      el("div", "sub", `Android asks first: allow this app to keep files in ${folder}, so Obsidian can open the notes.`), msg);
    buttons.append(allow);
  } else {
    const get = el("button", "small", "Download");
    get.dataset.primary = 1;
    get.onclick = run(get, "Downloading", () => invoke("vault_download", { repo: v.repo, small: false }));
    // a phone short of room: the notes and the files up to 2 MB, the rest one at a time afterwards
    const less = el("button", "small ghost", "Notes and small files only");
    less.onclick = run(less, "Downloading", () => invoke("vault_download", { repo: v.repo, small: true }));
    const sub = el("div", "sub");
    sub.append("Goes to ", el("span", "cmd", folder), ". Download brings everything except the papers, which come one at a time with Get a file. On a phone short of room, take the notes and the files up to 2 MB only.");
    text.append(el("div", "title", "Not on this phone yet"), sub, msg);
    buttons.append(get, less);
  }
  if (stages[v.repo]) text.append(stages[v.repo]);
  box.append(text, buttons);
  return box;
}
// Android 11 and later let any app add files of its own in Documents, which is what the probe in vault_local
// tries; reading and changing what Obsidian wrote there needs "All files access", which only Android can say.
const filesOk = () => local.writable && (!window.aiwalkFiles || window.aiwalkFiles.allowed());
// back from Android's settings: read again whether the app may write there
document.addEventListener("visibilitychange", async () => {
  if (!onPhone() || document.hidden || !lastTeam || filesOk()) return;
  await refreshLocal();
  if (filesOk()) loadTeam();
});

// A link opened from Obsidian by the vault plugin, which cannot fetch by itself (the sign-in is this app's):
//   aiwalk://get?path=<path from the vault's top>[&path=...][&back=obsidian://...]
// The file is brought to its place and Obsidian is opened again on it. Only paths git records in a copy on this
// phone are taken (phonegit.rs fetch), and only an obsidian:// address is opened afterwards.
let linkBusy = false;
async function phoneLink(tries = 0) {
  const A = window.aiwalkFiles;
  if (!A || !A.link || linkBusy) return;   // only Android has this; which system it is may not be known yet at the first call
  const raw = A.link();
  if (!raw) return;
  if (!lastTeam || !local) { if (tries < 60) setTimeout(() => phoneLink(tries + 1), 700); return; }   // still signing in or reading
  A.linkDone();
  let u; try { u = new URL(raw); } catch { return; }
  const files = u.searchParams.getAll("path").filter(Boolean);
  if (u.protocol !== "aiwalk:" || u.host !== "get" || !files.length) return;
  await refreshLocal();   // the copies on this phone, read now: the page may not have got that far yet
  const copies = Object.entries(local.copies || {});
  if (!copies.length) return toast("The vault is not on this phone yet: download it on Team access first");
  linkBusy = true;
  let why = "";
  for (const [repo, path] of copies) {
    try {
      toast(`Getting ${files[0].split("/").pop()}`);
      toast(await kept(`Getting ${files[0].split("/").pop()}`, () => invoke("vault_fetch", { repo, path, files, everything: false })));
      const back = u.searchParams.get("back") || `obsidian://open?path=${encodeURIComponent(`${path}/${files[0]}`)}`;
      linkBusy = false;
      if (back.startsWith("obsidian://")) A.open(back);
      return;
    } catch (e) { why = e; }
  }
  linkBusy = false;
  toast(`Could not get it: ${why}`);
}
document.addEventListener("visibilitychange", () => { if (!document.hidden) phoneLink(); });
setTimeout(phoneLink, 0);   // opened by the link: after this file has finished loading

async function refreshLocal() {
  const s = lastTeam;
  if (s) local = await invoke("vault_local", { repos: s.vaults.map(v => v.repo) });
}

function obsidianNotice() {
  if (local.obsidian) return "";
  const b = el("button", "small", "Install Obsidian");
  b.onclick = async () => { try { toast(await working(b, "Installing Obsidian, a few minutes", () => invoke("obsidian_install"))); } catch (e) { toast(e); } await refreshLocal(); loadTeam(); };
  const box = el("div", "list");
  box.append(item("Obsidian is not installed", "The vaults are read and edited in Obsidian.", null, b));
  return box;
}

// git comes with the app on Windows only; where it is missing, sign-in waits for it, with the fix.
function missingTools(t) {
  const box = el("div", "empty");
  box.append(el("h1", null, "One more thing before signing in"),
    el("p", "lede", "This app downloads and uploads through git. This computer is missing it:"));
  const list = el("div", "list");
  if (!t.git) {
    if (t.os === "macos") {
      const b = el("button", "small", "Install git");
      b.onclick = async () => { b.disabled = true; try { await invoke("install_git"); toast("Follow the installer macOS opened, then come back"); } catch (e) { toast(e); b.disabled = false; } };
      list.append(item("git", "macOS installs it with its command line tools. It takes a few minutes.", null, b));
    } else {
      list.append(item("git", t.os === "linux" ? "Install it from a terminal: sudo apt install git (Ubuntu, Debian), then come back."
                                              : "It normally comes with this app. Reinstall the app.", null));
    }
  }
  const again = iconButton("refresh-cw", "Check again", "", true);
  again.onclick = () => loadTeam();
  box.append(list, again);
  pickPrimary(box);
  return box;
}

// Owners: the organisation's people, invitations and owner role.
async function peopleSection(org, user, teams, tree, hosts = []) {
  const sec = el("div", "section");
  const head = el("header");
  // inviting is an occasional act: its form stays folded away until this button opens it, right under the heading
  const inviteBtn = iconButton("user-plus", "Invite someone", "small");
  inviteBtn.setAttribute("aria-expanded", "false"); inviteBtn.dataset.primary = 1;
  const title = el("h2", null, "People");
  head.append(title, el("span", "grow"), inviteBtn);
  const lede = el("p", "sub", `Everyone in ${org} on GitHub.`);
  sec.append(head, lede);
  let p;
  try { p = await invoke("org_people", { org }); } catch (e) { inviteBtn.remove(); sec.append(el("p", "sub", `Could not read the organisation: ${e}`)); return sec; }
  internsNow = p.interns || [];
  // the Machines page keeps what it read when it was built: after an invitation its pickers must be rebuilt
  { const m = document.getElementById("machines"); if (m) m.dataset.key = ""; }
  sec.counts = { invited: p.invites.length, interns: p.interns.length };
  if (!p.can_edit) {
    // read-only: names, logins and roles, and whom to ask; GitHub shows invitations and interns to owners only
    inviteBtn.remove();
    const rows = el("div", "list");
    p.members.slice().sort((x, y) => (y.owner - x.owner) || x.name.localeCompare(y.name)).forEach(m =>
      rows.append(personRow(m.login, m.name, el("span", "sub", m.owner ? "Owner" : "Member"))));
    sec.append(rows);
    const owners = p.members.filter(m => m.owner);
    if (owners.length) {
      const note = el("p", "sub", "Owners make changes here. Ask ");
      owners.forEach((m, i) => { if (i) note.append(i === owners.length - 1 ? " or " : ", "); note.append(el("span", "tag", m.name)); });
      sec.append(note);
    }
    return sec;
  }
  // an owner's view: what the list is says the info mark
  lede.remove();
  title.append(info(`Everyone in ${org} on GitHub. Owners can open every repo and change everyone's access.`));
  const msg = el("p", "sub");
  const act = (fn, done, button, label) => async () => {
    msg.textContent = "";
    try { toast(await (button ? working(button, label, fn) : fn())); await loadTeam(); } catch (e) { msg.textContent = e; done && done(); }
  };

  const list = el("div", "list");
  p.members.sort((x, y) => (y.owner - x.owner) || x.name.localeCompare(y.name)).forEach(m => {
    const role = el("select");
    role.append(new Option("Member", "member"), new Option("Owner", "owner"));
    role.value = m.owner ? "owner" : "member";
    role.disabled = m.login === user;   // an owner does not demote themselves here
    role.onchange = async () => {
      const toOwner = role.value === "owner";
      if (await ask(toOwner ? `Make ${m.name} an owner?` : `Make ${m.name} a member?`,
          toOwner ? "Owners can open every repo, change everyone's access, invite and remove people." : "They keep only the access their teams and grants give them.",
          [["cancel", "Cancel"], ["ok", toOwner ? "Make owner" : "Make member", true]]) !== "ok") { role.value = m.owner ? "owner" : "member"; return; }
      act(() => invoke("set_role", { org, login: m.login, owner: toOwner }), () => role.value = m.owner ? "owner" : "member")();
    };
    const right = [role];
    // an owner whose key the keyring is sealed for can set up keys and give them access (sealed notes)
    { const k = el("span"); right.unshift(k); keyHolders().then(h => { if (h.has(m.login.toLowerCase())) k.replaceWith(keyGlyph(m.owner)); }); }
    if (m.login !== user) {
      const rm = iconButton("user-minus", `Remove ${m.login} from ${org}`, "small ghost row-act", true);
      rm.onclick = async () => {
        if (await ask(`Remove ${m.name} from ${org}?`, "Their teams and repo access end now. Copies already on their computer stay there.",
            [["cancel", "Cancel"], ["rm", "Remove", true]]) === "rm") act(() => invoke("remove_member", { org, login: m.login }), null, rm, "Removing")();
      };
      right.push(rm);
    }
    list.append(personRow(m.login, m.name, ...right));
  });
  // an invitation is a login without a profile yet: the login is the row's title
  p.invites.forEach(i => {
    const cancel = el("button", "small ghost", "Cancel invitation");
    cancel.onclick = () => act(() => invoke("cancel_invite", { org, id: i.id }), null, cancel, "Cancelling")();
    const r = kind(item(i.login, `Invited ${i.created}${i.owner ? " as owner" : ""}, not accepted yet`, null,
      glyph("tag", "hourglass", "Invited", "Invited: has not accepted yet"), cancel), "mail");
    r.querySelector(".title").classList.add("chip");
    list.append(r);
  });
  sec.append(list);

  // Machines let people in by email (Cloudflare Access): read with the Cloudflare token, then tied to a login by
  // this computer's record of who was added here, else by the intern's public GitHub email. Never guessed further.
  const byEmail = {};   // email -> [host]
  if (hosts.length && (await invoke("cf_state").catch(() => ({}))).connected)
    Object.entries(await invoke("machine_guests", { hosts }).catch(() => ({}))).forEach(([h, es]) => es.forEach(e => (byEmail[e] = byEmail[e] || []).push(h)));
  const loginOf = guestLogins(), lower = l => (l || "").toLowerCase();
  if (Object.keys(byEmail).length) await Promise.all(p.interns.map(async n => {
    const e = lower(await invoke("public_email", { login: n.login }).catch(() => null));
    if (e && byEmail[e] && !loginOf[e]) loginOf[e] = n.login;
  }));
  const emailsOf = login => Object.keys(byEmail).filter(e => lower(loginOf[e]) === lower(login));
  const byEmailOnly = Object.keys(byEmail).filter(e => !p.interns.some(n => lower(n.login) === lower(loginOf[e]))).sort();
  // the machines an email may reach, as chips with their own remove mark
  const machineLine = (emails, label) => whoLine(emails.flatMap(e => byEmail[e].map(h => ({ login: h, name: emails.length > 1 ? `${h}, as ${e}` : h, why: ["may connect to"],
    rm: { tip: `Remove ${e}'s access to ${h}`, run: async b => {
      try { toast(await working(b, "", () => invoke("machine_guest", { host: h, email: e, add: false }))); byEmail[e] = byEmail[e].filter(x => x !== h); b.closest(".chip").remove(); }
      catch (err) { msg.textContent = `Could not change ${h}: ${err}`; }
    } } }))), ["may connect to"], null, label);
  const dropAll = emails => Promise.all(emails.flatMap(e => byEmail[e].map(h => invoke("machine_guest", { host: h, email: e, add: false }))));

  // interns: outside the organisation, on single repos; one row per person, accepted and pending repos apart. A guest
  // is an intern whose one repo is the requests repo (to read and accept the terms): their machines are the point
  const isGuest = n => n.repos.every(r => r.repo === p.requests);
  const guests = p.interns.filter(isGuest).length;
  sec.counts = { invited: p.invites.length, interns: p.interns.length - guests, guests, byEmail: byEmailOnly.length };
  if (p.interns.length) {
    const ilist = el("div", "list");
    const levels = rs => rs.map(r => `${r.level} on ${r.repo}`).join(", ");
    p.interns.forEach(n => {
      const has = n.repos.filter(r => r.invite == null), invited = n.repos.filter(r => r.invite != null), mine = emailsOf(n.login), guest = isGuest(n);
      const sub = guest ? (invited.length ? "Invited, not accepted yet" : "Reads the terms; machines only")
        : [has.length && `Has ${levels(has)}`, invited.length && `Invited, not accepted yet: ${levels(invited)}`].filter(Boolean).join(". ");
      const rm = iconButton("user-minus", `Remove ${n.login} from every repo of ${org}${mine.length ? " and every machine" : ""}`, "small ghost row-act", true);
      rm.onclick = async () => {
        if (await ask(`Remove ${n.login} from every repo of ${org}?`, `This removes them from every repo of the organisation and cancels their pending repo invitations${mine.length ? ", and lets them in to no machine" : ""}. Copies already on their computer stay there.`,
            [["cancel", "Cancel"], ["rm", "Remove", true]]) === "rm")
          act(async () => { const t = await invoke("remove_intern", { org, login: n.login, invites: invited.map(r => [r.repo, r.invite]) }); await dropAll(mine); return t; }, null, rm, "Removing")();
      };
      const mark = guest ? glyph("tag", "server", "Guest", "Guest: outside the organisation, the terms and the machines an owner let them in to")
        : glyph("tag", "graduation-cap", "Intern", "Intern: outside the organisation, single repos only");
      const r = kind(item(n.login, sub || "No repos", null, mark, rm), "user-round");
      r.querySelector(".title").classList.add("chip");
      if (mine.length) r.querySelector(".text").append(machineLine(mine, `Machines ${n.login} may connect to`));
      ilist.append(r);
    });
    const h = el("h3", null, guests ? "Interns and guests" : "Interns");
    h.append(info(`Not in ${org}. Interns have single repos; guests only the terms, and the machines an owner let them in to by email.`));
    sec.append(h, ilist);
  }
  // addresses a machine lets in that belong to no intern or guest known here: shown so nothing let in is unseen
  if (byEmailOnly.length) {
    const elist = el("div", "list");
    byEmailOnly.forEach(e => {
      const rm = iconButton("user-minus", `Let ${e} in to no machine`, "small ghost row-act", true);
      rm.onclick = async () => {
        if (await ask(`Let ${e} in to no machine?`, `${byEmail[e].join(", ")} stop letting this address in, and its sign-in to the machines is ended.`,
            [["cancel", "Cancel"], ["rm", "Remove", true]]) !== "rm") return;
        try { await working(rm, "Removing", () => dropAll([e])); toast(`${e} can no longer connect to ${byEmail[e].join(", ")}`); r.remove(); }
        catch (err) { msg.textContent = String(err); }
      };
      const r = kind(item(e, null, null, rm), "mail");
      r.querySelector(".title").classList.add("chip");
      r.querySelector(".text").append(machineLine([e], `Machines ${e} may connect to`));
      elist.append(r);
    });
    const h = el("h3", null, "By email only");
    h.append(info("Machines let these addresses in, but no intern or guest here is known by them: added before guests had a GitHub invitation, or by another owner for someone whose GitHub email is private."));
    sec.append(h, elist);
  }

  // invite: a GitHub username, a role, and the layers they start in; everyone also gets the shared team
  const form = el("div", "invite");
  const who = el("input", "who"); who.placeholder = "Their GitHub username"; who.autocomplete = "off"; who.spellcheck = false;
  const nameRow = el("label", "field");
  nameRow.append(el("span", "label", "Username"), who);
  form.append(nameRow);

  let role = "member";
  const seg = el("div", "segmented"); seg.setAttribute("role", "radiogroup"); seg.setAttribute("aria-label", "Role");
  const roleBtn = (label, r) => {
    const b = el("button", null, label); b.type = "button"; b.setAttribute("role", "radio");
    b.onclick = () => { role = r; paint(); };
    return b;
  };
  const memberBtn = roleBtn("Member", "member"), ownerBtn = roleBtn("Owner", "owner"), internBtn = roleBtn("Intern (not in the organisation)", "intern");
  seg.append(memberBtn, ownerBtn, internBtn);
  const roleRow = el("div", "field");
  roleRow.append(el("span", "label", "Role"), seg);
  form.append(roleRow);

  // the layer a team opens, by the name people know (L1 Sensing), from the access tree
  const names = {};
  const walk = n => { if (n.repo) names[n.repo] = n.title; n.children.forEach(walk); };
  if (tree) walk(tree);
  const shared = teams.find(t => t.slug === "members");
  const tiles = el("div", "tiles"), chosenTeams = new Set();
  teams.filter(t => t !== shared).forEach(t => {
    const repos = t.repos.map(([r]) => r);
    const title = repos.map(r => names[r]).find(Boolean) || t.slug;
    const tile = el("button", "tile"); tile.type = "button"; tile.setAttribute("aria-pressed", "false");
    tile.append(el("span", "tile-title", title), el("span", "tile-sub", repos.join(", ")));
    tile.onclick = () => { chosenTeams.has(t.slug) ? chosenTeams.delete(t.slug) : chosenTeams.add(t.slug); paint(); };
    tile.dataset.slug = t.slug;
    tiles.append(tile);
  });
  const startsRow = el("div", "field top");
  const ownerNote = el("p", "sub");
  startsRow.append(el("span", "label", "Starts in"), tiles);
  form.append(startsRow, ownerNote);

  const send = el("button", null, "Send invitation"); send.dataset.primary = 1;
  const foot = el("div", "foot"); foot.append(send);
  form.append(foot);

  function paint() {
    [[memberBtn, "member"], [ownerBtn, "owner"], [internBtn, "intern"]].forEach(([b, r]) => b.setAttribute("aria-checked", String(role === r)));
    const noTeams = role !== "member";
    startsRow.hidden = noTeams;   // greyed boxes read as something broken; an owner or an intern has none to tick
    tiles.querySelectorAll(".tile").forEach(tile => {
      tile.disabled = noTeams;
      tile.setAttribute("aria-pressed", String(!noTeams && chosenTeams.has(tile.dataset.slug)));
    });
    ownerNote.textContent = role === "owner" ? "Owners open every repo, so they need no layers."
      : role === "intern" ? "Interns get read access to the app, the access requests, the shared notes and the papers, as repo invitations. Raise single repos for them in the access tree afterwards."
      : shared ? "Everyone also gets the shared notes and papers, and can ask the owners for more." : "";
  }
  paint();

  send.onclick = async () => {
    if (!who.value.trim()) return who.focus();
    if (role === "intern") return act(() => invoke("invite_intern", { org, login: who.value }), null, send, "Inviting")();
    const picked = role === "owner" ? [] : [...chosenTeams, ...(shared ? [shared.slug] : [])];
    await act(() => invoke("invite", { org, login: who.value, owner: role === "owner", teams: picked }), null, send, "Inviting")();
  };
  // the drawer: closed it takes no room and no focus; open it grows out under the heading and the name field is ready
  const drawer = el("div", "drawer"), inner = el("div", "drawer-in");
  inner.append(form);
  inner.inert = true;
  drawer.append(inner);
  const setOpen = open => {
    drawer.classList.toggle("open", open);
    inner.inert = !open;
    inviteBtn.setAttribute("aria-expanded", String(open));
    inviteBtn.replaceChildren(icon(open ? "x" : "user-plus"), open ? "Close" : "Invite someone");
    inviteBtn.classList.toggle("ghost", open);
    // open, sending the invitation is the page's action, not the Close that took Invite someone's place
    if (open) delete inviteBtn.dataset.primary; else inviteBtn.dataset.primary = 1;
    pickPrimary(sec.closest(".page"));
    if (open) who.focus();
  };
  inviteBtn.onclick = () => setOpen(!drawer.classList.contains("open"));
  form.addEventListener("keydown", e => { if (e.key === "Escape") { setOpen(false); inviteBtn.focus(); } });
  head.after(drawer);   // right under the heading
  sec.append(msg);
  return sec;
}

// Who may merge pull requests on each code repo (the repos the machines carry). The vault plugin offers Merge at
// maintain or admin: org owners, core, and merge-<repo>, the people an owner added here. Listing a repo's people
// needs write there; anyone else sees only their own level.
function prSection(org, user, machines) {
  const sec = el("div", "section pr");
  const head = el("header");
  const title = el("h2");
  title.append(icon("git-pull-request"), "Code repos",
    info("Who can merge, push and read on each code repo. On GitHub's Free plan anyone with write can still merge on the website. Until the Team plan adds rulesets, merge rights hold by convention: a pre-push hook and this list."));
  head.append(title);
  sec.append(head);
  const list = el("div", "list");
  sec.append(list);
  const owner = (org.people[user] || {}).grants === null;
  const repos = [...new Set(machines.map(m => m.repo).filter(Boolean))];
  // the vault's own repos are the documents, shown in the tree above: everything else in the organisation is code
  const docs = [];
  const walk = t => { if (t.repo) docs.push(t.repo); (t.children || []).forEach(walk); };
  ((lastTeam && lastTeam.vaults) || []).forEach(v => { docs.push(v.repo.split("/").pop()); if (v.access && v.access.tree) walk(v.access.tree); });
  const name = l => (org.people[l] || {}).name || l;
  const MINE = { 4: "You can merge", 3: "You can merge", 2: "You can open pull requests", 1: "You can read", 0: "No access" };
  const read = () => invoke("pr_permissions", { org: org.org, repos, docs }).then(paint, e => list.replaceChildren(el("p", "sub", `Could not read: ${e}`)));
  const paint = rows => {
    list.replaceChildren();
    if (!rows.length) list.append(el("p", "sub", "None of the code repos are open to you."));
    rows.forEach(r => {
      const head = item(r.repo, MINE[r.mine]);
      if (owner && r.listed) {
        // everyone's level on this repo, people outside the organisation included, in one place
        const edit = iconButton("pencil", "Change access", "small ghost");
        edit.onclick = async () => { if (await accessDialog(org, r.repo, r)) read(); };
        head.append(edit);
      }
      list.append(head);
      if (!r.listed) return;
      // one line of people: who can merge, then who opens pull requests; the extras an owner added can be removed
      const box = el("div", "specs"), people = [], seen = new Map();
      [["can merge", r.merge], ["opens pull requests", r.write], ["can read", r.read || []]].forEach(([g, logins]) => logins.forEach(l => {
        if (seen.has(l)) return seen.get(l).why.push(g);
        const rm = owner && r.extra.includes(l) ? { tip: `Remove ${l}'s merge right on ${r.repo}`, run: b => change(r.repo, l, false, b) } : null;
        const p = { login: l, name: name(l), why: [g], rm };
        seen.set(l, p); people.push(p);
      }));
      box.append(whoLine(people, ["can merge", "opens pull requests", "can read"], null, `Who can open ${r.repo}`));
      list.append(box);
    });
  };
  async function change(repo, login, add, ctl) {
    try { toast(await working(ctl, add ? "Adding" : "Removing", () => invoke("merge_right", { org: org.org, repo, login, add }))); }
    catch (e) { toast(`Could not change ${repo}: ${e}`); }
    read();
  }
  list.append(el("p", "sub", "Reading the code repos"));
  read();
  return sec;
}

// A phone has no rail with the version at its foot (the rail is the bar of tabs there), so the version went
// unseen and so did a newer release. It sits under every page instead. The app cannot replace itself on a phone:
// the button opens the release's .apk in the browser, and Android installs it over this one.
let versionShown = false;
async function phoneVersion() {
  if (versionShown || !onPhone()) return;
  versionShown = true;
  const ver = document.getElementById("ver");
  document.querySelector("main").append(ver);
  const u = await invoke("update_state").catch(() => null);
  if (!u) return;
  // the rail's copyright line is not on a phone's bar of tabs: it sits under the version, last
  const legal = el("button", "small ghost", "© 2026 aIwalk Co., Ltd."); legal.onclick = showLegal;
  const foot = el("div"); foot.append(legal);
  ver.replaceChildren(`Version ${u.current}`, foot);
  if (!u.newer) return;
  const b = el("button", "small", `Get ${u.latest}`);
  b.onclick = () => invoke("open_release", { tag: u.latest }).catch(e => toast(String(e)));
  foot.before(`. ${u.latest} is out. `, b, el("div", "sub", "The browser downloads it; open the download and Android installs it over this one. Nothing on the phone is lost."));
}

let lastTeam = null;
async function loadTeam(viewAs) {
  phoneVersion();
  const page = teamPage();
  // first load fills the page with the steps; later reloads keep the page and show the top line only
  const first = !page.querySelector(".badge");
  const progress = stage("Reading your access from GitHub");
  if (first) page.replaceChildren(el("h1", null, "Team access"), progress);
  if (!onPhone()) {
    const t = await invoke("tools");
    if (!t.git) return page.replaceChildren(missingTools(t));
  }
  // the team's terms come first, once per version: two quick questions to GitHub, before the long read of access
  if (!termsOk() || !termsNow) { progress.set(null, "Reading the team's terms"); termsNow = await invoke("terms_state"); }
  if (termsNow && termsNow.pending) return page.replaceChildren(invitationView(termsNow));
  if (!termsOk()) return page.replaceChildren(termsView(termsNow, termsNow.org, true));
  const stop = await listen("team-stage", e => { const [i, n, text] = e.payload; progress.set(i / n, text); });
  const s = lastTeam = await invoke("team_access").finally(stop);
  // a sign-in is kept on this device and GitHub did not answer: not a reason to sign in again
  if (!s.user && s.accounts && s.accounts.length) {
    const box = el("div", "empty"), again = el("button", null, "Try again");
    again.dataset.primary = 1;
    again.onclick = () => loadTeam();
    box.append(el("h1", null, "Could not reach GitHub"),
      el("p", "sub", `You are still signed in as ${s.accounts.find(a => a.active)?.login || s.accounts[0].login}. ${s.error || ""}`), again);
    return page.replaceChildren(box);
  }
  if (!s.user) return page.replaceChildren(signInView(s.error));
  await refreshLocal();
  const owner = s.vaults.some(v => v.access && (v.access.people[s.user] || {}).grants === null);
  teamTodo.clear();
  const parts = [el("h1", null, "Team access"), badge(s), obsidianNotice()];
  // a Mac running the app from Downloads or the disk image: macOS runs it out of a temporary folder, and anything
  // told where the app is (git, ssh, the vault plugin) cannot find it once it quits
  if (await invoke("misplaced").catch(() => false)) {
    const w = el("p", "warn"); w.append(icon("circle-alert"), "Move aIwalk Harness Portal into the Applications folder and open it from there. Opened from Downloads or from the disk image, macOS runs it from a temporary place, and git and the vault plugin cannot find it again once it closes.");
    parts.splice(1, 0, w);
  }
  const org = (s.vaults.find(v => v.access) || {}).access;
  // owners get a page of their own for the organisation; its entry in the sidebar carries the count of open requests
  const peopleNav = document.querySelector('nav [data-page="people"]');
  peopleNav.hidden = !org;   // everyone in the organisation sees People; only owners get the count of open requests
  navLabel(peopleNav, "People", owner && org && org.requests.length ? String(org.requests.length) : null);
  // a guest: no documents to show, the machines are on their own page
  if (guestOnly(s)) {
    document.querySelectorAll("nav .linux").forEach(b => b.remove());   // the phone and VM pages are the team's tools, not a guest's
    const toMachines = el("button", null, "Go to Machines"); toMachines.onclick = () => go("machines");
    page.replaceChildren(el("h1", null, "Team access"), badge(s),
      el("div", "list").appendChild(kind(item("Machines shared with you", "This account reaches none of the team's documents. The machines an owner let you in to are on the Machines page.", null, toMachines), "server")).parentNode);
    paintTeamOpening(); pickPrimary(page);
    if (current === "people") loadPeople();
    return;
  }
  // an owner signed in without the permission to manage the organisation: the tools below would be refused
  if (owner && org && !(s.scopes || []).includes("admin:org")) {
    const b = el("button", "small", "Unlock");
    b.onclick = () => page.replaceChildren(signInView(null, "owner"));
    parts.push(item("Owner tools are locked", "Inviting people and changing access need one more approval on GitHub.", null, b));
    teamTodo.add("Owner tools");
  }
  // a member sees their own merge rights here; an owner sets everyone's on the People page
  if (org && !owner) parts.push(prSection(org, s.user, s.vaults.flatMap(v => (v.access && v.access.machines) || [])));
  const orgs = new Set(s.vaults.filter(v => v.access).map(v => v.access.org));
  s.vaults.forEach(v => parts.push(vaultSection(v, s.user, viewAs, orgs)));
  page.replaceChildren(...parts);
  paintTeamOpening();
  pickPrimary(page);
  if (current === "people") loadPeople();   // a change made there reloads access through here
}

// Invited to the team's requests repo (an intern or a guest) and not accepted yet: the terms live there, so nothing
// can be read until the invitation is accepted on GitHub.
function invitationView(t) {
  const box = el("div", "empty");
  box.append(el("h1", null, "Before you start"));
  setOpening(box, ["warn", "Accept the invitation GitHub sent you, then come back.", [`The team's terms are in ${t.org}'s requests repo, which opens to you once you accept.`],
    [{ icon: "mail", text: "Accept the GitHub invitation, then come back", tone: "warn", tip: "Accept the invitation GitHub sent you, then come back" }]]);
  const link = el("p", "sub"), copy = iconButton("copy", "Copy the invitation's address", "small ghost", true);
  copy.style.marginLeft = "8px";
  copy.onclick = () => navigator.clipboard.writeText(t.pending).then(() => toast("Copied the address"), () => toast(t.pending));
  link.append("GitHub also emailed it. It is at ", el("strong", "cmd", t.pending), copy);
  const again = el("button", null, "I accepted it");
  again.onclick = () => { termsNow = null; loadTeam(); };
  box.append(link, again);
  pickPrimary(box);
  return box;
}

// What still needs doing on Team access, set by the identity block's lines as they learn it: Machines (step 2 of the
// sign-in), Claude Code (installed, not signed in), Owner tools (locked).
const teamTodo = new Set();
function todo(what, on) {
  if (teamTodo.has(what) !== on) { teamTodo[on ? "add" : "delete"](what); paintTeamOpening(); }
  pickPrimary(teamPage());
}
// Team access opens with who is signed in, how many vaults are here and how many machines are within reach.
function paintTeamOpening() {
  const page = teamPage(), s = lastTeam;
  if (!s || !s.user || !page.querySelector(".badge")) return;
  const left = ["Machines", "Claude Code", "Owner tools"].filter(t => teamTodo.has(t));
  if (guestOnly(s)) {
    const kept = keptMachines(s.user).length;
    const items = [{ icon: "check", chips: [s.user], tip: `Signed in as ${s.user}, as a guest` },
      { icon: "lock", num: 0, unit: "documents", tone: "calm", tip: "This account reaches none of the team's documents" },
      { icon: "server", num: kept, unit: kept === 1 ? "machine" : "machines", tip: `${plural(kept, "machine")} added on the Machines page` }];
    const detail = [`Signed in as ${s.user}, as a guest: none of the team's documents, ${plural(kept, "machine")} on the Machines page.`];
    return setOpening(page, left.length
      ? ["warn", "Signed in as a guest, with something still to do.", [...detail, ` Still to do: ${left.join(", ")}.`], [...items, { icon: "circle-alert", text: `To do: ${left.join(", ")}`, tone: "warn", tip: `Still to do: ${left.join(", ")}` }]]
      : ["ok", "Signed in as a guest.", detail, items]);
  }
  const org = (s.vaults.find(v => v.access) || {}).access, machines = s.vaults.flatMap(v => (v.access && v.access.machines) || []);
  const reach = [...new Set(machines.filter(m => m.tunnel).map(m => m.host))].filter(h => !ruledOut(org, h, machines, s.user));
  const here = s.vaults.filter(v => local.copies[v.repo]).length;
  // for someone let in machine by machine, which machines are theirs is Cloudflare's to say, not the vault's: the
  // count would be every machine there is, so it is left out and the Machines page says it
  const byEmail = outsider(org, s.user);
  const detail = [`Signed in as ${s.user}. ${plural(here, "vault")} on this computer` + (byEmail ? ". The Machines page shows which machines let you in." : `, ${plural(reach.length, "machine")} within reach.`)];
  const items = [{ icon: "check", chips: [s.user], tip: `Signed in as ${s.user}` },
    { icon: "monitor-check", num: here, unit: here === 1 ? "vault here" : "vaults here", tip: `${plural(here, "vault")} on this computer` },
    ...(byEmail ? [] : [{ icon: "server", num: reach.length, unit: "in reach", tip: `${plural(reach.length, "machine")} within reach` }])];
  setOpening(page, left.length
    ? ["warn", "Almost everything is connected.", [...detail, ` Still to do: ${left.join(", ")}.`],
       [...items, { icon: "circle-alert", text: `To do: ${left.join(", ")}`, tone: "warn", tip: `Still to do: ${left.join(", ")}` }]]
    : ["ok", "Everything is connected.", detail, items]);
}

// People, the owners' page: requests waiting, everyone in the organisation with what they reach, and who may merge.
// It draws from Team access's last read, so every change made here reloads that and comes back.
async function loadPeople() {
  const page = document.getElementById("people");
  const title = el("h1", null, "People");
  if (!lastTeam) {
    page.replaceChildren(title, stage("Reading your access from GitHub"));
    await loadTeam();
    if (lastTeam) return;   // loadTeam drew this page on its way out
  }
  const s = lastTeam, org = s && s.user ? (s.vaults.find(v => v.access) || {}).access : null;
  const toTeam = el("button", null, "Go to Team access"); toTeam.onclick = () => go("team");
  if (!org) return page.replaceChildren(title, el("p", "sub", "Sign in on Team access first."), toTeam);
  if ((org.people[s.user] || {}).grants !== null) {
    // a member: the same page without edits; the requests listed are their own (the backend sends no one else's)
    const mine = org.requests.length ? (() => {
      const sec = el("div", "section"), list = el("div", "list");
      const h = el("header"); h.append(el("h2", null, "Your requests"));
      sec.append(h, list);
      org.requests.forEach(r => list.append(item(`${r.level} on ${r.repo}`, "Waiting for an owner")));
      return sec;
    })() : el("p", "quiet", "You have no open access requests.");
    const first = !page.querySelector(".section");
    if (first) page.replaceChildren(title, stage("Reading the organisation's people"));
    const members = await peopleSection(org.org, s.user, [], null);
    if (current !== "people") return;
    page.replaceChildren(title, el("p", "lede", "Everyone in the organisation and what you can ask for."), mine, members,
      prSection(org, s.user, s.vaults.flatMap(v => (v.access && v.access.machines) || [])));
    return pickPrimary(page);
  }
  const parts = [title];
  if (!(s.scopes || []).includes("admin:org")) {
    toTeam.className = "small"; toTeam.textContent = "Unlock on Team access";
    parts.push(item("Owner tools are locked", "Inviting people and changing access need one more approval on GitHub.", null, toTeam));
  }
  const first = !page.querySelector(".section");
  if (first) page.replaceChildren(...parts, stage("Reading the organisation's people"));
  const people = await peopleSection(org.org, s.user, org.teams.filter(layerTeam), org.tree,
    [...new Set(s.vaults.flatMap(v => (v.access && v.access.machines) || []).filter(m => m.tunnel).map(m => m.host))]);
  parts.push(requestsSection(org), people, await keysSection(teamPeople(s), s.vaults), prSection(org, s.user, s.vaults.flatMap(v => (v.access && v.access.machines) || [])));
  if (current !== "people") return;
  page.replaceChildren(...parts);
  // the page opens with how many people, how many wait for you, and the invitations and interns
  const all = Object.keys(org.people).length, waiting = org.requests.length, { invited = 0, interns = 0, guests = 0, byEmail = 0 } = people.counts || {};
  const items = [{ icon: "users-round", num: all, unit: all === 1 ? "person" : "people", tip: plural(all, "person", "people") },
    waiting ? { icon: "inbox", num: waiting, text: "waiting", tone: "act", tip: `${waiting} waiting for you to approve or decline` }
      : { icon: "inbox", num: 0, unit: "waiting", tone: "calm", tip: "Nobody waiting for you" }];
  if (invited) items.push({ icon: "mail", num: invited, unit: "invited", tone: "calm", tip: `${plural(invited, "invitation")} not accepted yet` });
  if (interns) items.push({ icon: "graduation-cap", num: interns, unit: interns === 1 ? "intern" : "interns", tone: "calm", tip: `${plural(interns, "intern")} outside ${org.org}` });
  const allGuests = guests + byEmail, guestTip = `${plural(allGuests, "guest")} on the machines${byEmail ? `, ${byEmail} known by email only` : ""}`;
  if (allGuests) items.push({ icon: "server", num: allGuests, unit: allGuests === 1 ? "guest" : "guests", tone: "calm", tip: guestTip });
  const detail = [[invited, `${plural(invited, "invitation")} not accepted yet.`], [interns, `${plural(interns, "intern")} outside ${org.org}.`], [allGuests, `${guestTip}.`]]
    .filter(([k]) => k).map(([, t]) => t).join(" ");
  setOpening(page, ["ok", `${plural(all, "person", "people")}, ${waiting ? `${waiting} waiting for you` : "nobody waiting"}.`, detail ? [detail] : [], items]);
  pickPrimary(page);
}

// Machines, its own page on every OS: which lab machines this computer can reach, their load, and their desktops.
// The list comes from the vaults' rules, read with the team's access, so it reuses Team access's last read.
async function loadMachines() {
  const page = document.getElementById("machines");
  let s = lastTeam;
  if (!s) {
    const progress = stage("Reading your access from GitHub");
    page.replaceChildren(el("h1", null, "Machines"), progress);
    const stop = await listen("team-stage", e => { const [i, n, text] = e.payload; progress.set(i / n, text); });
    s = lastTeam = await invoke("team_access").finally(stop);
  }
  if (!termsOk()) {
    const b = el("button", null, "Go to Team access"); b.onclick = () => go("team");
    return page.replaceChildren(el("h1", null, "Machines"), el("p", "sub", "Read and accept the team's terms on Team access first."), b);
  }
  const head = [el("h1", null, "Machines"),
    el("p", "lede", "The team's machines, reached only through Cloudflare after you sign in with GitHub. Click a machine for its hardware and desktops.")];
  if (!s.user) {
    const b = el("button", null, "Go to Team access");
    b.onclick = () => go("team");
    return page.replaceChildren(...head, el("p", "sub", "Sign in on Team access first: the machines follow your GitHub account."), b);
  }
  if (s.guest) return guestMachinesPage(page, s);
  const machines = s.vaults.flatMap(v => (v.access && v.access.machines) || []);
  const org = (s.vaults.find(v => v.access) || {}).access;
  // an owner's app keeps the list of names a guest's app asks about; once per run, and quietly: it is housekeeping
  if (!publishedMachines && org && (org.people[s.user] || {}).grants === null) {
    publishedMachines = true;
    invoke("publish_machines", { names: [...new Set(machines.filter(m => m.tunnel && !m.via).map(m => m.host))] }).catch(() => {});
  }
  // coming back to the page keeps it as it was (its numbers refresh on their own); rebuild only when what it
  // shows changed: another account, other machines or other teams
  const key = JSON.stringify([s.user, machines, org && org.teams]);
  if (page.dataset.key === key && page.querySelector(".section")) return;
  page.dataset.key = key;
  const owner = org && (org.people[s.user] || {}).grants === null;
  // with machines listed, the opening strip says how they are and the lede is behind the section's info mark
  page.replaceChildren(...(machines.length ? [head[0]] : head), machines.length ? machinesSection(machines, org, s.user) : el("p", "sub", "No machines are listed for your team yet."),
    ...(owner ? [cloudflareSection()] : []));
  pickPrimary(page);
}

// A guest's Machines page: the machines they added by name, then the field to add one. Members never get it: their
// machines come from the vault's rules.
let publishedMachines = false, askedMine = "";
function guestMachinesPage(page, s) {
  // the machines that let this person in are found for them (once per run and per account); typing a name stays
  // as the way in when the list is not there
  if (askedMine !== s.user) {
    askedMine = s.user;
    invoke("my_machines").then(found => {
      const have = keptMachines(s.user), add = found.filter(([h]) => !have.some(([k]) => k === h));
      if (!found.length) askedMine = "";   // nothing yet (not signed in to Cloudflare, or let in nowhere): ask again later
      if (!add.length) return;
      keepMachines(s.user, [...have, ...add]);
      toast(`${add.map(([h]) => h).join(", ")} added: an owner let you in`);
      page.dataset.key = ""; loadMachines(); if (lastTeam) paintTeamOpening();
    }).catch(() => {});
  }
  const kept = keptMachines(s.user);
  const key = JSON.stringify(["guest", s.user, kept]);
  if (page.dataset.key === key && page.querySelector(".guest-add")) return;
  page.dataset.key = key;
  const redraw = () => { page.dataset.key = ""; loadMachines(); if (lastTeam) paintTeamOpening(); };
  const remove = host => { keepMachines(s.user, keptMachines(s.user).filter(([h]) => h !== host)); toast(`${host} is no longer listed here`); redraw(); };
  page.replaceChildren(el("h1", null, "Machines"),
    ...(kept.length ? [machinesSection(kept.map(guestMachine), null, s.user, { remove })]
      : [el("p", "lede", "Add the machines an owner let you in to, by the name they gave you.")]),
    addMachine(s, redraw), el("p", "quiet", "You are a guest on these machines. What you find on them belongs to the team."));
  pickPrimary(page);
}

// A guest adds a machine by name: the backend checks that the team's Cloudflare Access guards ssh-<name>, then the
// name and its tunnel are kept for this account.
function addMachine(s, done) {
  const sec = el("div", "section guest-add"), head = el("header"), h = el("h2", null, "Add a machine");
  h.append(info("An owner lets your GitHub account in to a machine and tells you its name. The app checks the name with the team's Cloudflare and keeps it on this computer, for this GitHub account."));
  head.append(h); sec.append(head);
  const input = el("input"); input.placeholder = "Machine name"; input.autocomplete = "off"; input.spellcheck = false;
  input.setAttribute("aria-label", "The machine's name, as the owner gave it");
  const add = el("button", "small", "Add"), msg = el("p", "sub");
  const go = async () => {
    msg.textContent = "";
    const name = input.value.trim();
    if (!name) return input.focus();
    if (keptMachines(s.user).some(([h]) => h === name)) { msg.textContent = `${name} is already listed here.`; return; }
    try {
      const tunnel = await working(add, "Checking", () => invoke("find_machine", { name }));
      keepMachines(s.user, [...keptMachines(s.user), [name, tunnel]]);
      toast(`${name} added`); done();
    } catch (e) { msg.textContent = String(e); }
  };
  add.onclick = go;
  input.onkeydown = e => { if (e.key === "Enter") go(); };
  const list = el("div", "list");
  list.append(kind(item("Its name, as the owner gave it", null, null, input, add), "plus"));
  sec.append(list, msg);
  return sec;
}

// Owners: the Cloudflare API token that lets this app add machines, sign SSH certificates and end people's
// sign-ins. Pasted once and kept in the system keyring; it is never shown again and never written to a file.
function cloudflareSection() {
  const sec = el("div", "section"), body = el("div", "list");
  const title = el("h2", null, "Cloudflare");
  title.append(info("For owners. The machines sit behind the team's Cloudflare account, the one that owns aiwalkcorp.com (not your personal one). With an API token made in that account, this app adds machines and ends a removed person's sign-in. Only the owner who does those things needs one."));
  sec.append(title, body);
  // the team key, shown to be told to another owner in person
  const showKey = key => ask("The team key", "Tell this key to the other owners in person or by a channel you trust. With it their app opens the team's token; without the owners' repo it opens nothing.",
    [["done", "Done", true]], (() => {
      const box = el("div"), k = el("strong", "cmd", key), copy = iconButton("copy", "Copy the team key", "small ghost", true);
      copy.style.marginLeft = "8px";
      copy.onclick = () => navigator.clipboard.writeText(key).then(() => toast("Copied the team key"), () => {});
      box.append(k, copy); return box;
    })());
  const paint = async () => {
    const st = await invoke("cf_state");
    if (st.connected) {
      const forget = iconButton("unplug", "Disconnect");
      forget.onclick = async () => {
        if (await ask("Disconnect Cloudflare on this computer?", "The token and the team key are forgotten here. The token cannot be shown again: without a shared copy, a new one has to be made in Cloudflare.", [["cancel", "Cancel"], ["go", "Disconnect", true]]) !== "go") return;
        await invoke("cf_forget"); paint();
      };
      const renew = el("button", "small ghost", "Renew");
      renew.dataset.tip = "Cloudflare gives the token a new value; the old one stops working at once";
      renew.onclick = async () => {
        if (await ask("Renew the token?", "The token gets a new value and the old one stops working at once, on every computer. Owners who joined with the team key get the new one by themselves.",
          [["cancel", "Cancel"], ["ok", "Renew", true]]) !== "ok") return;
        try { toast(await working(renew, "Renewing", () => invoke("cf_renew"))); } catch (e) { toast(e); }
        paint();
      };
      const rows = [item("Connected", st.expires ? `The token runs until ${st.expires}.` : "The token does not expire.", null, renew, forget)];
      // sharing: one token for all owners, kept locked in the owners' repo
      const share = el("button", "small", st.shared ? "Share again" : "Share with the other owners");
      share.onclick = async () => {
        try { showKey(await working(share, "Sharing", () => invoke("cf_share", { fresh: false }))); } catch (e) { toast(e); }
        paint();
      };
      const extra = [share];
      if (st.has_key) {
        const see = el("button", "small ghost", "Show the team key");
        see.onclick = async () => { const k = await invoke("cf_key"); if (k) showKey(k); };
        const change = el("button", "small ghost", "New key");
        change.dataset.tip = "After an owner left: a new key, and renew the token as well";
        change.onclick = async () => {
          if (await ask("Make a new team key?", "The other owners must enter the new key before their app gets the token again. Do this after an owner left, and renew the token as well.",
            [["cancel", "Cancel"], ["ok", "New key", true]]) !== "ok") return;
          try { showKey(await working(change, "Sharing", () => invoke("cf_share", { fresh: true }))); } catch (e) { toast(e); }
          paint();
        };
        extra.unshift(see, change);
      }
      if ((st.left || []).length) {
        // someone who knew the token and the key is an owner no longer: say so until both are changed
        const w = el("p", "warn", `${st.left.join(", ")} ${st.left.length > 1 ? "are" : "is"} no longer an owner but knew the team's token and key. Renew the token (or paste a new one), then make a new key and tell it to the owners.`);
        rows.push(w);
      }
      rows.push(item(st.shared ? "Shared with the other owners" : "Only on this computer",
        st.shared ? "The token is in the owners' repo, locked with the team key. The other owners enter that key once."
                  : "Share it and the other owners connect with one key instead of making tokens of their own.", null, ...extra));
      body.replaceChildren(...rows);
      return pickPrimary(sec.closest(".page"));
    }
    const msg = el("p", "sub", st.problem ? `The kept token no longer works: ${st.problem}` : "");
    const rows = [];
    if (st.shared) {
      // another owner already shared the team's token: the key is all this computer needs
      const key = el("input"); key.placeholder = "XXXX-XXXX-XXXX-XXXX-XXXX"; key.autocomplete = "off";
      const join = el("button", "small", "Connect");
      join.onclick = async () => {
        if (!key.value.trim()) return;
        try { toast(await working(join, "Opening", () => invoke("cf_join", { key: key.value }))); paint(); }
        catch (e) { msg.textContent = String(e); }
      };
      rows.push(item("Connect with the team key", "Another owner shared the team's token. Enter the key they told you.", null, key, join));
    }
    const input = el("input"); input.type = "password"; input.placeholder = "Paste the API token"; input.autocomplete = "off";
    const go = el("button", st.shared ? "small ghost" : "small", "Connect");
    go.onclick = async () => {
      if (!input.value.trim()) return;
      try { toast(await working(go, "Checking", () => invoke("cf_connect", { token: input.value }))); paint(); }
      catch (e) { msg.textContent = `Cloudflare did not take it: ${e}`; }
    };
    // what the token must be allowed to do, so nobody has to guess in Cloudflare's long list
    const needs = el("details", "sub"), list = el("ul");
    ["Account: Cloudflare Tunnel, Edit", "Account: Access: Apps and Policies, Edit", "Account: Access: Organizations, Identity Providers, and Groups, Edit",
     "Account: Access: SSH Auditing, Edit", "Account: Access: Audit Logs, Read", "Zone aiwalkcorp.com: DNS, Edit",
     "Optional, for the Renew button: API Tokens, Edit. It lets the token make tokens with any of the account's rights, so grant it only if you want one-click renewal."].forEach(t => list.append(el("li", null, t)));
    needs.append(el("summary", null, "What the token needs"), list);
    rows.push(item(st.shared ? "Or paste a token of your own" : "Not connected", "Sign in to Cloudflare as the team's account, create a custom token (Manage Account, API Tokens) and paste it here. It goes to this computer's keyring only.", null, input, go));
    body.replaceChildren(...rows, needs, msg);
    pickPrimary(sec.closest(".page"));
  };
  paint();
  return sec;
}

// Who may connect to a machine: exactly what its Cloudflare Access policy lets through. That is the members of
// core, of the teams the machine's code repos name in vault_rules.json (machines.teams), and of machine-<host>,
// the extra people an owner added here. Owners see everyone and add or remove extras; others see only themselves.
function connectRule(host, machines, org) {
  const teamsFor = [...new Set(["core", ...machines.filter(m => m.host === host).flatMap(m => m.teams || [])])];
  const team = slug => org.teams.find(t => t.slug === slug) || { slug, members: [] };
  const via = login => teamsFor.filter(t => team(t).members.includes(login));
  const extra = login => team(`machine-${host}`).members.includes(login);
  return { teamsFor, team, via, extra, may: login => via(login).length > 0 || extra(login) };
}

// Whether GitHub teams rule `user` out of `host`. Teams judge members only: someone who is not in the organisation
// (an intern) is let in to machines one by one by email, which Cloudflare alone knows, so they are never ruled out
// here; their sign-in asks each machine quietly instead.
const outsider = (org, user) => !!org && (!org.people[user] || !!org.people[user].outside);
const ruledOut = (org, host, machines, user) => !!org && !outsider(org, user) && !connectRule(host, machines, org).may(user);

// A guest's machines: the names an owner gave them, kept on this computer per GitHub account in localStorage
// ("guest-machines:<login>", a JSON list of [name, tunnel]). Nothing else lists them: a guest reads no vault.
const keptKey = login => `guest-machines:${login}`;
function keptMachines(login) { try { return JSON.parse(localStorage.getItem(keptKey(login))) || []; } catch { return []; } }
function keepMachines(login, list) { try { localStorage.setItem(keptKey(login), JSON.stringify(list)); } catch {} }
// a kept machine as the Machine the backend takes; what vault rules would say is unknown and left empty
const guestMachine = ([host, tunnel]) => ({ host, tunnel, cert: true, repo: "", account: "", note: "", teams: [], via: null, sometimes: false, personal: false, ready: true });
// Signed in with no vault to open: Team access shows the guest state instead of vaults.
const guestOnly = s => s.guest && !s.vaults.some(v => v.permission);

// Owners: which GitHub login a machine's email rule belongs to, remembered on this computer when an owner adds one
// here ("guest-logins": {email: login}); other owners' additions are tied by the person's public GitHub email.
function guestLogins() { try { return JSON.parse(localStorage.getItem("guest-logins")) || {}; } catch { return {}; } }
function rememberGuest(email, login) { try { localStorage.setItem("guest-logins", JSON.stringify({ ...guestLogins(), [email.trim().toLowerCase()]: login })); } catch {} }

// The tunnels this person may use, so signing in never asks Cloudflare for a machine it would refuse.
function myTunnels(s) {
  if (s.guest) return keptMachines(s.user).map(([, t]) => t);
  const machines = s.vaults.flatMap(v => (v.access && v.access.machines) || []);
  const org = (s.vaults.find(v => v.access) || {}).access;
  const hosts = [...new Map(machines.filter(m => m.tunnel).map(m => [m.host, m.tunnel])).entries()];
  return hosts.filter(([h]) => !ruledOut(org, h, machines, s.user)).map(([, t]) => t);
}

// Owners: {cf, guests: {host: [email]}, interns}. Guests and interns need the Cloudflare token on this computer;
// without it cf is false and both are empty. Interns are reused from the People page when it read them.
async function machineGuests(org, hosts, logins) {
  const st = await invoke("cf_state").catch(() => ({}));
  if (!st.connected) return { cf: false, guests: {}, interns: [], blocked: {} };
  const [guests, interns, blocked] = await Promise.all([invoke("machine_guests", { hosts }).catch(() => ({})),
    internsNow.length ? internsNow : invoke("org_people", { org }).then(p => (internsNow = p.interns || []), () => []),
    invoke("machine_blocks", { hosts, logins: logins || [] }).catch(() => ({}))]);
  return { cf: true, guests, interns, blocked };
}

// Owners: the email an intern signs in to GitHub with, started from their public one. null when cancelled.
async function askGuestEmail(login, host) {
  const input = el("input"); input.type = "email"; input.style.width = "100%";
  input.setAttribute("aria-label", `Email ${login} signs in to GitHub with`);
  // let in to another machine from this computer before: the same address, without asking for it again
  const before = Object.entries(guestLogins()).find(([, l]) => String(l).toLowerCase() === login.toLowerCase());
  if (before) return before[0];
  input.value = await invoke("public_email", { login }).catch(() => null) || "";
  const go = await ask(`Let ${login} connect to ${host}`, `${host} recognises ${login} by this email address. It must be the primary email of their GitHub account.`,
    [["cancel", "Cancel"], ["add", "Let them connect", true]], input);
  return go === "add" && input.value.trim() ? input.value.trim() : null;
}

// Owners: someone outside the team, as a guest: their GitHub username (invited to the requests repo only, for the
// terms) and the email of that account (for the machine). {login, email}, or null when cancelled.
async function askGuest(host) {
  const box = el("div", "invite");
  const field = (label, input) => { const f = el("label", "field"); f.append(el("span", "label", label), input); return f; };
  const login = el("input", "who"); login.placeholder = "Their GitHub username"; login.autocomplete = "off"; login.spellcheck = false;
  const email = el("input"); email.type = "email"; email.placeholder = "The email of that GitHub account"; email.autocomplete = "off";
  // their public email, when GitHub shows one, as a start; never over what the owner typed
  let filled = "";
  login.onchange = async () => {
    const l = login.value.trim().replace(/^@/, "");
    if (!l || (email.value && email.value !== filled)) return;
    email.value = filled = await invoke("public_email", { login: l }).catch(() => null) || "";
  };
  box.append(field("Username", login), field("Email", email));
  const go = await ask(`Let someone outside the team connect to ${host}`,
    "GitHub invites them to read the team's terms, nothing else. The email must be the primary email of that GitHub account: it is how the machine knows them.",
    [["cancel", "Cancel"], ["add", "Invite and let them connect", true]], box);
  const l = login.value.trim().replace(/^@/, ""), e = email.value.trim();
  return go === "add" && l && e ? { login: l, email: e } : null;
}

// After a guest is let in: what to send them, with a Copy button. The app sends no email.
function tellGuest(who, host, intern) {
  // an intern has accepted already and reads the shared notes, so the machine is on their Machines page by itself
  const text = intern ? `In aIwalk Harness Portal, finish signing in on Team access, then open Machines: ${host} is there. If it is not listed, type ${host} under Add a machine.`
    : `Accept the GitHub invitation, install aIwalk Harness Portal, sign in with GitHub, open Machines, add the machine named ${host}.`;
  const box = el("p"), copy = iconButton("copy", "Copy the instructions", "small ghost", true);
  copy.style.marginLeft = "8px";
  copy.onclick = () => navigator.clipboard.writeText(text).then(() => toast("Copied the instructions"), () => toast(text));
  box.append(el("strong", null, text), copy);
  return ask(`${who} may now connect to ${host}`, "Tell them yourself: the app sends no message.", [["done", "Done", true]], box);
}

function whoCanConnect(host, machines, org, user, guestsP) {
  const box = el("div", "who-connect");
  const owner = (org.people[user] || {}).grants === null;
  const rule = connectRule(host, machines, org);
  const { teamsFor, team, via } = rule;
  const extraSlug = `machine-${host}`;
  // a machine reached through another has no Access application of its own: the jump's lets guests in and keeps people out
  const gate = (machines.find(m => m.host === host) || {}).via || host;
  // why people may connect, said once behind the label's info mark; the line's group labels say who
  const why = `Members of ${teamsFor.join(", ")} can connect, and anyone an owner adds by hand.`;
  const HAND = "added by hand", GUEST = "by email", OUT = "kept out";
  let g = { cf: null, guests: {}, interns: [], blocked: {} };   // cf null: not known yet
  const paint = () => {
    const extra = new Set(team(extraSlug).members);
    const head = el("div", "row"), k = el("span", "k", "Who can connect");
    head.append(k);
    box.replaceChildren(head);
    if (!owner) {
      // a member's copy of the rule knows only their own teams, so they see their own sentence, not a line of one
      k.append(info(why));
      const v = via(user);
      if (v.length || extra.has(user)) box.append(el("p", "sub", v.length ? `You can connect, through ${v.join(", ")}.` : "You can connect: an owner added you."));
      // someone who is not a member is let in by email, which only Cloudflare knows: the row's own state says it
      else if (outsider(org, user)) box.append(el("p", "sub", "An owner lets you in to a machine by your email. The mark on its row says whether this one does."));
      else { const p = el("p", "ask-line"); p.append(icon("lock"), "You can't connect to this machine. Ask an owner: write access to one of its code repos, or an extra place here."); box.append(p); }
      return;
    }
    k.append(info(`${why} Changes reach the machine at that person's next sign-in, within 24 hours.${g.cf === false ? " Interns can be added once Cloudflare is connected on this computer." : ""}`));
    const name = l => org.people[l].name;
    // a member who is here through a team cannot be taken off this one machine by the team; they are kept out by
    // name instead (Cloudflare's exclude list), shown apart, and let back in from there. Not oneself: an owner who
    // kept themselves out would need another owner to undo it.
    const out = new Set((g.blocked || {})[gate] || []);
    const keepOut = l => ({ tip: `Keep ${l} out of ${host}`, run: async b => {
      if (await ask(`Keep ${l} out of ${host}?`, `${l} stays on their teams and on every other machine. Their Cloudflare sign-in is ended everywhere at once; they sign in again for the machines they keep.`, [["cancel", "Cancel"], ["go", "Keep out", true]]) === "go") block(l, true, b);
    } });
    const people = Object.keys(org.people).sort((a, b) => name(a).localeCompare(name(b)))
      .filter(l => via(l).length || extra.has(l))
      .map(l => out.has(l)
        ? { login: l, name: name(l), why: [OUT], rm: { tip: `Let ${l} connect to ${host} again`, run: b => block(l, false, b) } }
        : { login: l, name: name(l), why: [...via(l), ...(extra.has(l) ? [HAND] : [])],
            rm: extra.has(l) ? { tip: `Remove ${l}'s ${via(l).length ? "extra " : ""}access to ${host}`, run: b => change(l, false, b) }
              : g.cf && l !== user ? keepOut(l) : null });
    // people let in by email: the address is all Cloudflare knows, so it is what the chip shows
    (g.guests[gate] || []).forEach(e => people.push({ login: e.length > 26 ? `${e.slice(0, 25)}…` : e, name: e, why: [GUEST],
      rm: { tip: `Remove ${e}'s access to ${host}`, run: async b => {
        if (await ask(`Take ${e} out of ${host}?`, "Their Cloudflare sign-in is ended on every machine at once; they sign in again for the ones they keep.", [["cancel", "Cancel"], ["go", "Take out", true]]) === "go") changeGuest(e, false, b);
      } } }));
    const others = Object.keys(org.people).filter(l => !org.people[l].outside && !via(l).length && !extra.has(l)).sort((a, b) => name(a).localeCompare(name(b)));
    let pick = null;
    if (others.length || g.interns.length || internsNow.length || g.cf) {
      pick = el("select");
      pick.append(new Option("Let someone connect", ""), ...others.map(l => new Option(`${name(l)} (@${l})`, l)),
        ...(internsNow.length ? internsNow : g.interns).map(i => new Option(`${i.login} (intern)`, `intern:${i.login}`)),
        ...(g.cf ? [new Option("Someone outside the team…", "outside:")] : []));
      pick.onclick = e => e.stopPropagation();
      pick.onchange = async () => {
        const v = pick.value;
        if (!v.includes(":")) return v && change(v, true, pick);
        if (v === "outside:") return addOutside();
        const login = v.slice(7), email = await askGuestEmail(login, host);
        if (!email) return paint();
        rememberGuest(email, login);
        if (await changeGuest(email, true, pick)) tellGuest(login, host, true);
      };
    }
    box.append(whoLine(people, [...teamsFor, HAND, GUEST, OUT], pick, `Who can connect to ${host}`));
  };
  async function block(login, add, ctl) {
    try {
      toast(await working(ctl, add ? "Keeping out" : "Letting in", () => invoke("machine_block", { host: gate, login, add })));
      const now = ((g.blocked || {})[gate] || []).filter(x => x !== login);
      g.blocked = { ...(g.blocked || {}), [gate]: add ? [...now, login] : now };
    } catch (e) { toast(`Could not change ${host}: ${e}`); }
    paint();
  }
  async function change(login, add, ctl) {
    try {
      toast(await working(ctl, add ? "Adding" : "Removing", () => invoke("machine_extra", { org: org.org, host, login, add })));
      const t = team(extraSlug);
      if (!org.teams.includes(t)) org.teams.push(t);
      t.members = add ? [...t.members, login] : t.members.filter(x => x !== login);
    } catch (e) { toast(`Could not change ${host}: ${e}`); }
    paint();
  }
  async function changeGuest(email, add, ctl) {
    let done = false;
    try {
      toast(await working(ctl, add ? "Adding" : "Removing", () => invoke("machine_guest", { host: gate, email, add })));
      const e = email.trim().toLowerCase(), now = (g.guests[gate] || []).filter(x => x !== e);
      g.guests[gate] = add ? [...now, e] : now;
      done = true;
    } catch (e) { toast(`Could not change ${host}: ${e}`); }
    paint();
    return done;
  }
  // a guest: invited to the requests repo (skipped when GitHub already knows them as an intern or guest), then the
  // machine's email rule; a failed invitation leaves the machine as it was
  async function addOutside() {
    const who = await askGuest(host);
    if (!who) return paint();
    if (org.people[who.login]) { toast(`${who.login} is in ${org.org}: pick them from the list instead`); return paint(); }
    const known = internsNow.some(i => i.login.toLowerCase() === who.login.toLowerCase());
    if (!known) {
      try { toast(await invoke("invite_intern", { org: org.org, login: who.login, guest: true })); }
      catch (e) { toast(`Step 1 of 2, the GitHub invitation, failed: ${e}. ${host} was not changed.`); return paint(); }
      internsNow = [...internsNow, { login: who.login, repos: [] }];
    }
    rememberGuest(who.email, who.login);
    try { toast(await invoke("machine_guest", { host: gate, email: who.email, add: true })); }
    catch (e) { toast(`${known ? "" : `Invited ${who.login}, but step 2 of 2 failed: `}could not let them in to ${host}: ${e}`); return paint(); }
    const e = who.email.trim().toLowerCase();
    g.guests[gate] = [...(g.guests[gate] || []).filter(x => x !== e), e];
    paint();
    tellGuest(who.login, host);
  }
  paint();
  if (owner && guestsP) guestsP.then(v => { g = v; paint(); });
  return box;
}

// ---------------------------------------------------------------- Terms
// The team's terms (exo-access-requests/TERMS.md): asked once per version right after sign-in, readable any time
// from Terms in the sidebar, where owners also see who accepted which version.
let termsNow = null;   // {version, text, accepted: {version, date} | null}, or null when the team has no terms
const termsOk = () => !termsNow || (termsNow.accepted && termsNow.accepted.version >= termsNow.version);

// The terms file is plain: "# " headings, "N. " numbered items, paragraphs. Built as elements, never as HTML.
// Each "# " heading starts one language's copy; one is shown at a time, picked with the switch above the text.
function termsText(text) {
  const box = el("div", "doc");
  const parts = [];
  let part = null, list = null;
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    if (!line || line.startsWith("<!--")) { list = null; continue; }
    if (line.startsWith("# ") || !part) {
      part = el("div"); parts.push(part); box.append(part); list = null;
      if (line.startsWith("# ")) { part.append(el("h2", null, line.slice(2))); continue; }
    }
    const item = line.match(/^\d+\.\s+(.*)$/);
    if (item) { if (!list) { list = el("ol"); part.append(list); } list.append(el("li", null, item[1])); continue; }
    list = null; part.append(el("p", null, line));
  }
  box.parts = parts;
  return box;
}

// The language switch: 中文 for a copy written in Chinese characters, English otherwise; this computer's language first.
function termsSwitch(text, onChange) {
  const zh = p => /[\u4e00-\u9fff]/.test(p.textContent.slice(0, 40));
  const row = el("div", "lang");
  if (text.parts.length < 2) return row;
  const show = i => {
    text.parts.forEach((p, k) => p.hidden = k !== i);
    [...row.children].forEach((b, k) => { b.classList.toggle("on", k === i); b.setAttribute("aria-pressed", k === i); });
    text.scrollTop = 0; onChange();
  };
  text.parts.forEach((p, i) => { const b = el("button", zh(p) ? "zh" : "en", zh(p) ? "中文" : "English"); b.onclick = () => show(i); row.append(b); });
  const mine = text.parts.findIndex(p => zh(p) === navigator.language.toLowerCase().startsWith("zh"));
  show(mine < 0 ? 0 : mine);
  return row;
}

// The terms page's opening strip: the version, and for owners how many have agreed to it (marks: one true per person
// on the current version, or null before that list is read).
function termsOpening(t, marks) {
  if (!t.accepted || t.accepted.version < t.version) return ["warn", `Version ${t.version} of the terms is waiting for you.`, [],
    [{ icon: "scroll-text", text: `Agree to version ${t.version}`, tone: "warn", tip: `Version ${t.version} of the terms is waiting for you` }]];
  const detail = [`Version ${t.version}, agreed on ${t.accepted.date}.`];
  const items = [{ icon: "scroll-text", num: `v${t.version}`, tip: `You agreed to version ${t.version} on ${t.accepted.date}` }];
  const behind = marks ? marks.filter(ok => !ok).length : 0;
  if (marks && marks.length) {
    items.push({ icon: "users-round", num: `${marks.length - behind}/${marks.length}`, unit: "agreed", tip: `${marks.length - behind} of ${marks.length} have agreed to version ${t.version}` });
    if (behind) items.push({ icon: "circle-alert", num: behind, text: "not yet", tone: "warn", tip: `${behind} of ${marks.length} have not agreed to version ${t.version} yet` });
    detail.push(behind ? ` ${behind} of ${marks.length} have not agreed to it yet.` : ` All ${marks.length} have agreed to it.`);
  }
  return [behind ? "warn" : "ok", "You agreed to the current terms.", detail, items];
}

function termsView(t, org, asking) {
  const wrap = el("div", "terms");
  wrap.append(el("h1", null, asking ? "Before you start" : "Terms"));
  if (asking) {
    const said = t.accepted ? `The team changed its terms. Please agree to version ${t.version}.` : "The team asks you to agree to its terms.";
    setOpening(wrap, ["warn", said, [`Version ${t.version}. Read it to the end, then press I agree. You are asked once per version; they stay under Terms in the sidebar.`],
      [{ icon: "scroll-text", text: `Agree to version ${t.version}`, tone: "warn", tip: `${said} Read it to the end, then press I agree.` }]]);
  } else setOpening(wrap, termsOpening(t, null));
  const text = termsText(t.text);
  // the page's one action, even while it waits for the end of the text
  const agree = el("button", "primary", "I agree"), note = el("span", "sub", "Scroll to the end to agree.");
  // reaching the end of either language's copy is enough: they say the same thing
  const atEnd = () => { if (text.scrollTop + text.clientHeight >= text.scrollHeight - 8) { agree.disabled = false; note.textContent = ""; } };
  wrap.append(termsSwitch(text, () => setTimeout(atEnd, 0)), text);
  if (asking) {
    agree.disabled = true;
    text.onscroll = atEnd; setTimeout(atEnd, 0);   // a short text fits without scrolling
    agree.onclick = async () => {
      try {
        await working(agree, "Recording", () => invoke("terms_accept", { org, version: t.version }));
        t.accepted = { version: t.version, date: new Date().toISOString().slice(0, 10) };   // recorded: no second look-up
        loadTeam();
      }
      catch (e) { note.textContent = `Could not record it: ${e}`; }
    };
    const row = el("div", "agree"); row.append(agree, note); wrap.append(row);
  }
  return wrap;
}

async function loadTerms() {
  const page = document.getElementById("terms");
  const s = lastTeam, access = s && (s.vaults.find(v => v.access) || {}).access;
  // interns and guests read the terms too, from the requests repo, without the vault's rules
  if (!access && s && s.user && termsNow && termsNow.text) return page.replaceChildren(termsView(termsNow, termsNow.org, false));
  if (!access) return page.replaceChildren(el("h1", null, "Terms"), el("p", "sub", "Sign in on Team access to read the team's terms."));
  page.replaceChildren(el("h1", null, "Terms"), stage("Reading the terms"));
  const t = termsNow || await invoke("terms_state");
  if (!t) return page.replaceChildren(el("h1", null, "Terms"), el("p", "sub", "Your team has no terms yet."));
  const view = termsView(t, access.org, false);
  page.replaceChildren(view);
  // owners see who accepted which version
  if ((access.people[s.user] || {}).grants === null) {
    const who = await invoke("terms_everyone", { org: access.org });
    const sec = el("div", "section"), list = el("div", "list");
    sec.append(el("h2", null, "Who accepted"));
    // on the current version: the date, the version in the tooltip; an older version or none: words, in amber
    const marks = [];
    const accepted = a => {
      marks.push(!!a && a.version >= t.version);
      if (!a) return stateText(el("span", "perm p0 s-warn"), "circle-alert", "Not yet");
      if (a.version < t.version) return stateText(el("span", "perm pending"), "circle-alert", `Version ${a.version}, ${a.date}`);
      const p = stateText(el("span", "perm s-ok"), "check", a.date, `Version ${a.version}, `);
      p.dataset.tip = `Agreed to version ${a.version} on ${a.date}`; p.tabIndex = 0;
      return p;
    };
    Object.keys(access.people).sort((a, b) => access.people[a].name.localeCompare(access.people[b].name)).forEach(login => {
      list.append(personRow(login, access.people[login].name, accepted(who[login])));
    });
    // interns after the members; they record acceptance in the same requests repo
    const interns = await invoke("org_people", { org: access.org }).then(p => p.interns, () => []);
    interns.forEach(n => {
      const r = kind(item(n.login, `Intern${n.repos.every(r => r.invite != null) ? ", invitation not accepted yet" : ""}`, null, accepted(who[n.login])), "user-round");
      r.querySelector(".title").classList.add("chip");
      list.append(r);
    });
    sec.append(list); view.append(sec);
    setOpening(view, termsOpening(t, marks));
  }
}
