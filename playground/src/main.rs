// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! The ciphernode playground: a committee of simulated operators in one process, each running the
//! v2 node's machine and engine, drawn and steered in the browser.

mod contracts;
mod server;
mod settings;
mod view;
mod world;

#[cfg(test)]
mod tests;

use settings::Setup;
use std::{
    net::TcpListener,
    process::{Command, ExitCode},
    time::{SystemTime, UNIX_EPOCH},
};
use world::World;

const DEFAULT_PORT: u16 = 4747;

const USAGE: &str = "\
Usage: e3-playground [--port PORT] [--open]

Serves the playground on the loopback interface and prints its address.

  --port PORT  listen on PORT (default 4747; another free port if that one is taken)
  --open       open the playground in the default browser";

fn main() -> ExitCode {
    let mut port = None;
    let mut open = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--port" => match args.next().and_then(|value| value.parse::<u16>().ok()) {
                Some(value) => port = Some(value),
                None => return usage("--port takes a port number"),
            },
            "--open" => open = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            other => return usage(&format!("unknown argument {other}")),
        }
    }
    let listener = match port {
        Some(port) => TcpListener::bind(("127.0.0.1", port)),
        None => TcpListener::bind(("127.0.0.1", DEFAULT_PORT))
            .or_else(|_| TcpListener::bind(("127.0.0.1", 0))),
    };
    let listener = match listener {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("cannot listen: {error}");
            return ExitCode::FAILURE;
        }
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or_default();
    let url = format!("http://127.0.0.1:{port}/");
    println!("The ciphernode playground runs at {url}");
    println!("Stop it with Ctrl-C.");
    if open {
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        if let Err(error) = Command::new(opener).arg(&url).spawn() {
            eprintln!("cannot open a browser ({error}); open {url} yourself");
        }
    }
    // A page left open from an earlier process sees a new run, and starts over.
    let run = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or_default();
    match server::serve(listener, World::new(Setup::default(), run)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("the server stopped: {error}");
            ExitCode::FAILURE
        }
    }
}

fn usage(problem: &str) -> ExitCode {
    eprintln!("{problem}\n\n{USAGE}");
    ExitCode::FAILURE
}
