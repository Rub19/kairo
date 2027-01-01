use crate::store::data_dir;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const AUTHORIZE: &str = "https://auth.riotgames.com/authorize?redirect_uri=https%3A%2F%2Fplayvalorant.com%2Fopt_in&client_id=play-valorant-web-prod&response_type=token%20id_token&nonce=1&scope=account%20openid";
const FLAG: &str = "--riot-login";
const BUYS: &str = "https://support.riotgames.com/en-us/valorant/billing/checking-your-purchase-history";
const BUYS_MARK: &str = "ACHATS ";
const BUYS_HOOK: &str = r#"(function () {
  if (location.hostname !== 'support.riotgames.com') return;
  const match = (u) => String(u || '').includes('valorant_purchase_history');
  const send = (t) => window.ipc.postMessage(t);
  const plain = window.fetch;
  window.fetch = async function (...args) {
    const res = await plain.apply(this, args);
    const url = (args[0] && args[0].url) || args[0];
    if (match(url) && res.ok) res.clone().text().then(send);
    return res;
  };
  const open = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (m, url) {
    if (match(url)) this.addEventListener('load', () => { if (this.status === 200) send(this.responseText); });
    return open.apply(this, arguments);
  };
})();"#;
const RETRY: Duration = Duration::from_secs(300);

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Account {
    pub puuid: String,
    pub name: String,
    pub tag: String,
    pub region: String,
    #[serde(default)]
    pub dir: String,
}

#[derive(Clone)]
pub struct Session {
    pub access: String,
    pub entitlements: String,
    pub account: Account,
    until: Instant,
}

#[derive(Debug, PartialEq)]
struct Tokens {
    access: String,
    id: String,
    lasts: u64,
}

static SESSIONS: Mutex<Vec<Session>> = Mutex::new(vec![]);
static FAILED: Mutex<Vec<(String, Instant)>> = Mutex::new(vec![]);
static CHOSEN: Mutex<Option<String>> = Mutex::new(None);
static HERE: Mutex<Option<Account>> = Mutex::new(None);
static OPEN: AtomicBool = AtomicBool::new(false);
static CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);

fn file() -> PathBuf {
    data_dir().join("riot-account.json")
}

fn list_file() -> PathBuf {
    data_dir().join("riot-comptes.json")
}

fn web_dir(name: &str) -> PathBuf {
    data_dir().join(if name.is_empty() { "riot-web" } else { name })
}

pub fn accounts() -> Vec<Account> {
    if let Some(v) = crate::net::fake_value("riot:comptes") {
        return serde_json::from_value(v).unwrap_or_default();
    }
    std::fs::read(list_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| account().into_iter().collect())
}

const PICK_KEY: &str = "rw-valo-choisi";
const SEEN_KEY: &str = "rw-valo-vus";

fn pick_file() -> PathBuf {
    data_dir().join("riot-choisi.json")
}

fn seen_file() -> PathBuf {
    data_dir().join("riot-vus.json")
}

fn read_json_file<T: for<'de> Deserialize<'de>>(p: PathBuf) -> Option<T> {
    std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

fn write_account_meta(p: PathBuf, list: &[Account]) {
    let clean: Vec<Account> = list.iter().map(|x| Account { puuid: x.puuid.clone(), name: x.name.clone(), tag: x.tag.clone(), region: x.region.clone(), dir: String::new() }).collect();
    crate::net::write_json(&p, &serde_json::to_value(&clean).unwrap_or_default());
}

fn saved_seen() -> Vec<Account> {
    if crate::net::faked() {
        return vec![];
    }
    read_json_file::<Vec<Account>>(seen_file()).unwrap_or_else(|| crate::store::load(SEEN_KEY).unwrap_or_default())
}

pub fn note_seen(x: Account) {
    if x.puuid.is_empty() {
        return;
    }
    *HERE.lock().unwrap() = Some(x.clone());
    if crate::net::faked() {
        return;
    }
    let old = saved_seen();
    let new = with(old.clone(), &x);
    if new != old {
        write_account_meta(seen_file(), &new);
        crate::store::save(SEEN_KEY, &new.into_iter().map(|a| Account { dir: String::new(), ..a }).collect::<Vec<_>>());
    }
}

pub fn here() -> Option<Account> {
    HERE.lock().unwrap().clone()
}

pub fn everyone() -> Vec<Account> {
    let mut all = accounts();
    for x in saved_seen().into_iter().chain(HERE.lock().unwrap().clone()) {
        if !x.puuid.is_empty() && all.iter().all(|y| y.puuid != x.puuid) {
            all.push(x);
        }
    }
    all
}

fn save_list(l: &[Account]) {
    crate::net::write_json(&list_file(), &serde_json::to_value(l).unwrap_or_default());
}

fn with(mut l: Vec<Account>, x: &Account) -> Vec<Account> {
    match l.iter_mut().find(|y| y.puuid == x.puuid) {
        Some(y) => *y = x.clone(),
        None => l.push(x.clone()),
    }
    l
}

tokio::task_local! {
    static ONLY: String;
}

pub async fn as_account<T>(puuid: String, f: impl std::future::Future<Output = T>) -> T {
    ONLY.scope(puuid, f).await
}

fn saved_choice() -> Option<String> {
    if crate::net::faked() {
        return None;
    }
    crate::store::get(PICK_KEY).or_else(|| read_json_file::<String>(pick_file())).filter(|s| !s.is_empty())
}

pub fn chosen() -> Option<String> {
    if let Ok(x) = ONLY.try_with(String::clone) {
        return Some(x);
    }
    let cur = CHOSEN.lock().unwrap().clone();
    if cur.is_some() {
        return cur;
    }
    let disk = saved_choice();
    if let Some(ref p) = disk {
        *CHOSEN.lock().unwrap() = Some(p.clone());
    }
    disk
}

pub fn free() {
    *CHOSEN.lock().unwrap() = None;
    if !crate::net::faked() {
        crate::store::remove(&[PICK_KEY.to_string()]);
        let _ = std::fs::remove_file(pick_file());
    }
}

pub fn known(puuid: &str) -> Option<Account> {
    everyone().into_iter().find(|x| x.puuid == puuid)
}

pub fn forget(puuid: &str) -> bool {
    if puuid.is_empty() {
        return false;
    }
    let mut removed = false;
    let seen = saved_seen();
    let kept_seen: Vec<Account> = seen.iter().filter(|x| x.puuid != puuid).cloned().collect();
    if kept_seen.len() < seen.len() {
        removed = true;
        if !crate::net::faked() {
            write_account_meta(seen_file(), &kept_seen);
            crate::store::save(SEEN_KEY, &kept_seen);
        }
    }
    let accs = accounts();
    let kept_accs: Vec<Account> = accs.iter().filter(|x| x.puuid != puuid).cloned().collect();
    if kept_accs.len() < accs.len() {
        removed = true;
        if !crate::net::faked() {
            write_account_meta(list_file(), &kept_accs);
        }
    }
    {
        let mut h = HERE.lock().unwrap();
        if h.as_ref().is_some_and(|x| x.puuid == puuid) {
            *h = None;
            removed = true;
        }
    }
    if chosen().as_deref() == Some(puuid) {
        free();
    }
    SESSIONS.lock().unwrap().retain(|s| s.account.puuid != puuid);
    FAILED.lock().unwrap().retain(|f| f.0 != puuid);
    removed
}

pub fn pick(puuid: &str, before: Option<Account>) -> Option<Account> {
    if let Some(b) = before {
        note_seen(b);
    }
    let x = known(puuid)?;
    let mine = accounts().iter().any(|y| y.puuid == x.puuid);
    if mine && !crate::net::faked() {
        crate::net::write_json(&file(), &serde_json::to_value(&x).unwrap_or_default());
    }
    *CHOSEN.lock().unwrap() = Some(x.puuid.clone());
    if !crate::net::faked() {
        crate::store::set(PICK_KEY, x.puuid.clone());
        crate::net::write_json(&pick_file(), &json!(x.puuid));
    }
    FAILED.lock().unwrap().retain(|f| f.0 != x.puuid);
    Some(x)
}

#[cfg(test)]
pub fn settle(_here: &str, _playing: bool) -> bool {
    false
}

pub fn account() -> Option<Account> {
    serde_json::from_slice(&std::fs::read(file()).ok()?).ok()
}

pub fn shard_of(region: &str) -> &str {
    match region {
        "latam" | "br" => "na",
        r => r,
    }
}

fn tokens_of(url: &str) -> Option<Tokens> {
    let url: reqwest::Url = url.parse().ok()?;
    let host = url.host_str()?;
    if url.scheme() != "https" || (host != "playvalorant.com" && !host.ends_with(".playvalorant.com")) {
        return None;
    }
    let get = |k: &str| url.fragment()?.split('&').filter_map(|p| p.split_once('=')).find(|p| p.0 == k).map(|p| p.1.to_string());
    Some(Tokens { access: get("access_token")?, id: get("id_token")?, lasts: get("expires_in").and_then(|x| x.parse().ok()).unwrap_or(3600) })
}

async fn ask(req: reqwest::RequestBuilder) -> Result<Value, String> {
    let res = req.send().await.map_err(|e| e.without_url().to_string())?;
    let status = res.status();
    if !status.is_success() {
        return Err(format!("{status}"));
    }
    res.json().await.map_err(|_| tr!("réponse illisible", "unreadable response").to_string())
}

async fn complete(t: Tokens, dir: &str) -> Result<Session, String> {
    let http = &crate::net::net().web;
    let ent = ask(http.post("https://entitlements.auth.riotgames.com/api/token/v1").bearer_auth(&t.access).json(&json!({}))).await?;
    let info = ask(http.get("https://auth.riotgames.com/userinfo").bearer_auth(&t.access)).await?;
    let geo = ask(http.put("https://riot-geo.pas.si.riotgames.com/pas/v1/product/valorant").bearer_auth(&t.access).json(&json!({"id_token": t.id}))).await?;
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let account = Account { puuid: text(&info["sub"]), name: text(&info["acct"]["game_name"]), tag: text(&info["acct"]["tag_line"]), region: text(&geo["affinities"]["live"]), dir: dir.into() };
    let entitlements = text(&ent["entitlements_token"]);
    if account.puuid.is_empty() || account.region.is_empty() || entitlements.is_empty() {
        return Err(tr!("Riot n'a pas renvoyé ton compte", "Riot didn't return your account").into());
    }
    let s = Session { access: t.access, entitlements, account, until: Instant::now() + Duration::from_secs(t.lasts.saturating_sub(60)) };
    Ok(s)
}

fn window<T>(mode: &str, dir: PathBuf, read: fn(&str) -> Option<T>) -> Result<T, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = std::process::Command::new(exe)
        .arg(FLAG)
        .arg(dir)
        .arg(mode)
        .stdout(std::process::Stdio::piped())
        .stdin(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| e.to_string())?;
    let out = child.stdout.take().ok_or(tr!("fenêtre fermée", "window closed"))?;
    *CHILD.lock().unwrap() = Some(child);
    let found = std::io::BufReader::new(out).lines().map_while(Result::ok).find_map(|l| read(&l));
    stop();
    found.ok_or_else(|| "CONNEXION_ANNULEE".to_string())
}

fn stop() {
    if let Some(mut c) = CHILD.lock().unwrap().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

async fn open(visible: bool, dir: &str) -> Result<Session, String> {
    if OPEN.swap(true, Ordering::SeqCst) {
        return Err("CONNEXION_EN_COURS".into());
    }
    let path = web_dir(dir);
    let wait = tokio::task::spawn_blocking(move || window(if visible { "1" } else { "0" }, path, tokens_of));
    let got = if visible {
        wait.await.map_err(|e| e.to_string()).and_then(|r| r)
    } else {
        tokio::select! {
            r = wait => r.map_err(|e| e.to_string()).and_then(|r| r),
            _ = tokio::time::sleep(Duration::from_secs(20)) => { stop(); Err("RIOT_EXPIRE".into()) }
        }
    };
    OPEN.store(false, Ordering::SeqCst);
    let s = complete(got?, dir).await?;
    let mut all = SESSIONS.lock().unwrap();
    all.retain(|x| x.account.puuid != s.account.puuid);
    all.push(s.clone());
    FAILED.lock().unwrap().retain(|f| f.0 != s.account.puuid);
    Ok(s)
}

fn buys_of(line: &str) -> Option<Value> {
    serde_json::from_str(line.strip_prefix(BUYS_MARK)?).ok().filter(crate::achats::readable)
}

pub async fn purchases(dir: &str) -> Result<Value, String> {
    if crate::offscreen() {
        return Err("CONNEXION_ANNULEE".into());
    }
    if OPEN.swap(true, Ordering::SeqCst) {
        return Err("CONNEXION_EN_COURS".into());
    }
    let path = web_dir(dir);
    let got = tokio::task::spawn_blocking(move || window("achats", path, buys_of)).await.map_err(|e| e.to_string()).and_then(|r| r);
    OPEN.store(false, Ordering::SeqCst);
    got
}

pub async fn login() -> Result<Account, String> {
    let dir = format!("riot-web-{}", crate::text::now_ms());
    let got = open(true, &dir).await;
    let Ok(s) = got else {
        let _ = std::fs::remove_dir_all(web_dir(&dir));
        return got.map(|s| s.account);
    };
    let old = accounts().into_iter().find(|x| x.puuid == s.account.puuid);
    save_list(&with(accounts(), &s.account));
    crate::net::write_json(&file(), &serde_json::to_value(&s.account).unwrap_or_default());
    *CHOSEN.lock().unwrap() = Some(s.account.puuid.clone());
    if !crate::net::faked() {
        crate::store::set(PICK_KEY, s.account.puuid.clone());
        crate::net::write_json(&pick_file(), &json!(s.account.puuid));
    }
    if let Some(old) = old {
        let _ = std::fs::remove_dir_all(web_dir(&old.dir));
    }
    Ok(s.account)
}

pub async fn session() -> Result<Session, String> {
    static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let who = match chosen() {
        Some(p) => accounts().into_iter().find(|x| x.puuid == p),
        None => account(),
    };
    let Some(who) = who else { return Err("VALO_CLOSED".into()) };
    let fresh = || SESSIONS.lock().unwrap().iter().find(|s| s.account.puuid == who.puuid && s.until > Instant::now()).cloned();
    if let Some(s) = fresh() {
        return Ok(s);
    }
    if crate::offscreen() {
        return Err("VALO_CLOSED".into());
    }
    let _turn = TURN.lock().await;
    if let Some(s) = fresh() {
        return Ok(s);
    }
    if FAILED.lock().unwrap().iter().any(|f| f.0 == who.puuid && f.1.elapsed() < RETRY) {
        return Err("RIOT_EXPIRE".into());
    }
    let r = open(false, &who.dir).await.and_then(|s| if s.account.puuid == who.puuid { Ok(s) } else { Err("RIOT_EXPIRE".into()) });
    if r.is_err() {
        let mut all = FAILED.lock().unwrap();
        all.retain(|f| f.0 != who.puuid);
        all.push((who.puuid.clone(), Instant::now()));
    }
    r
}

pub fn expire(puuid: &str) {
    SESSIONS.lock().unwrap().retain(|s| s.account.puuid != puuid);
}

pub fn logout() -> Result<(), String> {
    stop();
    let Some(gone) = account() else { return Ok(()) };
    expire(&gone.puuid);
    free();
    let left: Vec<Account> = accounts().into_iter().filter(|x| x.puuid != gone.puuid).collect();
    save_list(&left);
    match left.first() {
        Some(x) => crate::net::write_json(&file(), &serde_json::to_value(x).unwrap_or_default()),
        None => {
            let _ = std::fs::remove_file(file());
        }
    }
    match std::fs::remove_dir_all(web_dir(&gone.dir)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

pub fn child() -> bool {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some(FLAG) {
        return false;
    }
    let dir: PathBuf = args.get(2).cloned().unwrap_or_default().into();
    match args.get(3).map(String::as_str) {
        Some("achats") => launch(tr!("Kairo, tes achats sur le site de Riot", "Kairo, your purchases on Riot's site"), (1000.0, 780.0), dir, true, Page::Buys),
        mode => launch(tr!("Kairo, connexion à Riot", "Kairo, sign in to Riot"), (480.0, 740.0), dir, mode != Some("0"), Page::Login),
    }
    true
}

enum Page {
    Login,
    Buys,
    Html(String),
}

pub fn view(title: &str, size: (f64, f64), dir: PathBuf, html: String) {
    launch(title, size, dir, true, Page::Html(html));
}

fn launch(title: &str, size: (f64, f64), dir: PathBuf, visible: bool, page: Page) {
    use slint::winit_030::winit::application::ApplicationHandler;
    use slint::winit_030::winit::dpi::LogicalSize;
    use slint::winit_030::winit::event::WindowEvent;
    use slint::winit_030::winit::event_loop::{ActiveEventLoop, EventLoop};
    use slint::winit_030::winit::platform::windows::{Color, WindowAttributesExtWindows};
    use slint::winit_030::winit::window::{Icon, Window, WindowId};

    struct Login {
        title: String,
        size: (f64, f64),
        page: Page,
        visible: bool,
        web: wry::WebContext,
        view: Option<wry::WebView>,
        window: Option<Window>,
    }

    impl ApplicationHandler for Login {
        fn resumed(&mut self, el: &ActiveEventLoop) {
            if self.window.is_some() {
                return;
            }
            let look = Window::default_attributes().with_title(self.title.clone()).with_inner_size(LogicalSize::new(self.size.0, self.size.1)).with_theme(Some(slint::winit_030::winit::window::Theme::Dark)).with_visible(self.visible);
            let icon = |size: u32| Icon::from_rgba(crate::logo::small(size).into_raw(), size, size).ok();
            let look = look
                .with_window_icon(icon(32))
                .with_taskbar_icon(icon(64))
                .with_title_background_color(Some(Color::from_rgb(0x0d, 0x0c, 0x10)))
                .with_title_text_color(Color::from_rgb(0xf3, 0xee, 0xe8))
                .with_border_color(Some(Color::from_rgb(0x2b, 0x26, 0x33)));
            let Ok(window) = el.create_window(look) else { return el.exit() };
            let view = wry::WebViewBuilder::new_with_web_context(&mut self.web);
            let page = matches!(self.page, Page::Html(_));
            let login = matches!(self.page, Page::Login);
            let view = match &mut self.page {
                Page::Html(html) => view.with_html(std::mem::take(html)),
                Page::Login => view.with_url(AUTHORIZE),
                Page::Buys => view.with_url(BUYS).with_initialization_script(BUYS_HOOK).with_ipc_handler(|m| {
                    if let Ok(v) = serde_json::from_str::<Value>(m.body()) {
                        let mut out = std::io::stdout();
                        let _ = writeln!(out, "{BUYS_MARK}{v}");
                        let _ = out.flush();
                    }
                }),
            };
            let view = view
                .with_navigation_handler(move |url: String| {
                    if page {
                        return !url.starts_with("http");
                    }
                    if login && tokens_of(&url).is_some() {
                        let mut out = std::io::stdout();
                        let _ = writeln!(out, "{url}");
                        let _ = out.flush();
                        return false;
                    }
                    url.starts_with("https://")
                })
                .build(&window);
            match view {
                Ok(v) => {
                    self.view = Some(v);
                    self.window = Some(window);
                }
                Err(_) => el.exit(),
            }
        }

        fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
            match e {
                WindowEvent::CloseRequested => el.exit(),
                WindowEvent::Resized(s) => {
                    if let Some(v) = &self.view {
                        let _ = v.set_bounds(wry::Rect { position: wry::dpi::PhysicalPosition::new(0, 0).into(), size: wry::dpi::PhysicalSize::new(s.width, s.height).into() });
                    }
                }
                _ => {}
            }
        }
    }

    let Ok(el) = EventLoop::new() else { return };
    let _ = el.run_app(&mut Login { title: title.to_string(), size, page, visible, web: wry::WebContext::new(Some(dir)), view: None, window: None });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_accounts_are_kept_and_not_doubled() {
        let old: Account = serde_json::from_str(r#"{"puuid":"a","name":"A","tag":"1","region":"eu"}"#).unwrap();
        assert_eq!((old.dir.as_str(), web_dir("").file_name().unwrap().to_str()), ("", Some("riot-web")));
        let l = with(with(vec![old.clone()], &Account { puuid: "b".into(), ..Default::default() }), &Account { dir: "riot-web-2".into(), ..old });
        assert_eq!((l.len(), l[0].dir.as_str()), (2, "riot-web-2"));
        assert!(!settle("other", true) && !settle("other", false));
    }

    #[test]
    fn purchases_need_their_mark_and_an_account() {
        assert!(buys_of("ACHATS {\"account\":{}}").is_some());
        assert!(buys_of("{\"account\":{}}").is_none() && buys_of("ACHATS {\"error\":1}").is_none() && buys_of("ACHATS non").is_none());
    }

    #[test]
    fn only_riot_can_hand_tokens() {
        let good = "https://playvalorant.com/opt_in#access_token=a&id_token=b&expires_in=60";
        assert_eq!(tokens_of(good), Some(Tokens { access: "a".into(), id: "b".into(), lasts: 60 }));
        assert!(tokens_of("https://playvalorant.com.exemple.fr/#access_token=a&id_token=b").is_none());
        assert!(tokens_of("http://playvalorant.com/#access_token=a&id_token=b").is_none());
        assert!(tokens_of("https://playvalorant.com/#error=x").is_none());
        assert_eq!((shard_of("br"), shard_of("eu")), ("na", "eu"));
    }
}
