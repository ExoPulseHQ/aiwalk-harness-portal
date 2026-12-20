# The machines' side

What runs on a team machine so people reach it through Cloudflare, and the scripts that set it up. Everything here
is run on the machine itself; the scripts that change the system need sudo and say what they will do first.

## What starts by itself when a machine restarts

| What | How it starts | Set up by |
|---|---|---|
| The Cloudflare tunnel (`cloudflared`) | systemd service `cloudflared.service`, enabled, restarts itself when it fails, waits for the network | `install-host.sh` |
| The firewall (`ufw`) | systemd service `ufw.service`, enabled; where `netfilter-persistent` is also enabled, `ufw` waits for it (a drop-in in `/etc/systemd/system/ufw.service.d/`) | `lockdown.sh` |
| The status page (`exo-status.py` on 127.0.0.1:9101) | the account's crontab, an `@reboot` line | `install-host.sh` |
| SSH (`sshd`) with the certificate rules | the system's own service; the rules are a file in `/etc/ssh/sshd_config.d/` | `ssh-cert.sh`, `ssh-password-off.sh` |
| VNC desktops | not at boot unless the machine has a VNC service; the app starts them on request | `exo-desktop`, `lockdown.sh` |

The tunnel is the only way in. It makes an outgoing connection from the machine to Cloudflare, so no port is open
to the outside; if it is not running, nobody reaches the machine and someone has to sit at it.

## The scripts, in the order a new machine gets them

1. `install-host.sh` (sudo): installs `cloudflared` as a system service with the machine's tunnel token, the status
   page, and the tools below into the account's `~/.local/bin`. Reruns cleanly; on a machine already behind the
   tunnel it leaves the service alone.
2. `ssh-cert.sh` (sudo): the account takes a short-lived SSH certificate signed by Cloudflare Access, and no other
   account takes any certificate. The machine's CA public key is kept in `ca/<machine>.pub`.
3. `lockdown.sh` (sudo): the firewall refuses every new connection from outside except SSH from the other
   registered machines; VNC listens on the machine alone. Prints what it will change and asks first.
4. `ssh-password-off.sh` (sudo): password sign-in over SSH off, once certificates are known to work. Only on
   monkey so far.

## The tools the app and the vault plugin call (no sudo)

- `exo-status.py`: what the machine has and how busy it is, for the app's Machines page.
- `exo-desktop`: start, list and stop VNC desktops.
- `exo-term`: terminal sessions that outlive the connection (`aiwalk-setup ssh --session`).
- `exo`: the vault plugin's Sync code page: the repos on the machine, their worktrees, commit and push.
  `exo send` has one team machine copy a folder straight to another over the team's own network (below).
- `exo train preflight|launch|stop|list|watch`: a training starts only when RAM and GPU memory have room for it, runs in a
  systemd user scope with its own memory limit, and stops with all its workers; the vault's training hook denies an
  ssh `python -m deprl.main` on a lab machine and points at `exo train launch` (since 2026-11-27, when horse ran out
  of memory). `launch` needs the account's user systemd with lingering on. It records who started the run (`--by`,
  `--session`) in `~/.local/state/exo/train/<unit>.json`, and where the kernel does not enforce the memory limit (ox,
  cgroup v1) starts a detached watchdog that kills that run's process group past it. `watch` reports RAM and each GPU
  on two levels (available below 20% warn, below 10% alert; `--min-free-gb` is an absolute floor), the runs' units and
  whether one was killed (by the limit or the OOM killer); exit 1 on alert.

Each has a `VERSION`; the app's Machines page compares it with its own copy and offers **Update host tools**.
`test_exo.py` checks `exo code`, `test_exo_train.py` checks `exo train`.

## Sending files from one machine to another

The first machine copies to the second with rsync directly, so the files do not go out through Cloudflare and back.
It is asked for from the person's own computer: **Send files** on a machine's card in the app's Machines page, or

```
aiwalk-setup --send goat:~/emg_data/data/S02_x rabbit:emg_data/data/     # [account@]MACHINE:PATH, then where it goes
```

The app carries `exo` and runs its part on both machines, so their installed host tools need not be current. With
plain OpenSSH and Python instead of the app: `python3 hosts/exo send ACCOUNT@MACHINE:PATH ACCOUNT@MACHINE:DEST`.

It signs in to both machines the usual way (through Cloudflare, as the person) and sets up a key for this one transfer:

1. `send-offer` on the first machine makes the key. The private half stays there.
2. `send-accept` on the second adds one line to `~/.ssh/authorized_keys`: that key, from the first machine's address
   only, to write into DEST only (`rrsync -wo`), until it expires (`--minutes`, 60 unless said). It answers with its
   address and host key.
3. `send-run` on the first machine copies, accepting only that host key, and compares every file by checksum.
4. `send-done` on both removes the key and the line, whether the copy worked or not.

Whoever may sign in to both machines may send. No agent is forwarded, no machine keeps a key for another, and the
address is never typed. DEST may not be the home folder or a hidden folder in it. A folder that holds a login token or
key is refused. The first machine adds a line (id, from, to, files, bytes) to `~/.local/state/exo/send.log`; who asked
is in sshd's log on both machines. A copy that outlasts the key keeps running; starting it again needs a new send.
The second machine needs `rrsync` (it comes with rsync 3.2.4 and later), and its
firewall must let the sending machine reach port 22: `lockdown.sh` on both.

## Checking a machine after a restart

```
systemctl is-active cloudflared ufw        # both: active
systemctl is-failed ufw                    # active (not: failed)
ss -ltn | grep 127.0.0.1:9101              # the status page
```

`ufw` failed with `Chain 'ufw-logging-deny' does not exist` means something else loaded firewall rules at the
same moment (see `lockdown.sh`); the machine then has no network at all until `ufw` is started again.
