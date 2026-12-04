// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! A small HTTP server on the loopback interface: the page and its assets, the repository's
//! architecture explorer (so the page can open the book), and a JSON API over one shared world.
//!
//! Only this machine can connect. A web page elsewhere could still make the browser send requests
//! here, so the server answers only requests addressed to its own host and port, and takes
//! commands only as JSON from its own origin.

use crate::{
    settings::{Network, Setup, Terms, Timing},
    world::{Ran, Until, World, MAX_RUN},
};
use e3_protocol::UnixSecs;
use serde::{Deserialize, Serialize};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

const HTML: &str = "text/html; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";

/// The page's files: their name under `web/`, their type, and the copy built in.
const PAGE: &[(&str, &str, &str)] = &[
    ("index.html", HTML, include_str!("../web/index.html")),
    ("app.css", CSS, include_str!("../web/app.css")),
    ("theme.js", JS, include_str!("../web/theme.js")),
    ("app.js", JS, include_str!("../web/app.js")),
    ("inspector.js", JS, include_str!("../web/inspector.js")),
    ("settings.js", JS, include_str!("../web/settings.js")),
    ("tour.js", JS, include_str!("../web/tour.js")),
];
const FONT: &[u8] = include_bytes!("../../docs/explorer/fonts/openmono-regular-latin.woff2");
const FONT_BOLD: &[u8] = include_bytes!("../../docs/explorer/fonts/openmono-bold-latin.woff2");
const WORDMARK: &[u8] = include_bytes!("../../docs/explorer/fonts/opencode-wordmark.woff2");

/// The largest request the server reads: commands are small.
const MAX_REQUEST: u64 = 256 * 1024;

const PAGE_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self'; \
    font-src 'self'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; \
    form-action 'none'; frame-ancestors 'none'";

struct Shared {
    world: Mutex<World>,
    port: u16,
    explorer: PathBuf,
}

pub fn serve(listener: TcpListener, world: World) -> io::Result<()> {
    let port = listener.local_addr()?.port();
    let explorer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/explorer");
    let shared = Arc::new(Shared {
        world: Mutex::new(world),
        port,
        explorer,
    });
    for stream in listener.incoming() {
        let Ok(stream) = stream else {
            continue;
        };
        let shared = shared.clone();
        std::thread::spawn(move || {
            if let Err(error) = handle(&shared, stream) {
                if error.kind() != io::ErrorKind::WouldBlock {
                    eprintln!("a request failed: {error}");
                }
            }
        });
    }
    Ok(())
}

struct Request {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    fn param(&self, name: &str) -> Option<u64> {
        self.query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=')?;
            (key == name).then(|| value.parse().ok()).flatten()
        })
    }
}

struct Response {
    status: u16,
    content_type: &'static str,
    body: Vec<u8>,
    policy: bool,
}

impl Response {
    fn new(status: u16, content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            content_type,
            body: body.into(),
            policy: false,
        }
    }

    fn json(status: u16, value: &impl Serialize) -> Self {
        let body = serde_json::to_vec(value).expect("the views serialize");
        Self::new(status, "application/json", body)
    }

    fn error(status: u16, message: &str) -> Self {
        Self::json(status, &Reply::<()>::failed(message.to_owned()))
    }

    fn page(content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            policy: true,
            ..Self::new(200, content_type, body)
        }
    }
}

fn handle(shared: &Shared, stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let mut writer = stream.try_clone()?;
    let response = match read(stream)? {
        Some(request) => route(shared, &request),
        None => return Ok(()),
    };
    write(&mut writer, response)
}

fn read(stream: TcpStream) -> io::Result<Option<Request>> {
    let mut reader = BufReader::new(stream.take(MAX_REQUEST));
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return Ok(None);
    };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut request = Request {
        method: method.to_owned(),
        path: path.to_owned(),
        query: query.to_owned(),
        headers: Vec::new(),
        body: Vec::new(),
    };
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            request
                .headers
                .push((name.trim().to_owned(), value.trim().to_owned()));
        }
    }
    let length: usize = request
        .header("content-length")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    request.body.resize(length, 0);
    reader.read_exact(&mut request.body)?;
    Ok(Some(request))
}

fn write(stream: &mut TcpStream, response: Response) -> io::Result<()> {
    let reason = match response.status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        415 => "Unsupported Media Type",
        _ => "Error",
    };
    let mut head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n",
        response.status,
        response.content_type,
        response.body.len()
    );
    if response.policy {
        head.push_str(&format!("Content-Security-Policy: {PAGE_POLICY}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(&response.body)?;
    stream.flush()
}

/// Whether a host or origin names this server.
fn ours(shared: &Shared, authority: &str) -> bool {
    let port = shared.port;
    authority == format!("127.0.0.1:{port}") || authority == format!("localhost:{port}")
}

fn route(shared: &Shared, request: &Request) -> Response {
    // A name that resolves to the loopback address elsewhere still reaches us with that name.
    if !request
        .header("host")
        .is_some_and(|host| ours(shared, host))
    {
        return Response::error(403, "this server answers only at its loopback address");
    }
    match (request.method.as_str(), request.path.as_str()) {
        ("GET", "/") => page("index.html"),
        ("GET", path)
            if PAGE
                .iter()
                .any(|(name, _, _)| path.strip_prefix('/') == Some(name)) =>
        {
            page(&path[1..])
        }
        ("GET", "/fonts/openmono-regular-latin.woff2") => Response::page("font/woff2", FONT),
        ("GET", "/fonts/openmono-bold-latin.woff2") => Response::page("font/woff2", FONT_BOLD),
        ("GET", "/fonts/opencode-wordmark.woff2") => Response::page("font/woff2", WORDMARK),
        ("GET", "/api/state") => {
            let world = shared.world.lock().expect("the world lock");
            let since = since(&world, request.param("run"), request.param("since"));
            Response::json(200, &world.state(since))
        }
        ("GET", "/api/inspect") => {
            let world = shared.world.lock().expect("the world lock");
            let inspection = request
                .param("event")
                .and_then(|event| world.inspect(event));
            match inspection {
                Some(inspection) if request.param("run") == Some(world.run_id()) => {
                    Response::json(200, &inspection)
                }
                _ => Response::error(404, "no such step in this run"),
            }
        }
        ("POST", "/api/command") => command(shared, request),
        ("GET", path) if path == "/explorer" || path.starts_with("/explorer/") => {
            let file = path.strip_prefix("/explorer").unwrap_or(path);
            explorer(shared, file.strip_prefix('/').unwrap_or(file))
        }
        (_, "/api/command") => Response::error(405, "send commands with POST"),
        _ => Response::error(404, "not found"),
    }
}

/// One of the page's files.
fn page(name: &str) -> Response {
    let (_, content_type, built) = PAGE
        .iter()
        .find(|(file, _, _)| *file == name)
        .expect("a file of the page");
    Response::page(content_type, asset(name, built))
}

/// A page file. A debug build reads it from the checkout at each request, so an edit shows on the
/// next reload; a release build serves the copy it was built with.
fn asset(name: &str, built: &str) -> Vec<u8> {
    let live = cfg!(debug_assertions)
        .then(|| std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("web").join(name)).ok())
        .flatten();
    live.unwrap_or_else(|| built.as_bytes().to_vec())
}

/// The events a client has not seen: all of them if it saw another run.
fn since(world: &World, run: Option<u64>, since: Option<u64>) -> u64 {
    match run == Some(world.run_id()) {
        true => since.unwrap_or(0),
        false => 0,
    }
}

/// Files of the architecture explorer, read from the repository.
fn explorer(shared: &Shared, file: &str) -> Response {
    let file = if file.is_empty() { "index.html" } else { file };
    let plain = |name: &str| {
        !name.is_empty()
            && !name.starts_with('.')
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    };
    let allowed = match file.split_once('/') {
        Some(("fonts", name)) => plain(name),
        Some(_) => false,
        None => plain(file),
    };
    let content_type = match Path::new(file).extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("woff2") => "font/woff2",
        Some("txt") => "text/plain; charset=utf-8",
        _ => return Response::error(404, "not found"),
    };
    if !allowed {
        return Response::error(404, "not found");
    }
    match std::fs::read(shared.explorer.join(file)) {
        Ok(bytes) => Response::new(200, content_type, bytes),
        Err(_) => Response::error(404, "the explorer is not in this checkout"),
    }
}

#[derive(Deserialize)]
struct Envelope {
    #[serde(default)]
    since: u64,
    #[serde(default)]
    run: u64,
    command: Command,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Command {
    /// A new world.
    Reset {
        setup: Setup,
    },
    /// Deliver the next `count` things in flight.
    Step {
        count: usize,
    },
    Run {
        until: Until,
    },
    /// A new E3 on `terms`.
    Request {
        terms: Terms,
    },
    Crash {
        operator: u64,
    },
    Down {
        operator: u64,
    },
    Up {
        operator: u64,
    },
    Stall {
        operator: u64,
        on: bool,
    },
    Cheat {
        operator: u64,
        on: bool,
    },
    Lag {
        operator: u64,
        secs: UnixSecs,
    },
    /// The operator takes no new E3, or takes them again.
    Drain {
        operator: u64,
        on: bool,
    },
    /// The bonding registry changes the operator's ticket balance or activity.
    Registry {
        operator: u64,
        #[serde(default)]
        tickets: Option<u64>,
        #[serde(default)]
        active: Option<bool>,
    },
    Network {
        network: Network,
    },
    Timing {
        timing: Timing,
    },
    /// Drop, delay, duplicate, expedite or fail one item in flight.
    Act {
        item: u64,
        action: String,
        #[serde(default)]
        secs: UnixSecs,
    },
}

#[derive(Serialize)]
struct Reply<S> {
    ok: bool,
    error: Option<String>,
    ran: Option<Ran>,
    /// The E3 a request asked for: on chain once its call lands.
    requested: Option<u64>,
    state: Option<S>,
}

impl Reply<()> {
    fn failed(error: String) -> Self {
        Self {
            ok: false,
            error: Some(error),
            ran: None,
            requested: None,
            state: None,
        }
    }
}

fn command(shared: &Shared, request: &Request) -> Response {
    if let Some(origin) = request.header("origin") {
        let ours = origin
            .strip_prefix("http://")
            .is_some_and(|authority| ours(shared, authority));
        if !ours {
            return Response::error(403, "commands come only from the playground's own page");
        }
    }
    let json = request
        .header("content-type")
        .is_some_and(|value| value.starts_with("application/json"));
    if !json {
        return Response::error(415, "commands are JSON");
    }
    let envelope: Envelope = match serde_json::from_slice(&request.body) {
        Ok(envelope) => envelope,
        Err(error) => return Response::error(400, &format!("a malformed command: {error}")),
    };
    let mut world = shared.world.lock().expect("the world lock");
    let mut since = since(&world, Some(envelope.run), Some(envelope.since));
    let mut requested = None;
    let outcome: Result<Option<Ran>, String> = match envelope.command {
        Command::Reset { setup } => setup.check().map(|()| {
            let run = world.run_id() + 1;
            *world = World::new(setup, run);
            since = 0;
            None
        }),
        Command::Step { count } => {
            let count = count.clamp(1, MAX_RUN);
            world.run(&Until::Steps { count }).map(Some)
        }
        Command::Run { until } => world.run(&until).map(Some),
        Command::Request { terms } => world.request(terms).map(|e3| {
            requested = Some(e3);
            None
        }),
        Command::Crash { operator } => world.crash(operator).map(|()| None),
        Command::Down { operator } => world.set_online(operator, false).map(|()| None),
        Command::Up { operator } => world.set_online(operator, true).map(|()| None),
        Command::Stall { operator, on } => world.set_stalled(operator, on).map(|()| None),
        Command::Cheat { operator, on } => world.set_faulty(operator, on).map(|()| None),
        Command::Lag { operator, secs } => world.set_lag(operator, secs).map(|()| None),
        Command::Drain { operator, on } => world.set_draining(operator, on).map(|()| None),
        Command::Registry {
            operator,
            tickets,
            active,
        } => world.set_registry(operator, tickets, active).map(|()| None),
        Command::Network { network } => world.set_network(network).map(|()| None),
        Command::Timing { timing } => world.set_timing(timing).map(|()| None),
        Command::Act { item, action, secs } => world.act(item, &action, secs).map(|()| None),
    };
    let (ok, error, ran) = match outcome {
        Ok(ran) => (true, None, ran),
        Err(error) => (false, Some(error), None),
    };
    let status = if ok { 200 } else { 409 };
    Response::json(
        status,
        &Reply {
            ok,
            error,
            ran,
            requested,
            state: Some(world.state(since)),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shared() -> Shared {
        Shared {
            world: Mutex::new(World::new(Setup::default(), 1)),
            port: 4747,
            explorer: Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/explorer"),
        }
    }

    fn request(method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Request {
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        Request {
            method: method.into(),
            path: path.into(),
            query: query.into(),
            headers: headers
                .iter()
                .map(|(name, value)| ((*name).into(), (*value).into()))
                .collect(),
            body: body.as_bytes().to_vec(),
        }
    }

    const HOST: (&str, &str) = ("Host", "127.0.0.1:4747");
    const JSON: (&str, &str) = ("Content-Type", "application/json");
    const STEP: &str = r#"{"since":0,"run":1,"command":{"op":"step","count":3}}"#;

    #[test]
    fn a_request_under_another_host_name_is_refused() {
        let shared = shared();
        let rebound = request(
            "GET",
            "/api/state",
            &[("Host", "attacker.example:4747")],
            "",
        );
        assert_eq!(route(&shared, &rebound).status, 403);
        assert_eq!(
            route(&shared, &request("GET", "/", &[HOST], "")).status,
            200
        );
    }

    #[test]
    fn a_command_from_another_origin_or_not_in_json_is_refused() {
        let shared = shared();
        let origin = ("Origin", "http://attacker.example");
        let foreign = request("POST", "/api/command", &[HOST, JSON, origin], STEP);
        assert_eq!(route(&shared, &foreign).status, 403);
        let form = ("Content-Type", "text/plain");
        assert_eq!(
            route(
                &shared,
                &request("POST", "/api/command", &[HOST, form], STEP)
            )
            .status,
            415
        );
    }

    #[test]
    fn a_command_steps_the_world_and_returns_what_it_delivered() {
        let shared = shared();
        let origin = ("Origin", "http://127.0.0.1:4747");
        let response = route(
            &shared,
            &request("POST", "/api/command", &[HOST, JSON, origin], STEP),
        );
        assert_eq!(response.status, 200);
        let reply: serde_json::Value = serde_json::from_slice(&response.body).expect("JSON");
        assert_eq!(reply["ok"], true);
        assert_eq!(reply["ran"]["steps"], 3);
        let events = reply["state"]["events"].as_array().expect("events");
        assert!(events.iter().any(|event| event["type"] == "tx"));
    }

    #[test]
    fn a_request_names_the_e3_it_asked_for() {
        let shared = shared();
        let origin = ("Origin", "http://127.0.0.1:4747");
        let body = r#"{"since":0,"run":1,"command":{"op":"request","terms":{"size":"minimum",
            "compute":300,"seed":4,"tickets":99,"dkg":10000,"compute_window":3600,
            "decryption_window":3600}}}"#;
        let response = route(
            &shared,
            &request("POST", "/api/command", &[HOST, JSON, origin], body),
        );
        assert_eq!(response.status, 200);
        let reply: serde_json::Value = serde_json::from_slice(&response.body).expect("JSON");
        // The world requests E3 1 as it starts: this one is the second.
        assert_eq!(reply["requested"], 2);
    }

    #[test]
    fn the_explorer_serves_only_its_own_files() {
        let shared = shared();
        for file in [
            "/explorer/",
            "/explorer/explorer.js",
            "/explorer/explorer.css",
        ] {
            let response = route(&shared, &request("GET", file, &[HOST], ""));
            assert_eq!(response.status, 200, "{file}");
        }
        assert_eq!(explorer(&shared, "").status, 200);
        assert_eq!(
            explorer(&shared, "fonts/openmono-bold-latin.woff2").status,
            200
        );
        for escape in [
            "../Cargo.toml",
            "fonts/../../Cargo.toml",
            ".hidden.js",
            "a/b/c.js",
        ] {
            assert_eq!(explorer(&shared, escape).status, 404, "{escape}");
        }
    }
}
