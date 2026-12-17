use axum::{body::Body, extract::State, http::{HeaderMap, StatusCode}, response::{Html, IntoResponse, Response}, routing::{get, post}, Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{process::Stdio, sync::{atomic::{AtomicU64, Ordering}, Arc}};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, process::Command};

#[derive(Deserialize)]
struct Chat { provider: String, #[serde(default)] url: String, #[serde(default)] key: String,
    #[serde(default)] model: String, messages: Vec<Msg>, #[serde(default)] steps: Option<u8> }
#[derive(Deserialize)]
struct Endpoint { url: String, #[serde(default)] key: String }
#[derive(Deserialize, serde::Serialize)]
struct Msg { role: String, content: String }

fn fail(code: StatusCode, msg: impl ToString) -> Response { (code, msg.to_string()).into_response() }

async fn chat(State(token): State<Arc<String>>, h: HeaderMap, Json(c): Json<Chat>) -> Response {
    if h.get("x-mobi-token").and_then(|v| v.to_str().ok()) != Some(token.as_str()) {
        return fail(StatusCode::UNAUTHORIZED, "Wrong access token. Check Settings.");
    }
    match c.provider.as_str() {
        "claude" => cli(&["claude", "-p", "--permission-mode", "acceptEdits"], &c.messages).await,
        "codex" => cli(&["codex", "exec", "--sandbox", "danger-full-access", "--skip-git-repo-check", "-"], &c.messages).await,
        _ => api(c).await,
    }
}

// One throwaway container per task. Dropping the guard (finish or Stop) removes it.
struct Sandbox(String);
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::process::Command::new("docker").args(["rm", "-f", &self.0])
            .stdout(Stdio::null()).stderr(Stdio::null()).spawn();
    }
}

fn docker(extra: &[&str]) -> (Sandbox, Command) {
    static N: AtomicU64 = AtomicU64::new(0);
    let name = format!("mobi-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed));
    let work = std::env::var("MOBI_DIR").unwrap_or_else(|_| "mobi-work".into());
    let mut cmd = Command::new("docker");
    cmd.args(["run", "--rm", "-i", "--name", &name, "--cap-drop=ALL", "--security-opt=no-new-privileges",
        "--pids-limit=256", "--memory=2g", "--memory-swap=2g", "--cpus=2",
        "--read-only", "--init", "--pull=never", "--user=1000:1000", "--ulimit=nofile=1024:1024", "--ulimit=core=0",
        "--tmpfs=/tmp:rw,nosuid,nodev,size=512m", "-e", "HOME=/home/node",
        &format!("--runtime={}", std::env::var("MOBI_RUNTIME").unwrap_or_else(|_| "runc".into())), "-v", &format!("{work}:/work")])
        .args(extra).arg("mobi-sandbox").kill_on_drop(true);
    (Sandbox(name), cmd)
}

// Claude Code and Codex run inside the sandbox. Their logins live in the mobi-home volume.
async fn cli(args: &[&str], msgs: &[Msg]) -> Response {
    let prompt: String = msgs.iter().map(|m| format!("{}: {}\n\n", m.role, m.content)).collect();
    let (guard, mut cmd) = docker(&["-v", "mobi-home:/home/node", "--network=mobi-net",
        "-e", "HTTPS_PROXY=http://mobi-proxy:3128", "-e", "HTTP_PROXY=http://mobi-proxy:3128"]);
    let mut child = match cmd.args(["timeout", "900"]).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => return fail(StatusCode::BAD_GATEWAY, format!("Could not start Docker: {e}")),
    };
    let mut stdin = child.stdin.take().unwrap();
    if let Err(e) = stdin.write_all(prompt.as_bytes()).await { return fail(StatusCode::BAD_GATEWAY, e); }
    drop(stdin);
    let mut out = child.stdout.take().unwrap();
    let mut err = child.stderr.take().unwrap();
    let s = async_stream::stream! {
        let _guard = guard;
        let errors = tokio::spawn(async move { let mut s = String::new(); let _ = err.read_to_string(&mut s).await; s });
        let mut buf = [0u8; 4096];
        while let Ok(n) = out.read(&mut buf).await {
            if n == 0 { break; }
            yield Ok::<_, std::io::Error>(buf[..n].to_vec());
        }
        if !child.wait().await.map(|s| s.success()).unwrap_or(false) {
            yield Ok(format!("\n\nError: {}", errors.await.unwrap_or_default()).into_bytes());
        }
    };
    Body::from_stream(s).into_response()
}

// Model commands get no network and no logins, only the project folder.
async fn shell(command: &str) -> String {
    let (_guard, mut cmd) = docker(&["--network=none", "--tmpfs=/home/node:rw,nosuid,nodev,size=64m"]);
    cmd.args(["sh", "-c", r#"timeout 120 sh -c "$1" 2>&1 | head -c 8000; true"#, "sh", command]);
    match cmd.output().await {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        Ok(o) => format!("Sandbox failed: {}", String::from_utf8_lossy(&o.stderr)),
        Err(e) => format!("Could not start Docker: {e}"),
    }
}

async fn ask(url: &str, key: &str, body: &Value) -> Result<Value, String> {
    let mut req = reqwest::Client::new().post(url).json(body);
    if !key.is_empty() { req = req.bearer_auth(key); }
    let res = req.send().await.map_err(|e| e.to_string())?;
    let status = res.status();
    let text = res.text().await.map_err(|e| e.to_string())?;
    if !status.is_success() { return Err(format!("Provider returned {status}: {text}")); }
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

// Agent loop for any OpenAI-compatible model that supports tool calls.
async fn api(c: Chat) -> Response {
    let url = format!("{}/chat/completions", c.url.trim_end_matches('/'));
    let mut msgs = vec![json!({"role": "system", "content": "You are a coding agent. Use the shell tool to read, edit and test files in /work. There is no network."})];
    msgs.extend(c.messages.iter().map(|m| json!(m)));
    let tools = json!([{"type": "function", "function": {"name": "shell", "description": "Run a shell command in the sandbox",
        "parameters": {"type": "object", "properties": {"command": {"type": "string"}}, "required": ["command"]}}}]);
    let s = async_stream::stream! {
        for _ in 0..c.steps.unwrap_or(15).clamp(1, 50) {
            let body = json!({"model": c.model, "messages": msgs, "tools": tools});
            let reply = match ask(&url, &c.key, &body).await {
                Ok(v) => v["choices"][0]["message"].clone(),
                Err(e) => { yield Ok::<_, std::io::Error>(format!("Error: {e}")); return; }
            };
            if let Some(t) = reply["content"].as_str() { yield Ok(t.to_string()); }
            let calls = reply["tool_calls"].as_array().cloned().unwrap_or_default();
            if calls.is_empty() { return; }
            msgs.push(reply);
            for call in calls {
                let args: Value = serde_json::from_str(call["function"]["arguments"].as_str().unwrap_or("")).unwrap_or_default();
                let command = args["command"].as_str().unwrap_or("");
                yield Ok(format!("\n```sh\n{command}\n```\n"));
                let output = shell(command).await;
                yield Ok(format!("```output\n{output}\n```\n"));
                msgs.push(json!({"role": "tool", "tool_call_id": call["id"], "content": output}));
            }
        }
        yield Ok("\nStopped at the step limit. Send \"continue\" to go on.".to_string());
    };
    Body::from_stream(s).into_response()
}

async fn models(State(token): State<Arc<String>>, h: HeaderMap, Json(e): Json<Endpoint>) -> Response {
    if h.get("x-mobi-token").and_then(|v| v.to_str().ok()) != Some(token.as_str()) {
        return fail(StatusCode::UNAUTHORIZED, "Wrong access token.");
    }
    let mut req = reqwest::Client::new().get(format!("{}/models", e.url.trim_end_matches('/')));
    if !e.key.is_empty() { req = req.bearer_auth(e.key); }
    match async { req.send().await?.error_for_status()?.json::<Value>().await }.await {
        Ok(v) => Json(v["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str()).collect::<Vec<_>>()).into_response(),
        Err(e) => fail(StatusCode::BAD_GATEWAY, e),
    }
}

#[tokio::main]
async fn main() {
    let token = std::env::var("MOBI_TOKEN").ok().filter(|t| t.len() >= 8)
        .expect("Set MOBI_TOKEN to a secret of 8+ characters");
    let addr = std::env::var("MOBI_ADDR").unwrap_or_else(|_| "127.0.0.1:7777".into());
    let app = Router::new()
        .route("/", get(|| async { Html(include_str!("../web/index.html")) }))
        .route("/icon.svg", get(|| async { ([("content-type", "image/svg+xml")], include_str!("../assets/icon.svg")) }))
        .route("/manifest.json", get(|| async { ([("content-type", "application/manifest+json")], include_str!("../assets/manifest.json")) }))
        .route("/style.css", get(|| async { ([("content-type", "text/css")], include_str!("../web/style.css")) }))
        .route("/api/chat", post(chat))
        .route("/api/models", post(models))
        .with_state(Arc::new(token));
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("Cannot bind address");
    println!("Mobi Agents on http://{addr}");
    axum::serve(listener, app).await.expect("Server stopped");
}
