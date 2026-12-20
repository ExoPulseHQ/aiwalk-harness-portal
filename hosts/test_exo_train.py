"""Checks `exo train`: the preflight decision, reading a training yaml with and without PyYAML, the run states, the
memory levels, the run registry and the software memory watchdog `watch` and `launch` use. No GPU, SCONE or systemd needed. Run: python3 hosts/test_exo_train.py"""
import builtins, json, os, signal, subprocess, sys, tempfile, time, types
from importlib.machinery import SourceFileLoader

HERE = os.path.dirname(os.path.abspath(__file__))
exo = SourceFileLoader("exo", f"{HERE}/exo").load_module()
MEM = {"MemTotal": 31.3, "MemAvailable": 25.0}


def check(mem=MEM, gpu=((0, 7.0, 8.0),), load=1.0, ncpu=16, runs=1, gb=7.3, gpu_gb=1.0, cpus=6, margin=4, pending=0.0, strict=False):
    return exo.check(mem, list(gpu), load, ncpu, runs, gb, gpu_gb, cpus, margin, pending, strict)


# fits: two runs on a mostly free machine
ok, reasons, warnings, _ = check(runs=2)
assert ok and not reasons and not warnings, reasons
# horse at 07:46 on 2026-11-27: 1 GB available while two runs were going; a third is refused
ok, reasons, _, _ = check(mem={"MemTotal": 31.3, "MemAvailable": 1.0}, load=5.0)
assert not ok and reasons[0].startswith("RAM"), reasons
# a seed loop: the run started a minute ago will still take 6 GB
assert check(mem={"MemTotal": 31.3, "MemAvailable": 15.0}, gb=6.2)[0]
ok, reasons, _, _ = check(mem={"MemTotal": 31.3, "MemAvailable": 15.0}, gb=6.2, pending=6.0)
assert not ok and "still to come" in reasons[0], reasons
# more than half the RAM is refused even when it is free
ok, reasons, _, _ = check(mem={"MemTotal": 31.3, "MemAvailable": 30.0}, gpu=(), runs=3, cpus=4)
assert not ok and "half" in reasons[0], reasons
# parallel: 20 on 16 CPUs: a warning, refused only with --strict-cpu
ok, reasons, warnings, _ = check(gb=5.0, cpus=21)
assert ok and not reasons and warnings[0].startswith("CPU"), (reasons, warnings)
ok, reasons, _, _ = check(gb=5.0, cpus=21, strict=True)
assert not ok and reasons[0].startswith("CPU"), reasons
# GPU memory
ok, reasons, _, _ = check(gpu=((0, 0.5, 16.0),), gb=5)
assert not ok and reasons[0].startswith("GPU"), reasons

with tempfile.TemporaryDirectory() as t:
    # the training yaml, with PyYAML and with the line reader a python without it falls back to
    cfg = f"{t}/c.yaml"
    open(cfg, "w").write("tonic:\n  name: 'h2190_walk s0'\n  parallel: 5   # envs\n  sequential: 40\nenv_args:\n  parallel: 99\n")
    real_import = builtins.__import__
    def no_yaml(name, *a, **k):
        if name == "yaml":
            raise ImportError(name)
        return real_import(name, *a, **k)
    builtins.__import__ = no_yaml
    try:
        assert exo.tonic_config(cfg) == (5, "h2190_walk s0"), exo.tonic_config(cfg)
    finally:
        builtins.__import__ = real_import
    try:
        import yaml  # noqa: F401
        assert exo.tonic_config(cfg) == (5, "h2190_walk s0"), exo.tonic_config(cfg)
    except ImportError:
        pass
    gb, cpus = exo.per_run_from_config(cfg)
    assert abs(gb - (exo.MAIN_GB + 5 * exo.WORKER_GB)) < 1e-9 and cpus == 6

    # run states
    trainer = "deprl.custom_trainer.Trainer(steps=int(2e7), epoch_steps=int(2e5), save_steps=int(1e6))"
    def run_dir(base, steps, trainer, age_min):
        d = f"{t}/{base}/myrun/261127.000000.ModelHexis"
        os.makedirs(d)
        open(f"{d}/log.csv", "w").write(f"train/steps,x\n{steps},1\n")
        open(f"{d}/config.yaml", "w").write(f"  trainer: {trainer}\n")
        old = time.time() - age_min * 60
        os.utime(f"{d}/log.csv", (old, old))
        return f"{t}/{base}/myrun"
    assert exo.run_status(run_dir("a", 1e6, trainer, 5), 30)["state"] == "running"
    assert exo.run_status(run_dir("b", 1e6, trainer, 45), 30)["state"] == "stale"
    assert exo.run_status(run_dir("c", 2e7, trainer, 300), 30)["state"] == "finished"
    assert exo.run_status(f"{t}/missing", 30)["state"] == "no-log"
    os.makedirs(f"{t}/young")
    assert exo.run_status(f"{t}/young", 30, grace_min=20)["state"] == "starting"
    # steps= is the total, not epoch_steps=
    st = exo.run_status(run_dir("d", 4e5, "Trainer(epoch_steps=int(2e5), steps=int(2e7))", 45), 30)
    assert st["total"] == 2e7 and st["state"] == "stale", st

# stop touches only the scopes launch made
try:
    exo.stop("gnome-terminal.scope"); raise AssertionError("stopped a scope launch did not make")
except exo.Refuse:
    pass

# ---- levels: below 20% warn, below 10% alert (exactly the threshold is still the better level), floor in GB
L = lambda avail, total=100.0, floor=None: exo.level_of(avail, total, 20, 10, floor)[0]
assert (L(20.0), L(19.9), L(10.0), L(9.9)) == ("ok", "warn", "warn", "alert"), (L(20.0), L(19.9), L(10.0), L(9.9))
assert L(5.0, 31.3, floor=4) == "warn" and L(3.9, 31.3, floor=4) == "alert"   # 3.9 GB of 31 GB is 12%: only the floor makes it alert
assert L(15.0, 100.0, floor=16) == "alert"
assert exo.worst(["ok", "warn", "ok"]) == "warn" and exo.worst(["warn", "alert"]) == "alert" and exo.worst([]) == "ok"

def assess(avail=25.0, total=31.3, gpu=((0, 7.0, 8.0),), runs=(), units=(), events=(), **kw):
    return exo.assess({"MemTotal": total, "MemAvailable": avail}, list(gpu), list(runs), list(units), None if events is None else list(events), **kw)

r = assess()
assert r["level"] == "ok" and r["ok"] and not r["alerts"] and not r["warnings"]
assert set(r) == {"ok", "level", "ram", "gpus", "alerts", "warnings", "runs", "units", "kernel"}
assert set(r["ram"]) == {"total_gb", "available_gb", "available_pct", "level"} and set(r["gpus"][0]) == {"index", "free_gb", "total_gb", "free_pct", "level"}
# RAM warn, GPU each its own level, worst wins
r = assess(avail=5.0, gpu=((0, 7.0, 8.0), (1, 1.0, 8.0), (2, 0.5, 8.0)))
assert [g["level"] for g in r["gpus"]] == ["ok", "warn", "alert"] and r["ram"]["level"] == "warn", r
assert r["level"] == "alert" and not r["ok"] and any(a.startswith("GPU 2") for a in r["alerts"]) and any(w.startswith("GPU 1") for w in r["warnings"])
r = assess(avail=5.0)
assert r["level"] == "warn" and r["ok"] and r["warnings"] and not r["alerts"]
assert assess(avail=3.9, total=100.0)["level"] == "alert"   # 3.9 % of the machine
assert assess(avail=3.9, total=31.3 * 4)["level"] == "alert" and assess(avail=3.9)["level"] == "alert"   # under the 4 GB floor
assert assess(gpu=())["gpus"] == []
# stale run, journal unreadable (warning only), kernel OOM line, a killed unit
assert assess(runs=[{"run": "x", "state": "stale"}])["level"] == "alert"
assert assess(runs=[{"run": "x", "state": "running"}, {"run": "y", "state": "finished"}])["level"] == "ok"
r = assess(events=None)
assert r["level"] == "ok" and r["kernel"] is None and "unavailable" in r["warnings"][0]
assert assess(events=["x Killed process 5"])["level"] == "alert"
u = {"unit": "deprl-a-1.scope", "active": False, "by": "x", "session": "", "memory_max_gb": 8, "limit": "software", "killed": "memory limit"}
assert assess(units=[u])["level"] == "alert" and assess(units=[{**u, "killed": None}])["level"] == "ok"

# ---- unit report: ended vs killed by the limit vs killed by the OOM killer
e = {"unit": "deprl-a-1.scope", "pid": 4242, "by": "ann", "session": "s1", "memory_max_gb": 8, "limit": "cgroup"}
oom = ["2026-12-20T10:00:00 kernel: Memory cgroup out of memory: Killed process 4242 (python) total-vm:1kB"]
assert exo.unit_report(e, True, ["x Killed process 4242 (python)"])["killed"] is None   # still active, global line: not reported
assert exo.unit_report(e, False, [])["killed"] is None                       # ended on its own
assert exo.unit_report(e, False, ["x Killed process 4242 (python)"])["killed"] == "oom"
assert exo.unit_report(e, False, oom)["killed"] == "memory limit"            # the memcg pid line of a registered run
assert exo.unit_report(e, False, ["Killed process 42420 (python)"])["killed"] is None   # another pid
assert exo.unit_report({**e, "killed": "memory limit"}, False, None)["killed"] == "memory limit"
assert exo.unit_report({"unit": "deprl-z.scope"}, False, None) == {"unit": "deprl-z.scope", "active": False, "by": "", "session": "",
                                                                    "memory_max_gb": None, "limit": None, "killed": None, "left": None}

# ---- kernel lines (a horse memcg event is three lines; the oom_memcg is past column 200), measured 2026-12-20
U = "deprl-tgtest-1220120000-543600.scope"
pad = "mems_allowed=0,cpuset=user.slice,"
EV = [f"2026-12-20T12:00:01+0800 horse kernel: python3 invoked oom-killer: gfp_mask=0xcc0(GFP_KERNEL), order=0, oom_score_adj=0",
      f"2026-12-20T12:00:01+0800 horse kernel: oom-kill:constraint=CONSTRAINT_MEMCG,nodemask=(null),{pad}oom_memcg=/user.slice/user-1000.slice/user@1000.service/app.slice/{U},task_memcg=/user.slice/user-1000.slice/user@1000.service/app.slice/{U},task=python3,pid=543688,uid=1000",
      "2026-12-20T12:00:01+0800 horse kernel: Memory cgroup out of memory: Killed process 543688 (python3) total-vm:9000kB, anon-rss:8000kB"]
assert len(EV[1]) > 200 and U in EV[1][200:]
ue = {"unit": U, "pid": 543688, "limit": "cgroup"}
hits, other, machine = exo.classify_kernel(EV, [ue])
assert hits == {U: 1} and other == 0 and machine == [], (hits, other, machine)
# another memcg (some other service) -> counted apart; global OOM and Xid -> machine
EV_OTHER = [EV[1].replace(U, "docker-abc.scope")]
assert exo.classify_kernel(EV_OTHER, [ue]) == ({}, 1, [])
GLOBAL = ["x kernel: oom-kill:constraint=CONSTRAINT_NONE,nodemask=(null),cpuset=/,mems_allowed=0,task=python3,pid=77,uid=1", "x kernel: Out of memory: Killed process 77 (python3) total-vm:1kB", "x kernel: NVRM: Xid (PCI:0000:01:00): 79, GPU has fallen off the bus"]
assert exo.classify_kernel(GLOBAL, [ue]) == ({}, 0, GLOBAL)
# the unit report: a memcg kill is "memory limit" even while the scope is still active, with the leftover count in the alert
rep = exo.unit_report(ue, True, EV, left=3)
assert rep["killed"] == "memory limit" and rep["left"] == 3
r = assess(units=[rep], events=EV)
assert r["level"] == "alert" and r["alerts"] == [f"{U}: main process killed (memory limit), 3 processes still in the scope"], r["alerts"]
assert all(len(l) <= 200 for l in r["kernel"])
# the run's own limit working is not a machine alert: unit gone -> its alert only; other memcg -> warning only
rep = exo.unit_report(ue, False, EV)
r = assess(units=[rep], events=EV)
assert r["alerts"] == [f"{U}: killed (memory limit)"], r["alerts"]
r = assess(events=EV_OTHER)
assert r["level"] == "ok" and r["alerts"] == [] and any("memory-cgroup" in w for w in r["warnings"]), r
assert assess(events=EV)["alerts"] == [] and assess(events=EV)["level"] == "ok"   # unit not followed: only a warning
r = assess(events=GLOBAL)
assert r["level"] == "alert" and len(r["alerts"]) == 1 and "3 kernel" in r["alerts"][0]

# ---- registry and unit selection, in a throwaway HOME
with tempfile.TemporaryDirectory() as t:
    home = os.environ.get("HOME"); os.environ["HOME"] = t
    try:
        assert exo.reg_list() == [] and exo.reg_read("deprl-nope.scope") is None
        now = exo.datetime.now().astimezone()
        iso = lambda days: (now - exo.timedelta(days=days)).isoformat(timespec="seconds")
        def entry(name, days, session="", by="ann"):
            return {"unit": f"deprl-{name}.scope", "by": by, "session": session, "config": "c.yaml", "log": f"{t}/{name}.log", "repo": t,
                    "memory_max_gb": 8.0, "limit": "cgroup", "pid": 100, "started": iso(days)}
        for en in (entry("old", 10, "s1"), entry("mid", 2, "s1"), entry("new", 0.1, "s2", "bob")):
            exo.reg_write(en)
        assert os.path.exists(f"{t}/.local/state/exo/train/deprl-new.scope.json")
        assert exo.reg_read("deprl-new.scope")["by"] == "bob"
        open(f"{t}/.local/state/exo/train/broken.json", "w").write("{not json")   # skipped, not fatal
        names = lambda es: [x["unit"] for x in es]
        allr = exo.reg_list()
        assert names(allr) == ["deprl-new.scope", "deprl-mid.scope", "deprl-old.scope"]   # newest first
        assert names(exo.select_units(allr)) == ["deprl-new.scope", "deprl-mid.scope"]    # the last 7 days
        assert names(exo.select_units(allr, session="s1")) == ["deprl-mid.scope", "deprl-old.scope"]   # --session, any age
        assert names(exo.select_units(allr, units=["deprl-old", "deprl-ghost.scope"], session="s2")) == ["deprl-old.scope", "deprl-ghost.scope"]   # --units wins
        assert exo.select_units(allr, units=["deprl-ghost"])[0] == {"unit": "deprl-ghost.scope"}
        exo.reg_update("deprl-mid.scope", killed="memory limit")
        assert exo.reg_read("deprl-mid.scope")["killed"] == "memory limit" and exo.reg_read("deprl-mid.scope")["by"] == "ann"
        exo.reg_update("deprl-ghost.scope", killed="x")   # unknown unit: nothing created
        assert exo.reg_read("deprl-ghost.scope") is None
        # list shows active (systemctl is absent or says no here) and every entry
        a = types.SimpleNamespace(session=None)
        assert [x["unit"] for x in exo.list_runs(a)["units"]] == names(allr) and not any(x["active"] for x in exo.list_runs(a)["units"])

        # ---- cgroup2 enforcement check, on a fake /proc and /sys/fs/cgroup
        os.makedirs(f"{t}/proc/7"); os.makedirs(f"{t}/cg/user.slice/run.scope"); os.makedirs(f"{t}/cg/user.slice/free.scope")
        open(f"{t}/proc/7/cgroup", "w").write("0::/user.slice/run.scope\n")
        chk = lambda: exo.cgroup_enforced(7, f"{t}/proc", f"{t}/cg")
        assert not chk()                                                          # no memory.max: no memory delegation
        open(f"{t}/cg/user.slice/run.scope/memory.max", "w").write("max\n"); assert not chk()
        open(f"{t}/cg/user.slice/run.scope/memory.max", "w").write("8589934592\n"); assert chk()
        open(f"{t}/proc/7/cgroup", "w").write("12:memory:/user.slice\n1:name=systemd:/user.slice\n"); assert not chk()   # cgroup v1 (ox)
        assert not exo.cgroup_enforced(99999, f"{t}/proc", f"{t}/cg")

        # ---- memory.oom.group: the path comes from /proc/<pid>/cgroup; written best effort
        open(f"{t}/proc/7/cgroup", "w").write("0::/user.slice/run.scope\n")
        assert exo.oom_group_file(7, f"{t}/proc", f"{t}/cg") is None and not exo.enable_oom_group(7, f"{t}/proc", f"{t}/cg")   # no such file
        og = f"{t}/cg/user.slice/run.scope/memory.oom.group"; open(og, "w").write("0\n")
        assert exo.oom_group_file(7, f"{t}/proc", f"{t}/cg") == og
        assert exo.enable_oom_group(7, f"{t}/proc", f"{t}/cg") and open(og).read().strip() == "1"
        os.chmod(og, 0o444)
        if os.getuid():   # root ignores the mode
            assert not exo.enable_oom_group(7, f"{t}/proc", f"{t}/cg")   # not writable: False, no exception
        os.chmod(og, 0o644)
        open(f"{t}/proc/7/cgroup", "w").write("12:memory:/user.slice\n"); assert exo.oom_group_file(7, f"{t}/proc", f"{t}/cg") is None   # v1

        # ---- the watchdog really kills a small process group past its limit, and only that group
        for bad in (0, 1, os.getpgrp()):
            try:
                exo.limit_guard("deprl-x.scope", bad, 1); raise AssertionError(f"accepted group {bad}")
            except exo.Refuse:
                pass
        hog = "import subprocess, sys, time\nsubprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])\nx = b'x' * (150 * 1024 * 1024)\ntime.sleep(60)"
        bystander = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])   # same session as the test, other group
        p = subprocess.Popen([sys.executable, "-c", hog], start_new_session=True)
        en = entry("hog", 0); en["pid"] = p.pid; exo.reg_write(en)
        time.sleep(1.0)   # let it allocate
        t0 = time.time()
        res = exo.limit_guard("deprl-hog.scope", p.pid, 60 * 1024 * 1024, interval=0.2)
        assert res["killed"] == "memory limit" and time.time() - t0 < 20, res
        assert p.wait(timeout=10) == -signal.SIGKILL
        assert exo.group_rss(p.pid)[1] == 0                                        # the child went with it
        assert bystander.poll() is None                                            # nothing outside the group was touched
        bystander.kill(); bystander.wait()
        rec = exo.reg_read("deprl-hog.scope")
        assert rec["killed"] == "memory limit" and rec["killed_at"] and rec["by"] == "ann"
        assert "memory limit" in open(f"{t}/hog.log").read()
        # a group that ends by itself: the watchdog just returns
        q = subprocess.Popen([sys.executable, "-c", "pass"], start_new_session=True); q.wait()
        assert exo.limit_guard("deprl-hog.scope", q.pid, 1, interval=0.1)["killed"] is None
        # through the command line, with a unit that is not a launch's: refused
        r = subprocess.run([sys.executable, f"{HERE}/exo", "train", "_limit", "gnome-terminal.scope", "5", "1"], capture_output=True, text=True)
        assert r.returncode == 1 and '"ok": false' in r.stdout, r.stdout
    finally:
        os.environ["HOME"] = home

# `watch` with no arguments prints one JSON object with the spec's fields
r = subprocess.run([sys.executable, f"{HERE}/exo", "train", "watch"], capture_output=True, text=True, env={**os.environ, "HOME": tempfile.mkdtemp()})
w = json.loads(r.stdout)
assert {"host", "time", "ok", "level", "ram", "gpus", "alerts", "warnings", "runs", "units", "kernel"} <= set(w) and r.returncode == (0 if w["ok"] else 1)
print("exo train: ok")
