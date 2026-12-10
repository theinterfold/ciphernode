// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! What the page asks of its world, whatever carries the asking: the server's routes on a desktop,
//! or, on the published site, a worker in the page that runs a world of its own.

use crate::{
    settings::Setup,
    world::{FlightView, Move, Ran, Recipe, Until, World, MAX_RUN, VERSION},
};
use serde::{Deserialize, Serialize};

/// An answer as HTTP gives it: a status, and a JSON body.
pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Answer {
    fn json(status: u16, value: &impl Serialize) -> Self {
        let body = serde_json::to_vec(value).expect("the views serialize");
        Self { status, body }
    }

    pub fn error(status: u16, message: &str) -> Self {
        Self::json(status, &Reply::<()>::failed(message.to_owned()))
    }
}

/// Answers one of the page's requests: `GET /api/state`, `/api/recipe` or `/api/inspect`, or
/// `POST /api/command`. `query` is the part of the address after `?`.
pub fn answer(world: &mut World, method: &str, path: &str, query: &str, body: &[u8]) -> Answer {
    let param = |name: &str| param(query, name);
    match (method, path) {
        ("GET", "/api/state") => {
            let since = since(world, param("run"), param("since"));
            Answer::json(200, &world.state(since))
        }
        // The run so far, as the recipe that rebuilds it: what a shared link carries. A page that
        // shows an earlier run must not share this one in its name.
        ("GET", "/api/recipe") => match param("run") == Some(world.run_id()) {
            true => Answer::json(200, &world.recipe()),
            false => Answer::error(
                409,
                "this page shows an earlier run. Reload it to share the current one",
            ),
        },
        ("GET", "/api/inspect") => {
            let inspection = param("event")
                .filter(|_| param("run") == Some(world.run_id()))
                .and_then(|event| world.inspect_step(event, param("e3"), param("raw") != Some(0)));
            match inspection {
                Some(inspection) => Answer::json(200, &inspection),
                _ => Answer::error(404, "no such step in this run"),
            }
        }
        ("POST", "/api/command") => command(world, body),
        (_, "/api/command") => Answer::error(405, "send commands with POST"),
        _ => Answer::error(404, "not found"),
    }
}

/// A number in a query string.
fn param(query: &str, name: &str) -> Option<u64> {
    query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        (key == name).then(|| value.parse().ok()).flatten()
    })
}

/// The events a client has not seen: all of them if it saw another run.
fn since(world: &World, run: Option<u64>, since: Option<u64>) -> u64 {
    match run == Some(world.run_id()) {
        true => since.unwrap_or(0),
        false => 0,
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
    /// The world a shared run's recipe makes.
    Replay {
        recipe: Recipe,
    },
    /// Deliver the next `count` things in flight.
    Step {
        count: usize,
    },
    Run {
        until: Until,
    },
    /// A change the world's recipe records: a request, a fault, a setting, or an action on an
    /// item in flight.
    #[serde(untagged)]
    Move(Move),
}

#[derive(Serialize)]
struct Reply<S> {
    ok: bool,
    error: Option<String>,
    ran: Option<Ran>,
    /// What a single Step took off the queue, even when it produced no journal entry.
    #[serde(skip_serializing_if = "Option::is_none")]
    stepped: Option<FlightView>,
    /// The E3 a request asked for: on chain once its call lands.
    requested: Option<u64>,
    /// Something the page should say, as when a shared run comes from another playground.
    note: Option<String>,
    state: Option<S>,
}

impl Reply<()> {
    fn failed(error: String) -> Self {
        Self {
            ok: false,
            error: Some(error),
            ran: None,
            stepped: None,
            requested: None,
            note: None,
            state: None,
        }
    }
}

fn command(world: &mut World, body: &[u8]) -> Answer {
    let envelope: Envelope = match serde_json::from_slice(body) {
        Ok(envelope) => envelope,
        Err(error) => return Answer::error(400, &format!("a malformed command: {error}")),
    };
    // A page that shows an earlier run, such as a second tab after a reset, names items and
    // operators of that run: its changes must not land on this one. It gets this run instead.
    let current = envelope.run == 0 || envelope.run == world.run_id();
    let fresh = matches!(
        envelope.command,
        Command::Reset { .. } | Command::Replay { .. }
    );
    if !current && !fresh {
        let reply = Reply {
            ok: false,
            error: Some("This page showed an earlier run: here is the current one.".into()),
            ran: None,
            stepped: None,
            requested: None,
            note: None,
            state: Some(world.state(0)),
        };
        return Answer::json(409, &reply);
    }
    let mut since = since(world, Some(envelope.run), Some(envelope.since));
    let mut requested = None;
    let mut stepped = None;
    let mut note = None;
    let outcome: Result<Option<Ran>, String> = match envelope.command {
        Command::Reset { setup } => setup.check().map(|()| {
            let run = world.run_id() + 1;
            *world = World::new(setup, run);
            since = 0;
            None
        }),
        Command::Replay { recipe } => World::replay(&recipe, world.run_id() + 1).map(|replayed| {
            if recipe.version != VERSION {
                note = Some(format!(
                    "This run was recorded by playground {}, and this one is {VERSION}: it \
                         may not replay to the same world.",
                    recipe.version
                ));
            }
            *world = replayed;
            since = 0;
            None
        }),
        // A command delivers a run's worth at most, however it asks for steps.
        Command::Step { count } | Command::Move(Move::Steps { count }) => {
            let count = count.clamp(1, MAX_RUN);
            let first = if count == 1 {
                world.next_flight()
            } else {
                None
            };
            world.make(Move::Steps { count }).map(|made| {
                stepped = first;
                made.ran
            })
        }
        Command::Run { until } => world.run(&until).map(Some),
        Command::Move(change) => world.make(change).map(|made| {
            requested = made.requested;
            made.ran
        }),
    };
    let (ok, error, ran) = match outcome {
        Ok(ran) => (true, None, ran),
        Err(error) => (false, Some(error), None),
    };
    let status = if ok { 200 } else { 409 };
    Answer::json(
        status,
        &Reply {
            ok,
            error,
            ran,
            stepped,
            requested,
            note,
            state: Some(world.state(since)),
        },
    )
}
