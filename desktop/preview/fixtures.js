// Invented answers for every command the UI invokes, shaped like the Rust returns (desktop/src/*.rs, core/src/lib.rs).
// Nothing here comes from a real organisation: names, logins, repos, hosts and addresses are made up.
// window.__fixtures(scenario, os) -> { command: value | (args) => value | Error }. An Error becomes the app's Err(String).
window.__fixtures = (scenario, os) => {
  const q = new URLSearchParams(location.search);
  const ORG = "ExampleCorp", BOOK = `${ORG}/docs-book`, COMPANY = "amy-chen/ExampleCorp";
  const owner = scenario === "owner" || scenario === "terms", signedOut = scenario === "signedout";
  // guest: outside the team, no vaults, machines added by name; invited: a guest who has not accepted GitHub's invitation
  const guest = scenario === "guest" || scenario === "invited";
  const ME = owner ? "amy-chen" : guest ? "jo-vance" : "cy-wu";
  const none = null, ok = text => () => text;
  const day = n => new Date(Date.now() - n * 864e5).toISOString().slice(0, 10);

  // ---- the organisation: repos, teams, people
  const CODE = ["MoCap", "trainer", "simulator"];
  const REPOS = ["docs-book", "docs-papers", "docs-notes", "docs-mgmt", "access-requests", "setup-app", "docs-l1", "docs-l2", "docs-l3", "docs-l4", "docs-l6", ...CODE];
  const grants = (more = {}) => ({ ...Object.fromEntries(REPOS.map(r => [r, 0])), "docs-book": 1, "docs-papers": 1, "docs-notes": 1, "access-requests": 1, "setup-app": 1, ...more });
  const PEOPLE = {
    "amy-chen": { name: "Amy Chen", grants: none },
    "bo-lin": { name: "Bo Lin", grants: none },
    "cy-wu": { name: "Cy Wu", grants: grants({ "docs-l1": 2, MoCap: 2, "simulator": 1 }) },
    "dee-park": { name: "Dee Park", grants: grants({ "docs-l2": 2, "docs-l3": 1, "trainer": 2, "simulator": 2 }) },
    "eli-ross": { name: "eli-ross", grants: grants({ "docs-l4": 2, "docs-l6": 1 }) },   // no profile name: the login shows
    "fay-ng": { name: "Fay Ng", grants: grants({ "docs-l1": 1, "docs-l2": 1, "docs-l3": 1, MoCap: 1 }) },
    "gus-oh": { name: "Gus Oh", grants: grants({ "docs-l6": 2, "docs-papers": 2 }) },
  };
  const TEAMS = [
    { slug: "core", repos: REPOS.map(r => [r, 4]), members: ["amy-chen", "bo-lin"] },
    { slug: "members", repos: [["docs-book", 1], ["docs-papers", 1], ["docs-notes", 1], ["access-requests", 1], ["setup-app", 1]], members: Object.keys(PEOPLE) },
    { slug: "docs-l1", repos: [["docs-l1", 2], ["MoCap", 2]], members: ["cy-wu"] },
    { slug: "docs-l2", repos: [["docs-l2", 2], ["simulator", 2]], members: ["dee-park"] },
    { slug: "docs-l3", repos: [["docs-l3", 2], ["trainer", 2]], members: ["dee-park"] },
    { slug: "docs-l4", repos: [["docs-l4", 2]], members: ["eli-ross"] },
    { slug: "docs-l6", repos: [["docs-l6", 2]], members: ["gus-oh"] },
    { slug: "machine-dragon", repos: [], members: ["fay-ng"] },
    { slug: "merge-MoCap", repos: [["MoCap", 3]], members: ["cy-wu"] },
  ];
  const leaf = (title, repo, detail) => ({ title, repo, detail, children: [] });
  const TREE = {
    title: "main", repo: "docs-book", detail: "Primary logs, guides and templates", children: [
      { title: "Layers", repo: null, detail: "Detail repos, one per domain", children: [
        leaf("L1 Sensing", "docs-l1", "L1_Sensing/"), leaf("L2 Simulation", "docs-l2", "L2_Simulation/"), leaf("L3 Control", "docs-l3", "L3_Control/"),
        leaf("L4 Hardware", "docs-l4", "L4_Hardware/"), leaf("L6 Clinical", "docs-l6", "L6_Clinical/")] },
      { title: "Team shared", repo: null, detail: "Everyone on the team", children: [leaf("Notes", "docs-notes", "Notes/"), leaf("Papers", "docs-papers", "Papers/")] },
      { title: "Founders", repo: null, detail: "Core only", children: [leaf("Mgmt", "docs-mgmt", "Project_Management/")] },
    ] };
  const MACHINES = [
    { host: "dragon", repo: "MoCap", account: "ops", ready: true, note: "Training and web server", sometimes: false, via: none, personal: false, tunnel: "ssh-dragon.example-corp.org", cert: true, teams: ["docs-l1"] },
    { host: "dragon", repo: "trainer", account: "ops", ready: true, note: "Training and web server", sometimes: false, via: none, personal: false, tunnel: "ssh-dragon.example-corp.org", cert: true, teams: ["docs-l3"] },
    { host: "horse", repo: "simulator", account: "ops", ready: true, note: "Forward simulation", sometimes: false, via: none, personal: false, tunnel: "ssh-horse.example-corp.org", cert: true, teams: ["docs-l2"] },
    { host: "horse", repo: "trainer", account: "ops", ready: true, note: "Forward simulation", sometimes: false, via: none, personal: false, tunnel: "ssh-horse.example-corp.org", cert: true, teams: ["docs-l3"] },
    { host: "tiger", repo: "MoCap", account: "ops", ready: true, note: "Motion-capture service", sometimes: true, via: none, personal: false, tunnel: "ssh-tiger.example-corp.org", cert: false, teams: ["docs-l1"] },
    { host: "ox", repo: "simulator", account: "ops", ready: true, note: "Development", sometimes: false, via: none, personal: false, tunnel: "ssh-ox.example-corp.org", cert: true, teams: ["docs-l2"] },
    { host: "rabbit", repo: "MoCap", account: "ops", ready: true, note: "Capture room, second station", sometimes: false, via: none, personal: false, tunnel: "ssh-rabbit.example-corp.org", cert: true, teams: ["docs-l1"] },
    { host: "goat", repo: "MoCap", account: "ops", ready: true, note: "Capture room, third station", sometimes: false, via: none, personal: false, tunnel: "ssh-goat.example-corp.org", cert: true, teams: ["docs-l1"] },
    { host: "monkey", repo: "hand", account: "ops", ready: true, note: "Hardware bench laptop wired to the robot hand", sometimes: false, via: none, personal: false, tunnel: "ssh-monkey.example-corp.org", cert: true, teams: ["docs-l2"] },
    { host: "rooster", repo: "trainer", account: "ops", ready: true, note: "University cluster under a job scheduler", sometimes: false, via: "horse", personal: true, tunnel: none, cert: true, teams: ["docs-l3"] },
  ];
  const REQUESTS = [
    { number: 41, author: "dee-park", repo: "docs-l4", level: "read", body: "repo: docs-l4\nlevel: read\n\nI need the exo drawings for the controller tuning.\n\n<!-- sent by aIwalk Harness Portal -->" },
    { number: 43, author: "fay-ng", repo: "trainer", level: "write", body: "repo: trainer\nlevel: write\n\nTraining runs for the gait study.\n\n<!-- sent by aIwalk Harness Portal -->" },
  ];

  // what the signed-in account sees: an owner everything, a member only themselves and their own teams
  const org = {
    org: ORG, tree: TREE,
    people: owner ? PEOPLE : { [ME]: PEOPLE[ME] },
    teams: owner ? TEAMS : TEAMS.filter(t => t.members.includes(ME)).map(t => ({ ...t, members: [ME] })),
    machines: MACHINES,
    requests: owner ? REQUESTS : [{ number: 44, author: ME, repo: "docs-l2", level: "read", body: "repo: docs-l2\nlevel: read\n\nCurious about the simulation notes.\n\n<!-- sent by aIwalk Harness Portal -->" }],
  };
  const teamAccess = signedOut
    ? { user: none, name: none, accounts: [], error: "You are not logged in to any GitHub host", vaults: [], scopes: [], guest: false }
    : guest ? { user: ME, name: "Jo Vance", accounts: [{ login: ME, active: true, method: "account", protocol: "https" }], error: none, guest: true, scopes: ["repo", "read:org"],
        vaults: [{ name: "Team docs", repo: BOOK, about: "The team's technical documents, papers and progress notes", access: none, permission: 0 },
                 { name: "Company", repo: COMPANY, about: "Company records, founders only", access: none, permission: 0 }] }
    : { user: ME, name: owner ? "Amy Chen" : none,
        accounts: [{ login: ME, active: true, method: "account", protocol: "https" }, ...(owner ? [{ login: "amy-chen-work", active: false, method: "temporary", protocol: "https" }] : [])],
        error: none,
        vaults: [
          { name: "Team docs", repo: BOOK, about: "The team's technical documents, papers and progress notes", access: org, permission: owner ? 4 : 1 },
          { name: "Company", repo: COMPANY, about: "Company records, founders only", access: none, permission: owner ? 4 : 0 },
        ],
        scopes: owner ? ["repo", "read:org", "admin:org"] : ["repo", "read:org"], guest: false };

  // ---- terms
  const TERMS = "<!-- terms version: 2 -->\n# Terms of use\nThese terms apply to everyone who uses the team's repositories and machines.\n1. Keep your sign-in to yourself.\n2. Do not copy participant data off the team's machines.\n3. Tell an owner when you leave the team.\n4. Machines are shared: close desktops you no longer use.\n5. Papers and notes stay inside the team until an owner says otherwise.\n6. The owners may change these terms and will ask you to read them again.\n7. Questions go to the owners.\n\n# 使用條款\n本條款適用於所有使用實驗室儲存庫與機器的人。\n1. 請勿與他人共用你的登入。\n2. 請勿將受試者資料複製出實驗室機器。\n3. 離開團隊時請告知擁有者。\n4. 機器為共用資源，用完的桌面請關閉。\n5. 論文與筆記在擁有者同意前僅限團隊內部。\n6. 擁有者可能修改條款，屆時會請你重新閱讀。\n7. 有問題請洽擁有者。\n";
  const accepted = scenario === "terms" ? none : { version: 2, date: day(30) };
  const termsState = signedOut ? none : scenario === "invited" ? { org: ORG, pending: `https://github.com/${ORG}/access-requests/invitations` }
    : { org: ORG, version: 2, text: TERMS, accepted };

  // ---- machines
  const gpu = (name, util, used, total, temp) => ({ name, util, mem_used_mb: used, mem_total_mb: total, temp_c: temp });
  const base = { time: Math.floor(Date.now() / 1000), os: "Ubuntu 22.04.4 LTS", users: 2 };
  const STATUS = {
    dragon: { ...base, hostname: "dragon", cpu: "Intel(R) Core(TM) i9-13900K", threads: 32, mem_gb: 125.5, mem_used_gb: 48.2, cpu_pct: 37.5, load: [11.2, 9.8, 8.4],
      gpus: [gpu("NVIDIA GeForce RTX 4090", 78, 17200, 24564, 66), gpu("NVIDIA GeForce RTX 4090", 12, 3100, 24564, 48)],
      disk_gb: 3840, disk_free_gb: 1210, uptime_h: 912.4, tools: { "exo-status.py": 2, exo: 1, "exo-desktop": 1 }, host_tools: "Host tools: current",
      desktops: [{ user: "ops", display: ":2", port: 5902, socket: none, geometry: "1920x1080" }, { user: "ops", display: ":6", port: none, socket: "/home/ops/.vnc/desk-6.sock", geometry: "2560x1440" }], cluster: none },
    horse: { ...base, hostname: "horse", cpu: "AMD Ryzen 9 7950X 16-Core Processor", threads: 32, mem_gb: 62.7, mem_used_gb: 55.9, cpu_pct: 91.3, load: [28.4, 26.1, 20.7],
      gpus: [gpu("NVIDIA RTX 6000 Ada Generation", 96, 41200, 49140, 79)],
      disk_gb: 1920, disk_free_gb: 14, uptime_h: 240.8, tools: { "exo-status.py": 1, exo: 1, "exo-desktop": none }, host_tools: "Host tools: exo-status.py older, exo-desktop missing",
      desktops: [], cluster: none },
    tiger: { ...base, hostname: "tiger", cpu: "Intel(R) Core(TM) i7-12700", threads: 20, mem_gb: 31.1, mem_used_gb: 9.4, cpu_pct: 8.1, load: [0.9, 1.1, 0.8],
      gpus: [], disk_gb: 960, disk_free_gb: 402, uptime_h: 48.0, tools: none, host_tools: "Host tools: older than this app (the status page does not report versions yet)",
      desktops: [], cluster: none },
    otter: { ...base, hostname: "otter", cpu: "AMD Ryzen 7 7700X 8-Core Processor", threads: 16, mem_gb: 62.6, mem_used_gb: 21.3, cpu_pct: 24.0, load: [3.1, 2.8, 2.5],
      gpus: [gpu("NVIDIA GeForce RTX 4080", 41, 6100, 16376, 58)], disk_gb: 1920, disk_free_gb: 880, uptime_h: 300.2, tools: { "exo-status.py": 2, exo: 1, "exo-desktop": 1 }, host_tools: "Host tools: current",
      desktops: [{ user: "visit", display: ":4", port: none, socket: "/home/visit/.vnc/desk-4.sock", geometry: "1920x1080" }], cluster: none },
  };
  // the status page answers only for machines this account may connect to
  const reach = h => guest ? h === "otter" : owner || ["dragon", "tiger"].includes(h);
  // a guest's machines (mock.js keeps them in localStorage): otter lets them in, heron turns them away
  const GUEST_HOSTS = ["otter", "heron", "lynx"];

  // ---- people and Cloudflare (owners)
  const members = Object.entries(PEOPLE).map(([login, p]) => ({ login, name: p.name, owner: p.grants === none }));
  // GitHub shows a member the list, and neither invitations nor outside collaborators
  const people = owner
    ? { members, can_edit: true, invites: [{ id: 7001, login: "hal-fox", owner: false, created: day(3) }],
        interns: [{ login: "ivy-tam", repos: [{ repo: "docs-papers", level: "read", invite: none }, { repo: "docs-notes", level: "read", invite: none }, { repo: "docs-l1", level: "read", invite: 8102 }] },
                  { login: "kit-moss", repos: [{ repo: "access-requests", level: "read", invite: none }] },
                  { login: "lou-gray", repos: [{ repo: "access-requests", level: "read", invite: 8201 }] }], requests: "access-requests" }
    : { members, can_edit: false, invites: [], interns: [], requests: "access-requests" };
  const prRows = owner
    ? [...CODE, "firmware"].map(r => ({ repo: r, mine: 4, listed: true, read: r === "trainer" ? ["ivy-tam"] : [], merge: ["amy-chen", "bo-lin", ...(r === "MoCap" ? ["cy-wu"] : [])], write: Object.keys(PEOPLE).filter(l => PEOPLE[l].grants && PEOPLE[l].grants[r] === 2), extra: r === "MoCap" ? ["cy-wu"] : [] }))
    : [{ repo: "MoCap", mine: 3, listed: true, merge: ["amy-chen", "bo-lin", "cy-wu"], write: ["fay-ng"], read: [], extra: ["cy-wu"] }, { repo: "simulator", mine: 1, listed: false, merge: [], write: [], read: [], extra: [] }];

  // ---- phone and Windows VM (Linux pages)
  const phone = { serial: "PREVIEW0001", wireless: false, model: "Pixel 8", ip: "", root: false, desk_on: false, desk_app_on: false, phonedesk: true, phonedesk_outdated: false, shizuku: true };
  const phones = { phones: [phone, { ...phone, serial: "192.0.2.15:5555", wireless: true, model: "Galaxy Tab S9", ip: "192.0.2.15", desk_on: true, root: true }], waiting: false };
  const vm = { name: "windows", running: true, compose: "/home/demo/vm/compose.yml", ram: "8G", cpus: "4", disk: "128G", user: "Docker", card_reader: false, rdp_port: "3389", storage: "/home/demo/vm/storage", share: none };

  return {
    // app shell
    platform: os, tools: { git: os === "windows" ? "C:\\tools\\git\\cmd\\git.exe" : "/usr/bin/git", os },
    legal: { notice: "aIwalk Harness Portal\nCopyright (C) 2026 aIwalk Co., Ltd.\n\nThis program is free software: you can redistribute it and/or modify it under the terms of the GNU Affero General Public License, version 3. It is distributed WITHOUT ANY WARRANTY.\n\n\nComponents that belong to others\n\nexample-firmware 1.0 (AGPL-3.0)\n    Its source is in desktop/firmware.",
      license: "GNU AFFERO GENERAL PUBLIC LICENSE\nVersion 3, 19 November 2007\n\n" + "Everyone is permitted to copy and distribute verbatim copies of this license document, but changing it is not allowed.\n\n".repeat(30),
      third_party: "2 libraries\n\nexample-lib 1.2.0  |  MIT OR Apache-2.0  |  https://example.com/example-lib\nother-lib 0.4.1  |  MIT  |  https://example.com/other-lib\n\n" + "Permission is hereby granted, free of charge, to any person obtaining a copy of this software.\n\n".repeat(30) },
    update_state: { current: "1.4.0", latest: "1.5.0", newer: true, can: true }, update_install: ok("Downloaded 1.5.0. The installer is starting."),
    install_git: none,
    claude_state: { path: "/usr/local/bin/claude", version: "2.1.0", signed_in: true, method: "claude.ai", plan: "max" },
    claude_install: ok("Claude Code installed"), claude_login: ok("Signed in to Claude"),
    // GitHub sign-in and access
    team_access: teamAccess, sign_in: true, sign_out: none, switch_account: none, set_team: none, request_access: none,
    approve_request: none, decline_request: none,
    terms_state: termsState, terms_accept: none,
    terms_everyone: { "amy-chen": { version: 2, date: day(30) }, "bo-lin": { version: 2, date: day(29) }, "cy-wu": { version: 2, date: day(12) }, "dee-park": { version: 1, date: day(80) }, "gus-oh": { version: 2, date: day(5) } },
    // owner tools
    org_people: people, invite: ok("Invited"), invite_intern: a => a.guest ? `Invited ${a.login} as a guest, read on access-requests for the terms. GitHub emails them the invitation.` : "Invited", remove_intern: ok("Removed"), cancel_invite: ok("Invitation cancelled"),
    set_role: ok("Role changed"), remove_member: ok("Removed"), set_access: ok("Access changed"), machine_extra: ok("Done"),
    // people let in by email (interns); the backend reads them only with the Cloudflare token, so owners only
    // kit-moss and lou-gray are guests (tied by public email), the other two addresses belong to nobody known here
    machine_guests: owner ? { dragon: ["ivy.tam.visiting@example-university.edu", "kit@example.net"], horse: ["kit@example.net", "lou.gray@example.net", "old.visitor@example.org"] } : {},
    machine_blocks: owner ? { tiger: ["amy-chen"] } : {},
    machine_block: a => a.add ? `${a.login} is kept out of ${a.host}. Their sign-in to the machines is ended; they sign in again for the others.` : `${a.login} may connect to ${a.host} again`,
    machine_guest: a => a.add ? `${a.email} may now connect to ${a.host}` : `${a.email} can no longer connect to ${a.host}. Their sign-in to the machines is ended.`,
    public_email: a => ({ "ivy-tam": "ivy.tam@example.com", "kit-moss": "kit@example.net", "lou-gray": "lou.gray@example.net", "max-hale": "max@example.net" })[a.login] || none,
    pr_permissions: prRows, merge_right: ok("Done"),
    cf_state: { connected: true, expires: "2027-03-01", shared: true, has_key: true, left: [] }, cf_key: "ABCD-EFGH-IJKL-MNOP-QRST",
    cf_connect: ok("Connected"), cf_share: ok("ABCD-EFGH-IJKL-MNOP-QRST"), cf_join: ok("Connected"), cf_renew: ok("Renewed"), cf_forget: none,
    // vault copies
    vault_local: os !== "android" ? { copies: { [BOOK]: "/home/demo/Documents/aIwalk/docs-book" }, obsidian: true }
      // a phone: phone=here (a copy there), phone=denied (All files access not given yet), else not downloaded
      : { copies: q.get("phone") === "here" ? { [BOOK]: "/storage/emulated/0/Documents/aIwalk/docs-book" } : {}, obsidian: true, writable: q.get("phone") !== "denied" }, default_folder: a => `/home/demo/Documents/aIwalk/${(a.repo || "").split("/").pop()}`,
    pick_folder: none, vault_link: ok("Linked"), vault_download: ok("Downloaded"), vault_update: ok("Up to date"), vault_changes: [
      { path: "L1_Sensing/Calibration_Notes.md", code: "changed", group: "changed", why: "", locked: false, big: 0 },
      { path: "System/_Management.md", code: "changed", group: "changed", why: "", locked: false, big: 0 },
      { path: "Old_Draft.md", code: "deleted", group: "changed", why: "", locked: false, big: 0 },
      { path: "L6_Clinical/recordings/session_07.mp4", code: "changed", group: "changed", why: "", locked: false, big: 84 },
      { path: "Meeting_2026_10_06.md", code: "new", group: "new", why: "", locked: false, big: 0 },
      { path: "Untitled.md", code: "new", group: "empty", why: "empty file", locked: false, big: 0 },
      { path: "notes/api-token.txt", code: "new", group: "held", why: "looks like a login token or key", locked: true, big: 0 },
      { path: "L2_Platform/Deploy.md", code: "changed", group: "held", why: "a folder you may read but not change", locked: true, big: 0 }],
    vault_incoming: q.get("incoming") === "none"
      ? [[], [{ hash: "a1b2c3d", who: "amy-chen", when: Date.now() / 1000 - 3 * 3600, what: "docs(L3): training curves for the v9 sweep (DM-AC)" }, { hash: "b2c3d4e", who: "demo", when: Date.now() / 1000 - 26 * 3600, what: "docs: notes from the phone" }]]
      : [[{ hash: "c3d4e5f", who: "bo-lin", when: Date.now() / 1000 - 40 * 60, what: "docs(L1): camera calibration checklist (CAL-BL)" }, { hash: "d4e5f6a", who: "amy-chen", when: Date.now() / 1000 - 5 * 3600, what: "fix(L3): reward table units (DM-AC)" }], []],
    vault_trash: 1, work_file: "/data/user/0/com.example.setup/work.status", qr: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#fff"/><path d="M1 1h3v3h-3zM6 1h3v3h-3zM1 6h3v3h-3zM5 5h1v1h-1zM7 7h2v2h-2z"/></svg>', vault_send: ok("Sent 3 files"), vault_fetch: ok("Smith_2020_Gait.pdf is on the phone"),
    vault_left: [["Papers/01_Gait/Smith_2020_Gait.pdf", "Papers/02_Learning_Based_Control/Peng_2018_DeepMimic.pdf", "Papers/02_Learning_Based_Control/Schumacher_2023_DEP_RL.pdf",
      ...(q.get("copy") === "small" ? ["L3_Simulation_AI/figs/training_curves_all_seeds.png", "Presentations/20260915_Lab_Meeting.pptx", "Proposals/Thesis_Draft.docx"] : [])], ["Papers"]],
    // many=1: as many shelves, papers and changed files as the real vault has, so a phone-width layout is judged on them
    ...(q.get("many") ? (() => {
      const SH = ["01_Model_Based_Control", "02_Learning_Based_Control", "03_Human_Adaptive_Control", "04_Reviews_Surveys", "05_Foundation_Methods", "06_EMG_Biosignal", "07_Simulation_Musculoskeletal", "08_Falling_Prevention", "09_Clinical_Biomechanics", "10_Gait_Health_Metrics", "11_Pioneer_Exploratory"];
      const WHO = ["Carvalho", "Peng", "Schumacher", "Haarnoja", "Winter", "Delp", "Zhang", "Collins", "Song", "Geyer"], WHAT = ["Hip_Knee_Ankle_Joint_Forces_Exo_Walking", "DeepMimic_Example_Guided_Character_Skills", "Natural_Walking_With_Musculoskeletal_Models", "Soft_Actor_Critic", "Human_In_The_Loop_Optimization_Of_Exoskeleton_Assistance"];
      const pdfs = Array.from({ length: 88 }, (_, i) => ({ path: `Papers/${SH[i % 11]}/${WHO[i % 10]}_${2012 + i % 14}_${WHAT[i % 5]}.pdf`, bytes: 400000 + (i * 733331) % 9000000, notes: i % 4 === 0 ? 1 + i % 3 : 0, here: i % 9 === 0 }));
      const dirs = ["L1_Sensing", "L3_Simulation_AI/Deep_Mimic", "L6_Clinical/Juguang_Wanhua_Collection", "System", "Project_Management"];
      const changes = Array.from({ length: 23 }, (_, i) => ({ path: `${dirs[i % 5]}/${["Calibration_Notes", "DeepMimic_Recipe_Combination_Search_EL_Summary", "Juguang_Gait_Statistics_Summary", "_Management", "Team_Access_Rollout_and_Pitfalls_Summary"][i % 5]}_${i}.md`, code: i % 7 === 0 ? "new" : "changed", group: i % 7 === 0 ? "new" : "changed", why: "", locked: false, big: 0 }));
      return { __papers: pdfs, __changes: changes };
    })() : {}),
    vault_papers: [
      { path: "Papers/01_Gait/Smith_2020_Gait.pdf", bytes: 3856579, notes: 2, here: false },
      { path: "Papers/01_Gait/Lee_2022_Exoskeleton_Assistance.pdf", bytes: 1250000, notes: 0, here: true },
      { path: "Papers/02_Learning_Based_Control/Peng_2018_DeepMimic.pdf", bytes: 9100000, notes: 5, here: false },
      { path: "Papers/02_Learning_Based_Control/Schumacher_2023_DEP_RL.pdf", bytes: 2400000, notes: 0, here: false },
      { path: "Papers/02_Learning_Based_Control/Haarnoja_2018_Soft_Actor_Critic.pdf", bytes: 880000, notes: 1, here: true }],
    vault_drop: 1, vault_open: none, sealed_state: { keyring: true, unlocked: true, yubikey_only: false }, sealed_unlock: none, sealed_lock: none, sealed_key: false, sealed_change_pin: none, sealed_new_board: true, sealed_setup_board: ok("The key is ready: hand it out."), sealed_holders: { keys: [{ fp: "3fa1c09b2e7d4410", account: "amy-chen", working: true, added_by: "amy-chen", by_app: false }, { fp: "9c02e1d7aa310b55", account: "", working: false, added_by: "amy-chen", by_app: true }], removed: 0 }, sealed_key_has_pin: false, sealed_welcome: "<h1>Welcome to sealed notes</h1><p>Preview.</p>", sealed_devices: { keys: [{ id: "hidraw8", name: "Pol Henarejos Pico Key" }, { id: "hidraw11", name: "Yubico YubiKey OTP+FIDO+CCID" }], unlocked_by: "hidraw8" }, sealed_add_key: ok("The key is on the list."), sealed_reseal: ok("The keyring is sealed for 2 keys."), obsidian_install: ok("Obsidian installed"),
    // machines
    reachable: a => Object.fromEntries((a.machines || []).map(([h]) => [h, guest && h === "heron" ? "refused" : "up"])),
    find_machine: a => !/^[a-z0-9-]{1,32}$/.test((a.name || "").trim()) ? new Error("A machine's name is lower-case letters, digits and hyphens, 1 to 32 of them.")
      : GUEST_HOSTS.includes(a.name.trim()) ? `ssh-${a.name.trim()}.example-corp.org` : new Error(`There is no machine called ${a.name.trim()}`),
    machine_status: a => Object.fromEntries((a.tunnels || []).filter(([h]) => reach(h) && STATUS[h]).map(([h]) => [h, STATUS[h]])),
    forwards: { "dragon:2": 5902 }, ssh_status: guest ? "missing" : "current", ssh_setup: ok("Connections set up"), access_login: ok("Signed in to 3 machines"),
    lab_identity: { email: `${ME}@example.com`, expires: Math.floor(Date.now() / 1000) + 20 * 3600, matches: true, missing: 0 }, lab_sign_out: none,
    // the SSH button: ?ssh=fail answers as a computer with no terminal program would
    open_ssh: a => { console.log("open_ssh", JSON.stringify(a));
      return new URLSearchParams(location.search).get("ssh") === "fail"
        ? new Error("No terminal program was found on this computer (looked for x-terminal-emulator, gnome-terminal, konsole, xfce4-terminal, kitty, alacritty, xterm). Copy the command below into a terminal.")
        : `A terminal opened: ssh ${a.user}@${(a.tunnel || "").replace(/^ssh-/, "").split(".")[0]}`; },
    open_forward: 5911, close_forward: none, open_viewer: none, desktop: ":3", update_host_tools: ok("Host tools updated"), send_files: ok("12 files, 31457280 bytes arrived in /data/emg and match"),
    repo_keys: [
      { repo: `${ORG}/trainer`, name: "trainer", used: ["/home/ntk/trainer"], urls: [`git@github-trainer:${ORG}/trainer.git`], key: true, alias: true, routed: true, registered: true, ok: true },
      { repo: `${ORG}/simulator`, name: "simulator", used: ["/home/ntk/trainer (simulator)"], urls: [`git@github.com:${ORG}/simulator.git`], key: false, alias: false, routed: false, registered: false, ok: false },
      { repo: `${ORG}/MoCap`, name: "mocap", used: ["/home/ntk/MoCap"], urls: [`git@github.com:${ORG}/MoCap.git`], key: true, alias: true, routed: false, registered: null, ok: false }],
    issue_repo_key: ok(`${ORG}/simulator: the machine now fetches and pushes with its own key`),
    // Linux pages
    phones, phone_action: ok("Done"), vm_state: { vm, disk_used_gb: 61.4, host_gb: 32, host_cpus: 16, shortcuts: [["open", "Open Windows", "Start the Windows VM and open its desktop", true], ["stop", "Shut down Windows", "Shut down the Windows VM and free its memory", false]] },
    vm_action: ok("Done"),
  };
};
