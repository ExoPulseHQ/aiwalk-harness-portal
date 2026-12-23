#!/usr/bin/env python3
"""Writes THIRD_PARTY_LICENSES at the top of the repository: every Rust library the builds contain (name, version,
licence, where it comes from) and the text of each licence file those libraries ship, each text once with the
libraries it belongs to. Run it after Cargo.lock changes: python3 desktop/third_party.py
The app shows the file under Other people's work; a test (legal.rs) fails when it no longer matches Cargo.lock."""
import hashlib, json, pathlib, re, subprocess

root = pathlib.Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=root))
ours = set(meta["workspace_members"])
pkgs = sorted((p for p in meta["packages"] if p["id"] not in ours), key=lambda p: (p["name"].lower(), p["version"]))
IS_LICENCE = re.compile(r"^(licen[cs]e|copying|notice|unlicense|copyright)", re.I)

texts = {}   # the text's hash: [the text, the libraries it came with]
bare = []    # libraries that ship no licence file: the licence named in their manifest stands
for p in pkgs:
    name, found = f'{p["name"]} {p["version"]}', False
    for f in sorted(pathlib.Path(p["manifest_path"]).parent.iterdir()):
        if f.is_file() and IS_LICENCE.match(f.name):
            text = f.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
            key = hashlib.sha256(re.sub(r"\s+", " ", text).encode()).hexdigest()
            texts.setdefault(key, [text, []])[1].append(name)
            found = True
    if not found: bare.append(name)

out = ["Other people's work inside aIwalk Harness Portal: the Rust libraries",
       "Written by desktop/third_party.py from Cargo.lock. The other components are in the file NOTICE.", "",
       f"{len(pkgs)} libraries", ""]
for p in pkgs:
    out.append(f'{p["name"]} {p["version"]}  |  {p.get("license") or "see its licence file"}  |  {p.get("repository") or "https://crates.io/crates/" + p["name"]}')
if bare:
    out += ["", "These ship no licence file of their own; the licence named beside them above is the whole of it:", ", ".join(bare)]
for text, names in sorted(texts.values(), key=lambda t: (-len(t[1]), t[0])):
    out += ["", "=" * 100, "This text comes with: " + ", ".join(dict.fromkeys(names)), "=" * 100, "", text]
(root / "THIRD_PARTY_LICENSES").write_text("\n".join(out) + "\n", encoding="utf-8")
print(f"{len(pkgs)} libraries, {len(texts)} licence texts, {len(bare)} without a file")
