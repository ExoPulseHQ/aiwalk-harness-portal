//! Cloudflare Access done by the app itself, so the phone (which cannot run cloudflared) reaches the machines too.
//! The sign-in is still cloudflared's: this reads the token files it keeps in ~/.cloudflared, so both work side by
//! side, and writes the SSH certificate where cloudflared's ssh-gen would. Requests follow cloudflared's own
//! (packages token, sshgen, carrier). Tokens are never printed or logged; errors name the host, not the token.
//!
//! Only the team's own hostnames and Access organisation are accepted: a token goes to nothing else, and an answer
//! that claims another organisation is refused rather than trusted.

use crate::home;
use serde_json::Value;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// The team's zone, enrol application and Access organisation come from aiwalk.config.json (config.rs).
pub(crate) fn zone() -> &'static str { &crate::config::get().cloudflare.zone }
/// The Access application with no machine behind it, open to anyone who signs in with GitHub. Signing in to it is
/// how Cloudflare comes to know a person (their email, their GitHub number) before any machine lets them in, so an
/// owner's app can read the address a machine will know them by instead of asking for it.
pub(crate) fn enroll() -> &'static str { &crate::config::get().cloudflare.enroll }
pub(crate) fn team() -> &'static str { &crate::config::get().cloudflare.team }

fn dir() -> PathBuf { home().join(".cloudflared") }
fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }

/// Redirects are not followed: a redirect from Access means "sign in", and following it would carry the token on.
fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0)
        .timeout_global(Some(Duration::from_secs(20))).build().into())
}

fn b64url(s: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(s.trim_end_matches('=')).ok()
}

/// A JWT's claims, without checking its signature (the caller decides whether that matters).
fn claims(jwt: &str) -> Option<Value> {
    let p: Vec<&str> = jwt.trim().split('.').collect();
    if p.len() != 3 { return None }
    serde_json::from_slice(&b64url(p[1])?).ok()
}

/// One of the team's hostnames, lower-cased; anything else (another domain, a port, a path, odd characters) is refused.
fn team_host(h: &str) -> Result<String, String> {
    let h = h.trim().to_ascii_lowercase();
    let clean = !h.is_empty() && h.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-') && !h.contains("..");
    if clean && h.ends_with(zone()) && h.len() > zone().len() { Ok(h) } else { Err(format!("{h} is not one of the team's machines")) }
}

// ---------------------------------------------------------------- a. the application token

/// Which Access application guards a hostname. status-<name> and ssh-<name> share one, so the token file is named
/// after the application, not the hostname asked for; Access says which, in a metadata token it signs.
struct App { aud: String, app_host: String }

fn app_info(host: &str) -> Result<App, String> {
    let req = ureq::http::Request::builder().method("HEAD").uri(format!("https://{host}/"))
        .header("cf-access-metadata-request", "true").header("User-Agent", "aiwalk-system-setup")
        .body(()).map_err(|e| e.to_string())?;
    let resp = agent().run(req).map_err(|e| format!("{host} did not answer: {e}"))?;
    let jwt = resp.headers().get("cf-access-metadata").and_then(|v| v.to_str().ok())
        .ok_or_else(|| format!("{host} is not behind Cloudflare Access"))?.to_string();
    let c = verified(&jwt)?;
    app_from(&c, host, now())
}

/// The application named by verified metadata claims, after the checks cloudflared makes, plus the team's own.
fn app_from(c: &Value, host: &str, now: i64) -> Result<App, String> {
    let s = |k: &str| c[k].as_str().unwrap_or_default().to_ascii_lowercase();
    if s("hostname") != host || s("type") != "match" { return Err(format!("Access answered for another hostname than {host}")) }
    if s("auth_domain") != team() { return Err(format!("{host} is guarded by another Access organisation than {}", team())) }
    let iat = c["iat"].as_i64().unwrap_or(0);
    // Cloudflare stamps its answer with the time it was made; a day either way is taken. Five minutes into the
    // future was the limit before, which stopped every sign-in on a computer whose clock is hours behind (a Windows
    // that shares its disk with Linux reads it eight hours off in Taiwan) before any address was made to open.
    // The answer is signed, and what it is used for is only where the browser is sent.
    if (iat - now).abs() > 24 * 3600 {
        return Err(format!("This computer's clock is more than a day {}, so the sign-in cannot start. Set the time automatically in the system's date and time settings, then try again", if iat > now { "behind" } else { "ahead" }))
    }
    let app_host = if s("app_hostname").is_empty() { host.to_string() } else { team_host(&s("app_hostname"))? };
    let aud = s("aud");
    if aud.is_empty() || !aud.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("Access named no application".into()) }
    Ok(App { aud, app_host })
}

/// Whether `host` is one of the team's Access applications, by the same signed metadata request a sign-in starts
/// with. Ok(false) when Cloudflare answers but not for it (or no such hostname exists); Err when Cloudflare itself
/// cannot be reached, so an offline computer is not told the machine does not exist.
pub fn is_team_app(host: &str) -> Result<bool, String> {
    let host = team_host(host)?;
    if app_info(&host).is_ok() { return Ok(true) }
    agent().get(format!("https://{}/cdn-cgi/access/certs", team())).call().map(|_| false).map_err(|e| format!("Cloudflare did not answer: {e}"))
}

/// The claims of a token signed by the team's Access organisation (RS256, keys from its certs page, kept for the
/// app's life and fetched again once when a key is not among them).
fn verified(jwt: &str) -> Result<Value, String> {
    static KEYS: Mutex<Option<Value>> = Mutex::new(None);
    let p: Vec<&str> = jwt.split('.').collect();
    let bad = || "Access's answer is not a signed token".to_string();
    if p.len() != 3 { return Err(bad()) }
    let header: Value = serde_json::from_slice(&b64url(p[0]).ok_or_else(bad)?).map_err(|_| bad())?;
    if header["alg"] != "RS256" { return Err(bad()) }
    let kid = header["kid"].as_str().ok_or_else(bad)?;
    let sig = b64url(p[2]).ok_or_else(bad)?;
    let find = |keys: &Value| keys["keys"].as_array().and_then(|ks| ks.iter().find(|k| k["kid"] == kid && k["kty"] == "RSA").cloned());
    let mut kept = KEYS.lock().unwrap();
    let key = match kept.as_ref().and_then(find) {
        Some(k) => k,
        None => {
            let mut resp = agent().get(format!("https://{}/cdn-cgi/access/certs", team())).call().map_err(|e| format!("Access did not answer: {e}"))?;
            let keys: Value = serde_json::from_str(&resp.body_mut().read_to_string().map_err(|e| e.to_string())?).map_err(|_| "Access's keys are not readable")?;
            let k = find(&keys).ok_or("Access's answer is signed with a key Access does not list")?;
            *kept = Some(keys);
            k
        }
    };
    let (n, e) = (b64url(key["n"].as_str().unwrap_or_default()).ok_or_else(bad)?, b64url(key["e"].as_str().unwrap_or_default()).ok_or_else(bad)?);
    ring::signature::RsaPublicKeyComponents { n: &n, e: &e }
        .verify(&ring::signature::RSA_PKCS1_2048_8192_SHA256, format!("{}.{}", p[0], p[1]).as_bytes(), &sig)
        .map_err(|_| "Access's answer does not carry Access's signature")?;
    serde_json::from_slice(&b64url(p[1]).ok_or_else(bad)?).map_err(|_| bad())
}

/// cloudflared's name for an application's token file: <app hostname>-<aud>-token.
fn token_file(app: &App) -> String { format!("{}-{}-token", app.app_host, app.aud) }

/// A kept token is usable while it is for this application and has more than a minute left; the minute keeps a
/// connection from starting on a token about to run out.
fn usable(jwt: &str, aud: &str, host: &str, now: i64) -> Result<(), String> {
    let c = claims(jwt).ok_or_else(|| format!("The Cloudflare sign-in kept for {host} is not readable; sign in again"))?;
    let auds: Vec<&str> = match &c["aud"] { Value::String(s) => vec![s.as_str()], Value::Array(a) => a.iter().filter_map(Value::as_str).collect(), _ => vec![] };
    if !auds.contains(&aud) { return Err(format!("The Cloudflare sign-in kept for {host} belongs to another application; sign in again")) }
    if c["iss"].as_str() != Some(&format!("https://{}", team())) { return Err(format!("The Cloudflare sign-in kept for {host} is from another organisation")) }
    if c["exp"].as_i64().unwrap_or(0) <= now + 60 { return Err(format!("The Cloudflare sign-in for {host} has run out; sign in again")) }
    Ok(())
}

/// The signed-in person's Access token for `host`, from the file cloudflared keeps. Never printed or logged.
pub fn token(host: &str) -> Result<String, String> {
    let host = team_host(host)?;
    let app = app_info(&host)?;
    let jwt = std::fs::read_to_string(dir().join(token_file(&app)))
        .map_err(|_| format!("This computer has no Cloudflare sign-in for {host}; sign in from the app first"))?;
    usable(&jwt, &app.aud, &host, now())?;
    Ok(jwt.trim().to_string())
}

/// Whether the team sign-in kept here (the org token, which every machine's token is traded from) is still good.
fn team_sign_in_alive(now: i64) -> bool {
    std::fs::read_to_string(dir().join(format!("{}-org-token", team()))).ok().and_then(|t| claims(&t))
        .is_some_and(|c| c["exp"].as_i64().unwrap_or(0) > now + 60)
}

/// Whether to ask the person to sign in again now: only when the team sign-in itself has run out (a machine that
/// does not let this person in must not open a browser), on a computer with a screen, and not within ten minutes of
/// the last time, so a script that keeps trying ssh opens one page, not twenty.
fn should_ask(team_alive: bool, has_screen: bool, since_last: Option<Duration>) -> bool {
    !team_alive && has_screen && since_last.is_none_or(|d| d >= Duration::from_secs(600))
}

/// The token for a connection ssh is making: the one kept, else the team sign-in traded for a new one without a
/// word. When the team sign-in has run out too, nobody is in front of the app to see it, so the app says so itself:
/// a desktop notification, and the browser sign-in opened by a separate process (ssh fails now, it does not wait;
/// the next connection finds the new sign-in).
fn token_for_ssh(host: &str) -> Result<String, String> {
    let host = team_host(host)?;
    let kept = token(&host);
    if kept.is_ok() { return kept }
    if app_info(&host).is_ok_and(|a| exchange(&host, &a).is_ok()) { return token(&host) }
    let stamp = dir().join("asked-to-sign-in");
    let since = std::fs::metadata(&stamp).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    let screen = !cfg!(all(unix, not(target_os = "macos"))) || ["DISPLAY", "WAYLAND_DISPLAY"].iter().any(|v| std::env::var_os(v).is_some_and(|x| !x.is_empty()));
    let ran_out = !team_sign_in_alive(now());
    if should_ask(!ran_out, screen, since) {
        let _ = std::fs::create_dir_all(dir()).and_then(|_| std::fs::write(&stamp, ""));
        use std::process::Stdio;   // ssh reads this process's stdout as the connection: nothing started here may write there
        let text = "Your sign-in to the team's machines has run out. A browser page is open to sign in again; then repeat what you were doing.";
        // ponytail: Windows gets the browser page with no notification beside it; add a toast if people miss why it opened
        #[cfg(all(unix, not(target_os = "macos")))]
        { let _ = crate::cmd("notify-send").args(["-a", "aIwalk Harness Portal", "Sign in again", text]).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
        #[cfg(target_os = "macos")]
        { let _ = crate::cmd("osascript").args(["-e", &format!("display notification {text:?} with title \"aIwalk Harness Portal\" subtitle \"Sign in again\"")]).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
        if let Ok(exe) = std::env::current_exe() {
            let _ = crate::cmd(exe).args(["--access-login", enroll()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        }
        return Err(text.into())   // what ssh shows in the terminal
    }
    if ran_out && screen { return Err("Your sign-in to the team's machines has run out. Sign in on the browser page that opened a few minutes ago, or from aIwalk Harness Portal.".into()) }
    kept
}

// ---------------------------------------------------------------- b. SSH through a WebSocket

/// `aiwalk-setup --ssh-proxy <host>` as ssh's ProxyCommand: the SSH bytes on stdin/stdout travel as binary WebSocket
/// frames to wss://<host>/, which Cloudflare hands to the machine's sshd. Ends when either side closes.
/// tungstenite's socket cannot be split between threads, so a thread reads stdin into a channel and this loop
/// alternates: send what stdin gave, then read the socket with a short timeout.
pub fn ssh_proxy(host: &str) -> Result<(), String> {
    use std::sync::mpsc::{channel, TryRecvError};
    use tungstenite::{client::IntoClientRequest, stream::MaybeTlsStream, Error, Message};
    let host = team_host(host)?;
    let token = token_for_ssh(&host)?;
    let mut req = format!("wss://{host}/").into_client_request().map_err(|e| e.to_string())?;
    req.headers_mut().insert("Cf-Access-Token", token.parse().map_err(|_| "the kept token is not usable")?);
    let (mut ws, _) = tungstenite::connect(req).map_err(|e| match e {
        Error::Http(r) => format!("Cloudflare refused the connection to {host} (HTTP {})", r.status().as_u16()),
        e => format!("Could not reach {host}: {e}"),
    })?;
    // ponytail: 20 ms poll; keystrokes wait at most that long. Split the TLS stream if it ever shows.
    let tick = Some(Duration::from_millis(20));
    match ws.get_mut() {
        MaybeTlsStream::Rustls(s) => s.sock.set_read_timeout(tick),
        MaybeTlsStream::Plain(s) => s.set_read_timeout(tick),
        _ => Ok(()),
    }.map_err(|e| e.to_string())?;
    let (tx, rx) = channel::<Vec<u8>>();
    std::thread::spawn(move || {
        // never more than 16 KB a frame: the machine's cloudflared reads each frame into a 16 KB buffer and drops the
        // rest (cfio.Copy, websocket.Conn.Read), which breaks SSH mid-stream (seen with 64 KB uploads)
        let (mut input, mut buf) = (std::io::stdin().lock(), vec![0u8; 16 * 1024]);
        while let Ok(n) = input.read(&mut buf) { if n == 0 || tx.send(buf[..n].to_vec()).is_err() { break } }
    });   // dropping tx is how the loop learns stdin ended
    let mut out = std::io::stdout().lock();
    let lost = |e: Error| format!("The connection to {host} broke: {e}");
    loop {
        loop {
            match rx.try_recv() {
                Ok(b) => ws.send(Message::Binary(b.into())).map_err(lost)?,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => { let _ = ws.close(None); let _ = ws.flush(); return Ok(()) }
            }
        }
        match ws.read() {
            Ok(Message::Binary(b)) => { if out.write_all(&b).and_then(|_| out.flush()).is_err() { return Ok(()) } }   // ssh is gone
            Ok(Message::Close(_)) | Err(Error::ConnectionClosed | Error::AlreadyClosed) => return Ok(()),
            Ok(_) => {}   // pings are answered by tungstenite itself
            Err(Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(lost(e)),
        }
    }
}

// ---------------------------------------------------------------- c. a short-lived SSH certificate

/// Writes `data` readable by the owner only, whatever mode the file had before.
pub(crate) fn write_private(path: &std::path::Path, data: &[u8]) -> Result<(), String> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    o.open(path).and_then(|mut f| f.write_all(data)).map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?; }
    Ok(())
}

/// The certificate Access signs for `host` (minutes long, key ID = the person's email), in the three files
/// cloudflared's ssh-gen writes: ~/.cloudflared/<host>-cf_key, -cf_key.pub, -cf_key-cert.pub. The key pair is kept
/// and reused, as cloudflared does; sshc makes it, so no OpenSSH is needed. Ok((key file, certificate file)).
pub fn ssh_cert(host: &str) -> Result<(PathBuf, PathBuf), String> {
    let host = team_host(host)?;
    let token = token_for_ssh(&host)?;
    let d = dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let key = d.join(format!("{host}-cf_key"));
    let (pub_file, cert_file) = (d.join(format!("{host}-cf_key.pub")), d.join(format!("{host}-cf_key-cert.pub")));
    if !(key.is_file() && pub_file.is_file()) {
        // half a pair is useless; ssh-keygen would stop to ask about overwriting it
        let _ = std::fs::remove_file(&key);
        let _ = std::fs::remove_file(&pub_file);
        crate::sshc::new_key(&key, &pub_file)?;
    }
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?; }
    let public_key = std::fs::read_to_string(&pub_file).map_err(|e| e.to_string())?;
    // the token's issuer is the sign endpoint's host, as cloudflared uses it; checked to be the team's in `usable`
    let issuer = format!("https://{}", team());
    let body = serde_json::json!({ "public_key": public_key, "jwt": token, "issuer": issuer }).to_string();
    let mut resp = agent().post(format!("{issuer}/cdn-cgi/access/cert_sign")).header("Content-Type", "application/json")
        .send(body).map_err(|e| format!("Access did not answer: {e}"))?;
    let status = resp.status().as_u16();
    let v: Value = serde_json::from_str(&resp.body_mut().read_to_string().map_err(|e| e.to_string())?).unwrap_or_default();
    if status != 200 { return Err(format!("Access would not sign a certificate for {host}: {} (HTTP {status})", v["message"].as_str().unwrap_or("no reason given"))) }
    let cert = v["certificate"].as_str().unwrap_or_default().trim();
    // one line, an OpenSSH certificate: anything else would end up in a file ssh trusts
    if !(cert.split(' ').next().unwrap_or_default().ends_with("-cert-v01@openssh.com") && !cert.contains('\n')) {
        return Err("Access's certificate is not an SSH certificate".into())
    }
    write_private(&cert_file, format!("{cert}\n").as_bytes())?;
    Ok((key, cert_file))
}

// ---------------------------------------------------------------- d. a page behind Access

/// GETs an https:// page on one of the team's hostnames with the person's token; Ok(the body) only on HTTP 200.
pub fn get(url: &str) -> Result<String, String> {
    let rest = url.strip_prefix("https://").ok_or("only https:// pages")?;
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = team_host(host)?;
    let token = token(&host)?;
    let mut resp = agent().get(format!("https://{host}{}", if path.is_empty() { "/" } else { path }))
        .header("cf-access-token", &token).call().map_err(|e| format!("{host} did not answer: {e}"))?;
    match resp.status().as_u16() {
        200 => resp.body_mut().with_config().limit(1024 * 1024).read_to_string().map_err(|e| e.to_string()),
        s @ (300..=399 | 401 | 403) => Err(format!("Cloudflare did not accept the sign-in for {host} (HTTP {s})")),
        s => Err(format!("{host} answered HTTP {s}")),
    }
}

// ---------------------------------------------------------------- e. sign-in
// cloudflared's transfer flow: the browser signs in at the machine's /cdn-cgi/access/cli page, which hands both
// tokens to Cloudflare's transfer service sealed (NaCl box) to a key made for this sign-in; the app long-polls the
// service with that public key and opens the box. The key is made fresh every time and never stored: its public half
// is the only thing that names the waiting tokens. Before any browser, `exchange` tries the team sign-in kept from
// an earlier one, so several machines cost one browser visit.

const TRANSFER: &str = "https://login.cloudflareaccess.org/transfer/";

/// Go's url.QueryEscape, so the address is byte for byte what cloudflared builds.
fn esc(s: &str) -> String {
    s.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
        b' ' => "+".into(),
        _ => format!("%{b:02X}"),
    }).collect()
}
/// url.Values.Encode: the pairs come in sorted by key, as Go sorts them.
fn form(pairs: &[(&str, &str)]) -> String { pairs.iter().map(|(k, v)| format!("{}={}", esc(k), esc(v))).collect::<Vec<_>>().join("&") }

/// cloudflared's buildRequestURL for a command-line sign-in to https://<host> (host only, no auto-close).
fn login_url(host: &str, aud: &str, key: &str) -> String {
    let back = format!("https://{host}?{}", form(&[("aud", aud), ("token", key)]));
    format!("https://{host}/cdn-cgi/access/cli?{}",
        form(&[("aud", aud), ("edge_token_transfer", "true"), ("redirect_url", &back), ("send_org_token", "true"), ("token", key)]))
}

/// Long-polls the transfer service until the sealed tokens arrive or `until` passes. Ok((body, sender's public key)).
/// Anything below 500 means "not yet"; the pause keeps a service that answers at once from being hammered.
fn wait_for_transfer(key: &str, until: std::time::Instant, tick: &dyn Fn()) -> Result<(String, String), String> {
    while std::time::Instant::now() < until {
        // not answered is asked again until the time is up: a phone pauses the app's network while the person is in
        // the browser signing in, and a laptop may be changing networks
        let Ok(mut resp) = agent().get(format!("{TRANSFER}{key}")).header("User-Agent", "aiwalk-system-setup")
            .config().timeout_global(Some(Duration::from_secs(65))).build().call() else { std::thread::sleep(Duration::from_secs(2)); continue };
        match resp.status().as_u16() {
            200 => {
                let sender = resp.headers().get("service-public-key").and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
                return Ok((resp.body_mut().read_to_string().map_err(|e| e.to_string())?, sender));
            }
            s if s >= 500 => return Err(format!("Cloudflare's sign-in service failed (HTTP {s})")),
            _ => { tick(); std::thread::sleep(Duration::from_secs(2)) }
        }
    }
    Err("The sign-in was not finished in time".into())
}

/// Opens what the transfer service sent: base64 of a 24-byte nonce then a box sealed by `sender` to `mine`.
fn open_transfer(body: &str, sender: &str, mine: &crypto_box::SecretKey) -> Result<Vec<u8>, String> {
    use base64::Engine;
    use crypto_box::aead::{generic_array::GenericArray, Aead};
    let bad = || "Cloudflare's sign-in answer is not readable".to_string();
    let data = base64::engine::general_purpose::STANDARD.decode(body.trim()).map_err(|_| bad())?;
    let their: [u8; 32] = base64::engine::general_purpose::URL_SAFE.decode(sender.trim()).ok().and_then(|k| k.try_into().ok()).ok_or_else(bad)?;
    if data.len() < 24 { return Err(bad()) }
    crypto_box::SalsaBox::new(&crypto_box::PublicKey::from(their), mine)
        .decrypt(GenericArray::from_slice(&data[..24]), &data[24..]).map_err(|_| "Cloudflare's sign-in answer did not open with this sign-in's key".into())
}

/// (host, path and query) of an https:// address.
fn split_url(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    Some(rest.split_at(rest.find('/').unwrap_or(rest.len())))
}

/// Trades the team sign-in a browser sign-in left here (the org token) for `host`'s own token, with no browser, as
/// cloudflared's exchangeOrgToken does: ask for the page, follow Access's redirects by hand, show the org token to
/// the team's login page only, and take the application token from the cookie the `authorized` step sets.
fn exchange(host: &str, app: &App) -> Result<(), String> {
    let d = dir();
    let org = std::fs::read_to_string(d.join(format!("{}-org-token", team()))).map_err(|_| "no team sign-in kept here")?;
    let mut url = format!("https://{host}/");
    for _ in 0..8 {
        let (at, path) = split_url(&url).ok_or("Access sent the sign-in somewhere odd")?;
        if at != team() { team_host(at)?; }
        let mut req = ureq::http::Request::builder().method("HEAD").uri(&url).header("User-Agent", "aiwalk-system-setup");
        if at == team() && path.contains("/cdn-cgi/access/login") { req = req.header("Cookie", format!("CF_Authorization={}", org.trim())) }
        let resp = agent().run(req.body(()).map_err(|e| e.to_string())?).map_err(|e| format!("{at} did not answer: {e}"))?;
        if path.contains("/cdn-cgi/access/authorized") {
            let token = resp.headers().get_all("set-cookie").iter().filter_map(|v| v.to_str().ok())
                .find_map(|c| c.strip_prefix("CF_Authorization=").map(|v| v.split(';').next().unwrap_or_default().to_string()))
                .ok_or("Access gave no token for the team sign-in")?;
            usable(&token, &app.aud, host, now())?;
            return write_private(&d.join(token_file(app)), token.as_bytes());
        }
        if !resp.status().is_redirection() { return Err(format!("the team sign-in was not taken (HTTP {})", resp.status().as_u16())) }
        let to = resp.headers().get("location").and_then(|v| v.to_str().ok()).ok_or("Access redirected nowhere")?;
        url = if to.starts_with('/') { format!("https://{at}{to}") } else { to.to_string() };
    }
    Err("Access kept redirecting".into())
}

/// Makes sure this computer holds a token for `host`: the one kept, else the team sign-in traded for one, else the
/// browser. Ok(true) when a browser was needed.
/// `sign_in` without ever opening the browser: whether this computer holds, or the team sign-in kept here can be
/// traded for, `host`'s token. For someone let in to machines one by one (an intern, a guest), where asking the
/// browser about a machine that does not let them in would only show a refusal.
pub fn sign_in_quiet(host: &str) -> bool {
    let Ok(host) = team_host(host) else { return false };
    token(&host).is_ok() || app_info(&host).is_ok_and(|a| exchange(&host, &a).is_ok())
}

/// Whether a sign-in opens this computer's browser. Off for a sign-in meant for another device: the address is
/// shown to copy or scan, and nothing is opened here.
static BROWSER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub fn open_browser(on: bool) { BROWSER.store(on, std::sync::atomic::Ordering::Relaxed) }

pub fn sign_in(host: &str) -> Result<bool, String> {
    let host = team_host(host)?;
    if token(&host).is_ok() { return Ok(false) }
    if exchange(&host, &app_info(&host)?).is_ok() { return Ok(false) }
    login(&host, BROWSER.load(std::sync::atomic::Ordering::Relaxed)).map(|_| true)
}

/// The certificate for `host` when the one kept is older than two minutes (they last a few): what ssh runs before
/// every connection, so it must be quick and quiet.
pub fn ssh_cert_if_stale(host: &str) -> Result<(), String> {
    let cert = dir().join(format!("{}-cf_key-cert.pub", team_host(host)?));
    let fresh = std::fs::metadata(&cert).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e < Duration::from_secs(120)));
    if fresh { Ok(()) } else { ssh_cert(host).map(|_| ()) }
}

/// `--access-login <host>`: the browser sign-in, writing the tokens where cloudflared keeps them. `browser` false
/// only prints the address. Waits up to 5 minutes.
/// Told the address of every browser sign-in as it starts (the page shows it to copy): the browser may not open, or
/// the person may want to sign in on another device, which works because the answer comes back through Cloudflare.
static URL_HOOK: std::sync::Mutex<Option<Box<dyn Fn(&str) + Send>>> = std::sync::Mutex::new(None);
pub fn on_sign_in_address(f: Box<dyn Fn(&str) + Send>) { *URL_HOOK.lock().unwrap() = Some(f); }

pub fn login(host: &str, browser: bool) -> Result<(), String> {
    let host = team_host(host)?;
    let app = app_info(&host)?;
    let mut seed = [0u8; 32];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut seed).map_err(|_| "no randomness on this computer")?;
    let mine = crypto_box::SecretKey::from(seed);
    let key = { use base64::Engine; base64::engine::general_purpose::URL_SAFE.encode(mine.public_key().as_bytes()) };
    let url = login_url(&host, &app.aud, &key);
    eprintln!("Sign in at:\n\n{url}\n");
    if let Some(f) = URL_HOOK.lock().unwrap().as_ref() { f(&url) }
    if browser { crate::open_url(&url) }
    let (body, sender) = wait_for_transfer(&key, std::time::Instant::now() + Duration::from_secs(300), &|| eprint!("."))?;
    let got: Value = serde_json::from_slice(&open_transfer(&body, &sender, &mine)?).map_err(|_| "Cloudflare's sign-in answer is not readable")?;
    let app_token = got["app_token"].as_str().unwrap_or_default().trim();
    usable(app_token, &app.aud, &host, now())?;
    let d = dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    write_private(&d.join(token_file(&app)), app_token.as_bytes())?;
    if let Some(org) = got["org_token"].as_str().map(str::trim).filter(|t| claims(t).is_some()) {
        write_private(&d.join(format!("{}-org-token", team())), org.as_bytes())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A JWT with these claims and no real signature: only the claims are read in `usable`.
    fn jwt(c: Value) -> String {
        use base64::Engine;
        let e = |v: &[u8]| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(v);
        format!("{}.{}.sig", e(br#"{"alg":"RS256"}"#), e(c.to_string().as_bytes()))
    }

    #[test]
    fn unsigned_metadata_is_refused_before_any_request() {
        let unsigned = jwt(json!({ "type": "match" })).replace(".sig", ".");
        for alg in [r#"{"alg":"none"}"#, r#"{"alg":"HS256","kid":"k"}"#] {
            use base64::Engine;
            let h = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(alg);
            let forged = format!("{h}.{}", unsigned.split_once('.').unwrap().1);
            assert!(verified(&forged).is_err());
        }
        assert!(verified("only.two").is_err());
    }

    #[test]
    fn the_sign_in_address_is_cloudflareds() {
        // what Go's buildRequestURL gives for https://ssh-tiger.aiwalkcorp.com with aud "ab" and key "k-_=": keys sorted,
        // the return address itself escaped inside redirect_url
        assert_eq!(login_url("ssh-tiger.aiwalkcorp.com", "ab", "k-_="),
            "https://ssh-tiger.aiwalkcorp.com/cdn-cgi/access/cli?aud=ab&edge_token_transfer=true\
             &redirect_url=https%3A%2F%2Fssh-tiger.aiwalkcorp.com%3Faud%3Dab%26token%3Dk-_%253D&send_org_token=true&token=k-_%3D");
        assert_eq!(esc("a b~"), "a+b~");
    }

    #[test]
    fn the_transfer_opens_only_with_this_sign_ins_key() {
        use base64::Engine;
        use crypto_box::aead::{generic_array::GenericArray, Aead};
        let (mine, service, other) = (crypto_box::SecretKey::from([1u8; 32]), crypto_box::SecretKey::from([2u8; 32]), crypto_box::SecretKey::from([3u8; 32]));
        let nonce = [7u8; 24];
        let sealed = crypto_box::SalsaBox::new(&mine.public_key(), &service).encrypt(GenericArray::from_slice(&nonce), &b"{\"app_token\":\"t\"}"[..]).unwrap();
        let body = base64::engine::general_purpose::STANDARD.encode([&nonce[..], &sealed].concat());
        let sender = base64::engine::general_purpose::URL_SAFE.encode(service.public_key().as_bytes());
        assert_eq!(open_transfer(&body, &sender, &mine).unwrap(), b"{\"app_token\":\"t\"}");
        assert!(open_transfer(&body, &sender, &other).is_err());
        assert!(open_transfer("AAAA", &sender, &mine).is_err());
        assert!(open_transfer(&body, "short", &mine).is_err());
    }

    #[test]
    fn waiting_for_the_sign_in_ends_at_its_deadline() {
        let t = std::time::Instant::now();
        assert_eq!(wait_for_transfer("k", t, &|| {}).unwrap_err(), "The sign-in was not finished in time");
        assert!(t.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn asks_to_sign_in_again_only_when_the_team_sign_in_ran_out() {
        let m = |n: u64| Some(Duration::from_secs(60 * n));
        assert!(should_ask(false, true, None) && should_ask(false, true, m(10)));
        assert!(!should_ask(false, true, m(9)), "asked a moment ago");
        assert!(!should_ask(true, true, None), "the team sign-in is good: this machine does not let the person in");
        assert!(!should_ask(false, false, None), "no screen to show a browser on");
    }

    #[test]
    fn only_the_teams_hostnames() {
        assert_eq!(team_host("SSH-tiger.aiwalkcorp.com").unwrap(), "ssh-tiger.aiwalkcorp.com");
        for bad in ["evil.com", "aiwalkcorp.com", ".aiwalkcorp.com", "x.aiwalkcorp.com.evil.com", "x.aiwalkcorp.com:22",
                    "x.aiwalkcorp.com/a", "a@x.aiwalkcorp.com", "../x.aiwalkcorp.com", ""] {
            assert!(team_host(bad).is_err(), "{bad} should be refused");
        }
    }

    #[test]
    fn the_token_file_is_the_applications() {
        let meta = json!({ "type": "match", "hostname": "status-tiger.aiwalkcorp.com", "auth_domain": team(), "aud": "BB70", "app_hostname": "ssh-tiger.aiwalkcorp.com", "iat": 1000 });
        let app = app_from(&meta, "status-tiger.aiwalkcorp.com", 1000).unwrap();
        assert_eq!(token_file(&app), "ssh-tiger.aiwalkcorp.com-bb70-token");
        // refused: another hostname, another organisation, a stale answer, an application outside the team, no aud
        assert!(app_from(&meta, "ssh-tiger.aiwalkcorp.com", 1000).is_err());
        let with = |k: &str, v: Value| { let mut m = meta.clone(); m[k] = v; app_from(&m, "status-tiger.aiwalkcorp.com", 1000) };
        assert!(with("auth_domain", json!("other.cloudflareaccess.com")).is_err());
        assert!(with("iat", json!(1000 - 25 * 3600)).is_err());
        // a clock eight hours behind (the answer reads as from the future) still signs in; more than a day does not
        assert!(with("iat", json!(1000 + 8 * 3600)).is_ok());
        assert!(with("iat", json!(1000 + 25 * 3600)).is_err_and(|e| e.contains("more than a day behind")));
        assert!(with("app_hostname", json!("x.evil.com")).is_err());
        assert!(with("app_hostname", json!("../../.ssh/x.aiwalkcorp.com")).is_err());
        assert!(with("aud", json!("")).is_err());
        assert!(with("aud", json!("ab/../cd")).is_err());
    }

    #[test]
    fn kept_tokens_are_checked_before_use() {
        let iss = format!("https://{}", team());
        let ok = jwt(json!({ "aud": ["aa", "bb"], "exp": 2000, "iss": iss }));
        assert!(usable(&ok, "bb", "h", 1000).is_ok());
        assert!(usable(&jwt(json!({ "aud": "bb", "exp": 2000, "iss": iss })), "bb", "h", 1000).is_ok());
        assert!(usable(&ok, "cc", "h", 1000).unwrap_err().contains("another application"));
        assert!(usable(&ok, "bb", "h", 1950).unwrap_err().contains("run out"));   // less than a minute left
        assert!(usable(&ok, "bb", "h", 3000).unwrap_err().contains("run out"));
        assert!(usable(&jwt(json!({ "aud": "bb", "exp": 2000, "iss": "https://x.cloudflareaccess.com" })), "bb", "h", 1000).is_err());
        assert!(usable("not a token", "bb", "h", 1000).is_err());
    }
}
