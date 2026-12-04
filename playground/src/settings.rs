// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! What the person at the page can set: the world a run starts with, the terms of each E3, how
//! the network carries gossip, and how long work and calls take. Every value is checked here, so
//! the world takes only settings it can run.

use e3_committee::CiphernodesCommitteeSize;
use e3_protocol::UnixSecs;
use rand::Rng;
use serde::{Deserialize, Serialize};

/// Enough for a Small committee, 19 members, with a few operators the lottery leaves out.
pub const MAX_OPERATORS: u64 = 24;
/// The longest time any setting names: a week.
const LONGEST: UnixSecs = 7 * 24 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Minimum,
    Micro,
    Small,
}

impl Size {
    pub fn committee(self) -> CiphernodesCommitteeSize {
        match self {
            Size::Minimum => CiphernodesCommitteeSize::Minimum,
            Size::Micro => CiphernodesCommitteeSize::Micro,
            Size::Small => CiphernodesCommitteeSize::Small,
        }
    }
}

/// A duration each delivery draws at random, from `min` to `max` seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub min: UnixSecs,
    pub max: UnixSecs,
}

impl Span {
    pub const fn fixed(secs: UnixSecs) -> Self {
        Self {
            min: secs,
            max: secs,
        }
    }

    pub fn draw(self, rng: &mut impl Rng) -> UnixSecs {
        rng.random_range(self.min..=self.max)
    }

    fn check(self, what: &str) -> Result<(), String> {
        if self.min > self.max {
            return Err(format!("{what}: the shortest is longer than the longest"));
        }
        if self.max > LONGEST {
            return Err(format!("{what}: at most a week"));
        }
        Ok(())
    }
}

fn chance(value: f64, what: &str) -> Result<(), String> {
    match (0.0..=1.0).contains(&value) {
        true => Ok(()),
        false => Err(format!("{what} is a chance from 0 to 1")),
    }
}

/// What a request fixes for its E3. Every time counts from an event of that E3.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terms {
    pub size: Size,
    /// How long the requester computes after the key's publication; it never publishes when
    /// `None`.
    pub compute: Option<UnixSecs>,
    /// The randomness provider fulfills this long after the request.
    pub seed: UnixSecs,
    /// Tickets count until this long after the request.
    pub tickets: UnixSecs,
    /// The request's DKG window, from the ticket deadline: the DKG deadline is its end.
    pub dkg: UnixSecs,
    /// How long the requester has, from the key's publication, to publish the ciphertext.
    pub compute_window: UnixSecs,
    /// How long the committee has, from the ciphertext's publication, to publish the plaintext.
    pub decryption_window: UnixSecs,
}

impl Default for Terms {
    fn default() -> Self {
        Self {
            size: Size::Minimum,
            compute: Some(300),
            seed: 4,
            tickets: 99,
            dkg: 10_000,
            compute_window: 3_600,
            decryption_window: 3_600,
        }
    }
}

impl Terms {
    pub fn check(&self) -> Result<(), String> {
        if self.seed == 0 || self.seed >= self.tickets {
            return Err("the seed comes after the request and before the ticket deadline".into());
        }
        if self.tickets > LONGEST {
            return Err("the ticket window is at most a week".into());
        }
        let windows = [
            (self.dkg, "the DKG window"),
            (self.compute_window, "the compute window"),
            (self.decryption_window, "the decryption window"),
        ];
        for (window, what) in windows {
            if !(1..=LONGEST).contains(&window) {
                return Err(format!("{what} is 1 s to a week"));
            }
        }
        if self
            .compute
            .is_some_and(|compute| !(1..=LONGEST).contains(&compute))
        {
            return Err("the requester computes for 1 s to a week".into());
        }
        Ok(())
    }
}

/// One operator's own link to the others, on top of the network's.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Link {
    pub operator: u64,
    /// Seconds added to every gossip message to or from the operator.
    pub latency: UnixSecs,
    /// The chance that a gossip message to or from the operator is lost on its link.
    pub drop: f64,
    /// Cut off: the network is split between the operators whose links are cut and the others,
    /// and no gossip or blob crosses the split. The chain stays reachable from both sides.
    pub cut: bool,
}

impl Default for Link {
    fn default() -> Self {
        Self {
            operator: 0,
            latency: 0,
            drop: 0.0,
            cut: false,
        }
    }
}

/// How the network carries gossip between operators.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Network {
    /// How long a gossip message takes from one peer to another.
    pub latency: Span,
    /// The chance that a gossip message never reaches a peer.
    pub drop: f64,
    /// The chance that a gossip message reaches a peer twice.
    pub duplicate: f64,
    /// Operators whose link differs from the network's.
    pub links: Vec<Link>,
}

impl Default for Network {
    fn default() -> Self {
        Self {
            latency: Span::fixed(1),
            drop: 0.0,
            duplicate: 0.0,
            links: Vec::new(),
        }
    }
}

impl Network {
    pub fn check(&self, operators: u64) -> Result<(), String> {
        self.latency.check("the gossip latency")?;
        if self.latency.min == 0 {
            return Err("gossip takes at least a second".into());
        }
        chance(self.drop, "the loss")?;
        chance(self.duplicate, "the duplication")?;
        for link in &self.links {
            if !(1..=operators).contains(&link.operator) {
                return Err(format!("there is no operator {}", link.operator));
            }
            if link.latency > LONGEST {
                return Err("a link adds at most a week".into());
            }
            chance(link.drop, "a link's loss")?;
        }
        Ok(())
    }

    pub fn link(&self, operator: u64) -> Link {
        self.links
            .iter()
            .copied()
            .find(|link| link.operator == operator)
            .unwrap_or(Link {
                operator,
                ..Link::default()
            })
    }
}

/// How long the work of a node and the chain take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timing {
    /// Jobs that make proofs: a key, shares, a decryption key, a fold, an aggregate.
    pub proving: Span,
    /// Jobs that check what a member sent.
    pub checking: Span,
    /// Fetches: a peer's blobs, the ciphertext, an eligibility read.
    pub fetching: Span,
    /// From a call's submission to the block that holds it.
    pub inclusion: Span,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            proving: Span::fixed(1),
            checking: Span::fixed(1),
            fetching: Span::fixed(1),
            inclusion: Span::fixed(1),
        }
    }
}

impl Timing {
    pub fn check(&self) -> Result<(), String> {
        let spans = [
            (self.proving, "proving"),
            (self.checking, "checking"),
            (self.fetching, "fetching"),
            (self.inclusion, "inclusion"),
        ];
        for (span, what) in spans {
            span.check(what)?;
            if span.min == 0 {
                return Err(format!("{what} takes at least a second"));
            }
        }
        Ok(())
    }
}

/// What a new world starts with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub operators: u64,
    /// Fixes the first committee seed, the delays and the mock jobs' bytes.
    pub seed: u64,
    /// The engine snapshots a node's state every this many steps.
    pub snapshot_every: u64,
    /// Each operator's ticket balance in the registry.
    pub tickets: u64,
    /// The first E3's terms.
    pub terms: Terms,
    pub network: Network,
    pub timing: Timing,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            operators: 4,
            seed: 7,
            snapshot_every: 10,
            tickets: 10,
            terms: Terms::default(),
            network: Network::default(),
            timing: Timing::default(),
        }
    }
}

impl Setup {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=MAX_OPERATORS).contains(&self.operators) {
            return Err(format!("a world has 1 to {MAX_OPERATORS} operators"));
        }
        if !(1..=1_000).contains(&self.snapshot_every) {
            return Err("snapshots come every 1 to 1,000 steps".into());
        }
        if self.tickets > 1_000 {
            return Err("an operator holds at most 1,000 tickets".into());
        }
        self.terms.check()?;
        self.network.check(self.operators)?;
        self.timing.check()
    }
}
