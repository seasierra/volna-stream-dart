//! Runs an addon's script. The engine, QuickJS, is part of the core, so an addon works wherever the
//! app does. A script can compute and reach the sites its addon names, and nothing else: it has no
//! files, no programs and no other addresses.

use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{anyhow, bail, Context, Result};
use reqwest::{
    dns::{Addrs, Name, Resolve, Resolving},
    redirect::Policy,
    Client, Method,
};
use rquickjs::{
    function::{Async, Func},
    loader::{BuiltinLoader, BuiltinResolver},
    promise::MaybePromise,
    AsyncContext, AsyncRuntime, CatchResultExt, CaughtError, Ctx, Function, Module, Object,
};
use serde::Deserialize;
use serde_json::{json, Value};
use url::Url;

use crate::package::{Manifest, Package};

/// Long enough to try a slow site a few times.
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 90 });
const MEMORY: usize = 128 * 1024 * 1024;
/// Bytes a site may answer with.
const ANSWER: usize = 10 * 1024 * 1024;

/// What scripts find besides the language itself.
const PRELUDE: &str = r#"(() => {
  const { __send: send, __sleep: sleep, __log: log } = globalThis;
  for (const name of ['__send', '__sleep', '__log']) delete globalThis[name];
  const show = (v) => typeof v === 'string' ? v : v instanceof Error ? `${v}\n${v.stack}` : JSON.stringify(v) ?? String(v);
  const write = (...all) => log(all.map(show).join(' '));
  globalThis.console = { log: write, info: write, warn: write, error: write, debug: write };
  let last = 0;
  const timers = new Set();
  globalThis.setTimeout = (action, ms = 0, ...args) => {
    const id = ++last;
    timers.add(id);
    sleep(Number(ms) || 0).then(() => { if (timers.delete(id)) action(...args); });
    return id;
  };
  globalThis.clearTimeout = (id) => { timers.delete(id); };
  globalThis.fetch = async (url, { method = 'GET', headers = {}, body } = {}) => {
    const answer = JSON.parse(await send(JSON.stringify({ url: String(url), method, headers, body: body == null ? null : String(body) })));
    if (answer.error) throw new Error(answer.error);
    const { status, text } = answer;
    return {
      status, url: answer.url, ok: status >= 200 && status < 300,
      headers: { get: (name) => answer.headers[name.toLowerCase()] ?? null },
      text: async () => text,
      json: async () => JSON.parse(text),
    };
  };
})()"#;

/// Keeps a site's name from leading to a machine on the user's own network.
struct OpenInternet;

fn at_home(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unspecified() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}

impl Resolve for OpenInternet {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.filter(|a| !at_home(a.ip())).collect();
            if found.is_empty() {
                return Err(format!("{} has no address in the open internet", name.as_str()).into());
            }
            Ok(Box::new(found.into_iter()) as Addrs)
        })
    }
}

/// How an addon reaches its sites. It remembers cookies for as long as it is kept.
pub fn client(manifest: &Manifest) -> Result<Client> {
    let allowed = manifest.clone();
    let follow = Policy::custom(move |attempt| {
        if attempt.previous().len() > 10 {
            attempt.error("too many redirects")
        } else if attempt.url().host_str().is_some_and(|h| allowed.allows(h)) {
            attempt.follow()
        } else {
            attempt.error("redirected to a site the addon does not name")
        }
    });
    Ok(Client::builder()
        .user_agent("VolnaStream")
        .cookie_store(true)
        .redirect(follow)
        .dns_resolver(Arc::new(OpenInternet))
        .timeout(Duration::from_secs(30))
        .build()?)
}

#[derive(Deserialize)]
struct Request {
    url: String,
    method: String,
    headers: HashMap<String, String>,
    body: Option<String>,
}

async fn send(client: &Client, manifest: &Manifest, request: &str) -> Result<Value> {
    let request: Request = serde_json::from_str(request).context("fetch was given something unexpected")?;
    let url = Url::parse(&request.url).with_context(|| format!("{:?} is not an address", request.url))?;
    let host = url.host_str().unwrap_or_default().to_owned();
    if !matches!(url.scheme(), "http" | "https") || !manifest.allows(&host) {
        bail!("{host} is not among the addon's hosts");
    }
    let mut sent = client.request(Method::from_bytes(request.method.to_uppercase().as_bytes())?, url);
    for (name, value) in &request.headers {
        sent = sent.header(name, value);
    }
    if let Some(body) = request.body {
        sent = sent.body(body);
    }
    let mut answer = sent.send().await.with_context(|| format!("{host} could not be reached"))?;
    let (status, url) = (answer.status().as_u16(), answer.url().to_string());
    let mut headers = HashMap::<String, String>::new();
    for (name, value) in answer.headers() {
        let value = String::from_utf8_lossy(value.as_bytes());
        headers.entry(name.as_str().to_owned()).and_modify(|v| *v += &format!(", {value}")).or_insert_with(|| value.into_owned());
    }
    let mut bytes = Vec::new();
    while let Some(part) = answer.chunk().await.with_context(|| format!("{host}'s answer was cut short"))? {
        bytes.extend_from_slice(&part);
        if bytes.len() > ANSWER {
            bail!("{host}'s answer is too large");
        }
    }
    let charset = headers.get("content-type").and_then(|t| t.split_once("charset=")).map(|(_, c)| c.split(';').next().unwrap_or(c).trim_matches(['"', ' ']));
    let encoding = charset.and_then(|c| encoding_rs::Encoding::for_label(c.as_bytes())).unwrap_or(encoding_rs::UTF_8);
    let text = encoding.decode(&bytes).0;
    Ok(json!({ "status": status, "url": url, "headers": headers, "text": text }))
}

/// Calls a function the addon's script exports, and hands back what it returns. Every call starts
/// the script anew.
pub async fn call(package: Package, client: Client, function: &'static str, args: Value, log: Arc<dyn Fn(&str) + Send + Sync>) -> Result<Value> {
    // The engine keeps to one thread, which a busy script may hold for long.
    let handle = tokio::runtime::Handle::current();
    tokio::task::spawn_blocking(move || {
        handle.block_on(async {
            let run = run(package, client, function, args, log);
            tokio::time::timeout(PATIENCE, run).await.context("The addon did not answer in time")?
        })
    })
    .await
    .context("the addon's script could not be run")?
}

async fn run(package: Package, client: Client, function: &str, args: Value, log: Arc<dyn Fn(&str) + Send + Sync>) -> Result<Value> {
    let runtime = AsyncRuntime::new()?;
    runtime.set_memory_limit(MEMORY).await;
    let end = Instant::now() + PATIENCE;
    runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() > end))).await;
    let (mut names, mut sources) = (BuiltinResolver::default(), BuiltinLoader::default());
    for (name, source) in package.scripts {
        names.add_module(name.as_str());
        sources.add_module(name, source);
    }
    runtime.set_loader(names, sources).await;
    let context = AsyncContext::full(&runtime).await?;
    let manifest = Arc::new(package.manifest);
    let outcome = context
        .async_with(async |ctx| {
            let outcome = ask(&ctx, &client, &manifest, function, &args.to_string(), &log).await;
            outcome.catch(&ctx).map_err(|error| match error {
                CaughtError::Exception(e) => {
                    let message = e.message().unwrap_or_else(|| "the addon failed".into());
                    log(&format!("failed: {message}\n{}", e.stack().unwrap_or_default()));
                    message
                }
                CaughtError::Value(value) => value.get::<String>().unwrap_or_else(|_| "the addon failed".into()),
                CaughtError::Error(error) => error.to_string(),
            })
        })
        .await?
        .map_err(|message| anyhow!(message))?;
    serde_json::from_str(&outcome).context("the addon answered nothing readable")
}

async fn ask<'js>(ctx: &Ctx<'js>, client: &Client, manifest: &Arc<Manifest>, function: &str, args: &str, log: &Arc<dyn Fn(&str) + Send + Sync>) -> rquickjs::Result<String> {
    let globals = ctx.globals();
    let (client, allowed, log) = (client.clone(), manifest.clone(), log.clone());
    globals.set("__log", Func::from(move |text: String| log(&text)))?;
    globals.set(
        "__sleep",
        Func::from(Async(|ms: f64| async move { tokio::time::sleep(Duration::from_millis(ms.clamp(0.0, 1e6) as u64)).await })),
    )?;
    let send = move |request: String| {
        let (client, allowed) = (client.clone(), allowed.clone());
        async move { send(&client, &allowed, &request).await.unwrap_or_else(|e| json!({ "error": format!("{e:#}") })).to_string() }
    };
    globals.set("__send", Func::from(Async(send)))?;
    ctx.eval::<(), _>(PRELUDE)?;
    let module: Object = Module::import(ctx, manifest.main.as_str())?.into_future().await?;
    let function: Function = module.get(function)?;
    let answer: MaybePromise = function.call((ctx.json_parse(args)?,))?;
    let answer: rquickjs::Value = answer.into_future().await?;
    ctx.json_stringify(answer)?.map_or(Ok("null".into()), |text| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::pack;
    use axum::{http::HeaderMap, routing::any, Router};

    fn package(hosts: &str, main: &str) -> Package {
        let manifest = r#"{"api":1,"id":"a","name":"A","version":"1","provides":["magnets"]}"#;
        let mut package = Package::read(&pack(&[("addon.json", manifest), ("main.js", main), ("lib/twice.js", "export default (n) => n * 2")])).unwrap();
        // This machine, which no real package can name.
        package.manifest.hosts = vec![hosts.into()];
        package
    }

    async fn ask(package: Package, args: Value) -> (Result<Value>, String) {
        let said = Arc::new(std::sync::Mutex::new(String::new()));
        let log = said.clone();
        let client = client(&package.manifest).unwrap();
        let outcome = call(package, client, "magnets", args, Arc::new(move |t| *log.lock().unwrap() += t)).await;
        let said = said.lock().unwrap().clone();
        (outcome, said)
    }

    #[tokio::test]
    async fn runs_scripts() {
        let main = "import twice from './lib/twice.js';
            export async function magnets({ n }) {
              console.log('asked', { n });
              await new Promise((done) => setTimeout(done, 5));
              return [twice(n), typeof __send, typeof std, typeof require];
            }";
        let (answer, said) = ask(package("x.test", main), json!({ "n": 21 })).await;
        assert_eq!(answer.unwrap(), json!([42, "undefined", "undefined", "undefined"]));
        assert_eq!(said, r#"asked {"n":21}"#);
        let (answer, _) = ask(package("x.test", "export const magnets = () => ['at once']"), json!(null)).await;
        assert_eq!(answer.unwrap(), json!(["at once"]));
        let (answer, said) = ask(package("x.test", "export async function magnets() { throw new Error('no luck') }"), json!(null)).await;
        assert_eq!(answer.unwrap_err().to_string(), "no luck");
        assert!(said.contains("main.js"), "tells the author where: {said}");
        assert!(ask(package("x.test", "export const other = 1"), json!(null)).await.0.is_err());
        assert!(ask(package("x.test", "not a script"), json!(null)).await.0.is_err());
        let (answer, _) = ask(package("x.test", "export const magnets = () => { const a = []; for (;;) a.push('x'.repeat(1e6) + a.length) }"), json!(null)).await;
        assert!(answer.is_err(), "memory has an end");
        for endless in ["for (;;);", "return new Promise(() => {})"] {
            let (answer, _) = ask(package("x.test", &format!("export const magnets = () => {{ {endless} }}")), json!(null)).await;
            assert!(answer.is_err(), "{endless}");
        }
    }

    #[tokio::test]
    async fn reaches_only_named_sites() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = listener.local_addr().unwrap();
        let echo = |method: Method, headers: HeaderMap, body: String| async move {
            let header = |n: &str| headers.get(n).map(|v| v.to_str().unwrap().to_owned()).unwrap_or_default();
            ([("set-cookie", "seen=1"), ("x-kind", "echo")], json!([method.as_str(), header("x-own"), header("cookie"), body]).to_string())
        };
        let port = at.port();
        let router = Router::new()
            .route("/echo", any(echo))
            .route("/russian", any(|| async { ([("content-type", "text/html; charset=windows-1251")], vec![0xCAu8, 0xE8, 0xED, 0xEE]) }))
            .route("/away", any(move || async move { axum::response::Redirect::to(&format!("http://localhost:{port}/echo")) }));
        tokio::spawn(async move { axum::serve(listener, router).await });
        let main = format!(
            "const at = 'http://{at}';
            const attempt = (url) => fetch(url).then((r) => r.status, (e) => e.message);
            export async function magnets() {{
              const first = await fetch(at + '/echo', {{ method: 'post', headers: {{ 'X-Own': 'o' }}, body: 'b' }});
              const second = await (await fetch(at + '/echo')).json();
              return [first.ok, first.headers.get('X-Kind'), await first.json(), second, await (await fetch(at + '/russian')).text(),
                await attempt(at + '/none'), await attempt('http://localhost:{port}/echo'), await attempt(at + '/away'), await attempt('file:///etc/passwd')];
            }}"
        );
        let answer = ask(package("127.0.0.1", &main), json!(null)).await.0.unwrap();
        assert_eq!(answer[0], json!(true));
        assert_eq!(answer[1], json!("echo"));
        assert_eq!(answer[2], json!(["POST", "o", "", "b"]));
        assert_eq!(answer[3], json!(["GET", "", "seen=1", ""]), "cookies are kept");
        assert_eq!(answer[4], json!("Кино"));
        assert_eq!(answer[5], json!(404));
        assert_eq!(answer[6], json!("localhost is not among the addon's hosts"));
        assert!(answer[7].as_str().unwrap().contains("could not be reached"), "{}", answer[7]);
        assert!(answer[8].as_str().unwrap().contains("not among"), "{}", answer[8]);

        // A name that leads home is no way around it.
        let main = format!("export const magnets = async () => (await fetch('http://localhost:{port}/echo')).status");
        let error = ask(package("localhost", &main), json!(null)).await.0.unwrap_err().to_string();
        assert!(error.contains("no address in the open internet"), "{error}");
    }
}
