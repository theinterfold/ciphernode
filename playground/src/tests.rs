// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! What the playground's world does: the same committee as the book's Appendix E, and the faults
//! the page offers, each still ending the E3 everywhere.

use crate::{
    contracts::Contracts,
    settings::{Link, Network, Setup, Size, Span, Terms, Timing},
    world::{Body, Move, Recipe, TxView, Until, World},
};
use alloy_primitives::{Address, Bytes, B256};
use e3_protocol::{
    accusation::{SignedVote, Vote},
    node::{Stage, Transaction},
    proof::ProofType,
    testing::{address, e3, proof},
    UnixSecs,
};

fn world(setup: Setup) -> World {
    World::new(setup, 1)
}

fn until(world: &mut World, until: Until) {
    let ran = world.run(&until).expect("a valid wait");
    assert!(
        ran.reached,
        "{until:?} not reached after {} steps",
        ran.steps
    );
}

fn stage(world: &mut World, stage: &str) {
    until(
        world,
        Until::Stage {
            e3: 1,
            stage: stage.into(),
        },
    );
}

fn ended(world: &mut World) {
    until(world, Until::Ended { e3: 1 });
}

/// The operator `party` of E3 1's committee, which the chain orders by address.
fn party(world: &World, party: usize) -> u64 {
    world.committee(1).expect("a finalized committee")[party]
}

/// Operator `lane`'s steps for E3 1 up to `last` inclusive, as `input name` pairs.
fn steps(world: &World, lane: u64, last: u64) -> Vec<(u64, String)> {
    world
        .events()
        .iter()
        .filter(|event| event.lane == lane && !event.setup && event.at <= last)
        .filter_map(|event| match &event.body {
            Body::Step(step) => {
                Some((event.at, format!("{} {}", step.input.kind, step.input.name)))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_default_committee_is_the_one_of_appendix_e() {
    let mut world = world(Setup::default());
    stage(&mut world, "KeyPublished");
    // Operators 4, 3 and 1 are parties 0, 1 and 2; party 0 aggregates.
    assert_eq!(world.committee(1), Some(vec![4, 3, 1]));
    assert_eq!(world.key_publisher(1), Some(4));
    ended(&mut world);
    assert_eq!(world.stage(1), Some(Stage::Complete));
}

#[test]
fn the_aggregator_steps_as_appendix_e_shows_until_the_key() {
    let mut world = world(Setup::default());
    stage(&mut world, "KeyPublished");
    until(&mut world, Until::Steps { count: 8 });
    let expected: Vec<(u64, &str)> = vec![
        (1, "chain E3Requested"),
        (5, "chain SeedReady"),
        (101, "tick Tick"),
        (102, "chain CommitteeFinalized"),
        (103, "job EncryptionKeyMade"),
        (103, "signed EncryptionKeyProof"),
        (104, "announced EncryptionKey"),
        (104, "announced EncryptionKey"),
        (105, "peer EncryptionKey"),
        (105, "peer EncryptionKey"),
        (106, "job EncryptionKeyChecked"),
        (106, "job EncryptionKeyChecked"),
        (107, "job SharesMade"),
        (107, "signed DealerProofs"),
        // The network hands op 4 only the shares addressed to it.
        (108, "announced Shares"),
        (108, "announced Shares"),
        (109, "peer Shares"),
        (109, "peer Shares"),
        (110, "job SharesChecked"),
        (110, "job SharesChecked"),
        (111, "announced Ready"),
        (111, "announced Ready"),
        (112, "job DecryptionKeyMade"),
        (112, "signed DecryptionKeyProofs"),
        (113, "job ProofsFolded"),
        (113, "signed FoldAttestation"),
        (114, "announced DecryptionKey"),
        (115, "peer DecryptionKey"),
        (115, "announced NodeFold"),
        (116, "announced Keyshare"),
        (116, "job DecryptionKeyChecked"),
        (116, "peer NodeFold"),
        (117, "peer Keyshare"),
        (118, "job KeyshareChecked"),
        (118, "job KeyshareChecked"),
        (118, "job RosterFolded"),
        (119, "job RosterFolded"),
        (120, "job KeyAggregated"),
        (121, "chain KeyPublished"),
    ];
    let mut actual = steps(&world, 4, 121);
    let mut expected: Vec<(u64, String)> = expected
        .into_iter()
        .map(|(at, s)| (at, s.to_owned()))
        .collect();
    // Within one second the order of independent deliveries is the simulator's own.
    actual.sort();
    expected.sort();
    assert_eq!(actual, expected);
}

#[test]
fn seed_reads_show_the_logged_value_and_the_effects_of_that_entry() {
    let mut world = world(Setup {
        seed: 9_007_199_254_740_993,
        ..Setup::default()
    });
    ended(&mut world);
    let tx = call(&world, "FulfillRandomness");
    let state = tx.state.as_ref().unwrap();
    assert_eq!(state.stage, Stage::Requested);
    assert!(state.committee.is_none());
    let fact = &tx.facts[0];
    let seed = "9007199254740993";
    assert!(fact.detail.contains(seed));
    let read = world
        .events()
        .iter()
        .find(|e| e.lane == 4 && matches!(&e.body, Body::Step(s) if s.log == Some(fact.log)))
        .unwrap();
    let step = world.inspect_step(read.id, None, false).unwrap();
    let fields = serde_json::to_value(step).unwrap();
    assert_eq!(fields["stage"], "Requested");
    assert_eq!(
        fields["input"]["Chain"]["fact"]["SeedReady"]["seed"]["seed"],
        "0x20000000000001"
    );
    assert_eq!(
        fields["input"]["Chain"]["fact"]["SeedReady"]["seed"]["deadline"],
        100
    );
    assert!(fields["effects"][0]["Submit"]["transaction"]["SubmitTicket"]["ticket"].is_number());
    assert!(fields.get("state").is_none());
}

#[test]
fn queue_order_tracks_a_delay_and_the_next_local_answer() {
    let mut world = world(Setup::default());
    until(&mut world, Until::Time { at: 106 });
    let state = world.state(0);
    let first = &state.flights[0];
    assert_eq!(
        (first.source.as_str(), first.name.as_str(), first.due),
        ("local job runner", "SharesMade", 107)
    );
    let delayed = first.id;
    world.act(delayed, "delay", 10).unwrap();

    let mut queue = world.state(0).flights.into_iter();
    let next = queue.next().unwrap();
    assert_ne!(next.id, delayed);
    assert_eq!(next.due, 107);
    assert_eq!(queue.find(|f| f.id == delayed).unwrap().due, 117);
    until(&mut world, Until::Steps { count: 1 });
    let received = world.events().last().unwrap();
    assert_eq!(
        (received.item, received.at, received.lane),
        (Some(next.id), next.due, next.lane)
    );

    let answer = &world.state(0).flights[0];
    assert_eq!(answer.cause, Some(received.id));
    assert_eq!(answer.source, "local signer");
    assert_eq!(answer.input_kind, Some("signed"));
    assert_eq!((answer.due, answer.lane), (received.at, received.lane));
}

#[test]
fn the_proofs_inside_one_job_link_to_the_actual_signing_batch() {
    let mut world = world(Setup::default());
    ended(&mut world);
    let mut names = Vec::new();
    for event in world.events().iter().filter(|e| e.lane == 4) {
        let Body::Step(step) = &event.body else {
            continue;
        };
        names.extend(step.proofs.iter().map(|proof| proof.name));
        if step.input.name == "ProofsFolded" {
            assert_eq!(step.proofs[0].sign_index, Some(0), "the fold attestation");
        }
        if step.input.name != "SharesMade" {
            continue;
        }
        if event.part == Some(crate::view::Part::Decryption) {
            assert_eq!(step.proofs.len(), 1);
            assert_eq!(
                (step.proofs[0].name, step.proofs[0].sign_index),
                ("C6", Some(0))
            );
            continue;
        }
        assert_eq!(event.part, Some(crate::view::Part::Shares));
        let inspected = world.inspect_step(event.id, None, false).unwrap();
        let [e3_protocol::node::Effect::Sign(sign)] = inspected.effects.as_slice() else {
            panic!("SharesMade returns one signing request")
        };
        assert_eq!(step.proofs.len(), 15);
        assert_eq!(step.proofs.len(), sign.hashes.len());
        for (i, proof) in step.proofs.iter().enumerate() {
            assert_eq!(proof.sign_index, Some(i));
        }
        for recipient in ["op 3", "op 1"] {
            let rows: Vec<_> = step
                .proofs
                .iter()
                .filter(|p| p.subject.contains(recipient))
                .collect();
            assert_eq!(
                rows.iter().map(|p| p.name).collect::<Vec<_>>(),
                ["C3a", "C3a", "C3a", "C3b", "C3b", "C3b"]
            );
        }
    }
    for name in [
        "C0",
        "C1",
        "C2a",
        "C2b",
        "C3a",
        "C3b",
        "C4a",
        "C4b",
        "Node fold",
        "Roster fold",
        "Final DKG proof",
        "C6",
        "Final decryption proof",
    ] {
        assert!(names.contains(&name), "missing {name}");
    }
}

#[test]
fn a_crashed_node_rebuilds_the_state_it_stopped_in_and_the_e3_still_ends() {
    for at in [103, 108, 112, 117] {
        let mut world = world(Setup::default());
        until(&mut world, Until::Time { at });
        world.crash(4).expect("op 4 runs");
        let restart = world
            .events()
            .iter()
            .rev()
            .find_map(|event| match &event.body {
                Body::Restart(restart) => Some(restart.clone()),
                _ => None,
            })
            .expect("a restart");
        assert_eq!(restart.matches, Some(true), "crash at {at}");
        let start = world.events().len();
        ended(&mut world);
        assert_eq!(world.stage(1), Some(Stage::Complete), "crash at {at}");
        if at == 112 {
            // Op 4 crashed while it folded its proofs. Its catch-up runs the fold again, and the
            // result comes back to op 4: the others' work alone did not end the E3.
            let owed = world.events()[start..]
                .iter()
                .find_map(|event| match &event.body {
                    Body::CaughtUp { owed, .. } if event.lane == 4 => Some(owed.clone()),
                    _ => None,
                })
                .expect("op 4 caught up");
            let fold = owed
                .iter()
                .find(|effect| effect.label.name == "FoldProofs")
                .expect("the fold, still owed");
            assert!(!fold.items.is_empty());
            for item in &fold.items {
                let back = world
                    .events()
                    .iter()
                    .find(|event| event.item == Some(*item));
                assert_eq!(back.map(|event| event.lane), Some(4), "item {item}");
            }
        }
    }
}

#[test]
fn a_cheating_dealer_is_expelled_and_the_others_publish_the_key() {
    let mut world = world(Setup::default());
    stage(&mut world, "CommitteeFinalized");
    let cheat = party(&world, 1);
    world.set_faulty(cheat, true).expect("an operator");
    stage(&mut world, "KeyPublished");
    assert_eq!(world.expelled(1), vec![cheat]);
    ended(&mut world);
    assert_eq!(world.stage(1), Some(Stage::Complete));
}

#[test]
fn a_stalled_key_publisher_hands_over_to_the_next_member() {
    let mut world = world(Setup::default());
    stage(&mut world, "CommitteeFinalized");
    let aggregator = party(&world, 0);
    world.set_stalled(aggregator, true).expect("an operator");
    stage(&mut world, "KeyPublished");
    let publisher = world.key_publisher(1).expect("a key");
    assert_ne!(publisher, aggregator);
    let held = world.events().iter().find(|e| matches!(&e.body, Body::Step(step) if
        step.effects.iter().any(|fx| fx.label.name == "PublishCommittee" && fx.status == "held")
    )).expect("the first writer held the publication");
    assert_eq!(
        held.did,
        "asked its writer to publish the committee key; its writer is stalled"
    );
    let inspected = world.inspect(held.id).expect("the historical step");
    assert!(inspected.facts.iter().any(|f| f.name == "This node"
        && f.value == "DKG 8 · waiting for the chain to confirm the committee key"));
    assert!(
        matches!(&held.body, Body::Step(step) if step.outbox.iter().any(|entry| entry.state == "held"))
    );
    // While the others waited out its budget, they sent again what was still of use. Then each
    // moved on by its own clock, and the next member said that it took over.
    let said = |words: &str| world.events().iter().any(|event| event.did.contains(words));
    assert!(said("sent its encryption key again"));
    let took_over = format!(
        "took over as the aggregator for the key: op {aggregator}'s time ran out by its clock"
    );
    let rows = world.events().iter();
    let taker = rows
        .clone()
        .find(|event| event.did.contains(&took_over))
        .expect("a member took over");
    assert_eq!(taker.lane, publisher);
    assert_eq!(serde_json::json!(taker.part), "dkg-8");
    let moved_on = format!("moved on to op {publisher} as the aggregator for the key");
    assert!(said(&moved_on));
    world.set_stalled(aggregator, false).expect("an operator");
    ended(&mut world);
    assert_eq!(world.stage(1), Some(Stage::Complete));
}

#[test]
fn a_ciphertext_read_for_one_e3_passes_another_e3s_key_deadline() {
    let mut world = world(Setup {
        operators: 3,
        terms: Terms {
            compute: Some(2_519),
            ..Terms::default()
        },
        ..Setup::default()
    });
    stage(&mut world, "KeyPublished");
    world
        .make(Move::Request {
            terms: Terms::default(),
        })
        .unwrap();
    until(
        &mut world,
        Until::Stage {
            e3: 2,
            stage: "CommitteeFinalized".into(),
        },
    );
    let committee = world.committee(2).unwrap();
    world.set_stalled(committee[0], true).unwrap();
    // The second member's key budget for E3 2 expires at 2639. E3 1's ciphertext lands at 2640.
    until(&mut world, Until::Time { at: 2_638 });
    let timer = world
        .state(0)
        .flights
        .into_iter()
        .find(|f| f.kind == "tick" && f.lane == committee[1])
        .unwrap();
    assert_eq!(timer.due, 2_639);
    world.act(timer.id, "delay", 10).unwrap();
    until(&mut world, Until::Time { at: 2_640 });
    let event = world
        .events()
        .iter()
        .rev()
        .find(|e| e.lane == committee[1])
        .unwrap();
    let Body::Step(step) = &event.body else {
        panic!("a chain read")
    };
    assert_eq!(step.input.name, "CiphertextReady");
    assert_eq!(event.e3, Some(1));
    assert!(step
        .deadlines
        .iter()
        .any(|fx| fx.e3 == 2 && fx.label.name == "CheckKeyshare"));
    let [other] = &step.other_e3s[..] else {
        panic!("only E3 2 also changed")
    };
    assert_eq!(other.e3, 2);
    assert!(other.change.handovers.iter().any(|h| h.took_over));
    assert!(event.summary.contains("For E3 2 it took over"));
    let inspected = world.inspect_step(event.id, Some(2), false).unwrap();
    let changed = inspected
        .facts
        .iter()
        .find(|f| f.name == "This node")
        .unwrap();
    assert_eq!(changed.was, other.change.before);
    assert_eq!(Some(&changed.value), other.change.after.as_ref());
    assert!(inspected.state.is_empty());
    assert_eq!(world.inspect(event.id).unwrap().e3, Some(1));
    assert!(world.inspect_step(event.id, Some(3), false).is_none());
}

#[test]
fn a_silent_requester_fails_the_e3_which_is_settled_and_let_go() {
    let mut world = world(Setup {
        terms: Terms {
            compute: None,
            ..Terms::default()
        },
        ..Setup::default()
    });
    ended(&mut world);
    assert_eq!(world.stage(1), Some(Stage::Failed));
}

#[test]
fn a_member_down_through_the_dkg_catches_up_and_lets_the_e3_go() {
    let mut world = world(Setup::default());
    stage(&mut world, "CommitteeFinalized");
    let member = party(&world, 2);
    world.set_online(member, false).expect("up");
    stage(&mut world, "KeyPublished");
    // At restart the reader can see the committee, but not the just-published key.
    world.set_lag(member, 1).unwrap();
    world.set_online(member, true).expect("down");
    let restart = world.events().last().expect("the restart");
    assert!(matches!(&restart.body, Body::Restart(view) if view.catch_up > 0));
    let restart = restart.id;
    let fact = &call(&world, "FinalizeCommittee").facts[0];
    let log = fact.log;
    let state = world.state(0);
    let reread = state
        .flights
        .iter()
        .find(|f| f.lane == member && f.log == Some(log))
        .expect("its reader put the missed committee fact back in flight");
    assert_eq!(reread.cause, Some(restart));
    assert!(!fact.items.contains(&reread.id));
    let item = reread.id;
    ended(&mut world);
    assert_eq!(world.stage(1), Some(Stage::Complete));
    assert!(world
        .events()
        .iter()
        .any(|e| e.item == Some(item)
            && matches!(&e.body, Body::Step(step) if step.log == Some(log))));
    let caught_up = world
        .events()
        .iter()
        .find(|e| e.cause == Some(restart) && matches!(e.body, Body::CaughtUp { .. }))
        .unwrap();
    assert!(caught_up.summary.contains("the confirmed head it can see"));
    let key = world
        .events()
        .iter()
        .find(|e| {
            e.lane == member
                && matches!(&e.body, Body::Step(step) if step.input.name == "KeyPublished")
        })
        .unwrap();
    assert!(caught_up.at < key.at);
}

#[test]
fn too_few_operators_fail_the_committee() {
    let mut world = world(Setup {
        operators: 2,
        ..Setup::default()
    });
    ended(&mut world);
    assert_eq!(world.stage(1), Some(Stage::Failed));
}

#[test]
fn a_micro_committee_decrypts_under_loss_duplicates_and_delays() {
    let mut world = world(Setup {
        operators: 10,
        terms: Terms {
            size: Size::Micro,
            ..Terms::default()
        },
        ..Setup::default()
    });
    let network = Network {
        latency: Span { min: 1, max: 5 },
        drop: 0.1,
        duplicate: 0.2,
        links: Vec::new(),
    };
    world.set_network(network).expect("a valid network");
    ended(&mut world);
    assert_eq!(world.stage(1), Some(Stage::Complete));
}

#[test]
fn a_small_committee_decrypts_with_operators_left_out() {
    let mut world = world(Setup {
        operators: 22,
        terms: Terms {
            size: Size::Small,
            ..Terms::default()
        },
        ..Setup::default()
    });
    stage(&mut world, "KeyPublished");
    // N 19 of the 22 operators, and a roster of H 14 dealers.
    assert_eq!(
        world.committee(1).map(|committee| committee.len()),
        Some(19)
    );
    assert_eq!(world.roster(1).len(), 14);
    ended(&mut world);
    assert_eq!(world.stage(1), Some(Stage::Complete));
}

#[test]
fn two_e3s_run_side_by_side() {
    let mut world = world(Setup::default());
    until(&mut world, Until::Time { at: 50 });
    let terms = Terms {
        compute: Some(100),
        ..Terms::default()
    };
    world.request(terms).expect("valid terms");
    until(&mut world, Until::Ended { e3: 1 });
    until(&mut world, Until::Ended { e3: 2 });
    assert_eq!(world.stage(2), Some(Stage::Complete));
    assert!(world.holders(&e3(2)).is_empty());
}

#[test]
fn every_state_and_step_serializes() {
    let mut world = world(Setup::default());
    ended(&mut world);
    let state = serde_json::to_string(&world.state(0)).expect("the state serializes");
    assert!(state.contains("\"type\":\"step\""));
    for event in world.events() {
        let inspection = world.inspect(event.id);
        if matches!(event.body, Body::Step(_)) {
            let inspection = inspection.expect("every step has an inspection");
            serde_json::to_string(&inspection).expect("an inspection serializes");
        }
    }
}

#[test]
fn a_member_cut_off_from_the_others_is_left_out_of_the_roster() {
    let mut world = world(Setup::default());
    stage(&mut world, "CommitteeFinalized");
    let cut = party(&world, 2);
    let network = Network {
        links: vec![Link {
            operator: cut,
            cut: true,
            ..Link::default()
        }],
        ..Network::default()
    };
    world.set_network(network).expect("a valid network");
    stage(&mut world, "KeyPublished");
    let roster = world.roster(1);
    assert_eq!(roster.len(), 2);
    assert!(!roster.contains(&cut));
    let dealer = party(&world, 0);
    let made = world
        .events()
        .iter()
        .find_map(|e| match &e.body {
            Body::Step(step) if e.lane == dealer && step.input.name == "SharesMade" => Some(step),
            _ => None,
        })
        .unwrap();
    let fold_only: Vec<_> = made
        .proofs
        .iter()
        .filter(|p| p.subject.contains("fold only"))
        .collect();
    assert_eq!(fold_only.len(), 6);
    assert!(fold_only
        .iter()
        .all(|p| p.sign_index.is_none() && p.subject.contains(&format!("op {cut}"))));
    assert_eq!(
        made.proofs
            .iter()
            .filter(|p| p.sign_index.is_some())
            .count(),
        9
    );
    let split = world.events().iter().any(|event| {
        matches!(&event.body, Body::Lost { reason, .. } if reason == "the network is split")
    });
    assert!(split);
}

#[test]
fn slower_proofs_publish_the_key_later() {
    let at = |timing: Timing| {
        let mut world = world(Setup {
            timing,
            ..Setup::default()
        });
        stage(&mut world, "KeyPublished");
        world.reached(1, "KeyPublished").expect("the key")
    };
    let quick = at(Timing::default());
    let slow = at(Timing {
        proving: Span { min: 30, max: 30 },
        ..Timing::default()
    });
    assert_eq!(quick, 121);
    assert!(slow > quick + 4 * 29, "{slow}");
}

#[test]
fn a_dkg_window_too_short_for_the_keys_fails_the_e3() {
    let mut world = world(Setup {
        terms: Terms {
            dkg: 10,
            ..Terms::default()
        },
        ..Setup::default()
    });
    ended(&mut world);
    assert_eq!(world.stage(1), Some(Stage::Failed));
    assert!(world.reached(1, "KeyPublished").is_none());
}

#[test]
fn a_draining_operator_submits_no_ticket() {
    let mut world = world(Setup::default());
    world.set_draining(4, true).expect("op 4 runs");
    stage(&mut world, "CommitteeFinalized");
    assert!(!world.tickets(1).contains(&4));
    assert!(!world.committee(1).expect("a committee").contains(&4));
}

#[test]
fn an_operator_without_tickets_takes_no_seat_in_later_e3s() {
    let mut world = world(Setup::default());
    until(&mut world, Until::Time { at: 10 });
    world.set_registry(4, Some(0), None).expect("op 4");
    until(&mut world, Until::Time { at: 20 });
    world.request(Terms::default()).expect("valid terms");
    until(
        &mut world,
        Until::Stage {
            e3: 2,
            stage: "CommitteeFinalized".into(),
        },
    );
    assert!(world.committee(1).expect("a committee").contains(&4));
    assert!(!world.tickets(2).contains(&4));
    assert!(!world.committee(2).expect("a committee").contains(&4));
    // The page reads the operator's balance from the chain's copy.
    let state = world.state(0);
    let op = state.operators.iter().find(|op| op.number == 4);
    assert_eq!(op.map(|op| (op.tickets, op.active)), Some((0, true)));
}

/// Where operator `number` is with E3 1, on its card's track.
fn track(world: &World, number: u64) -> Option<(u8, bool)> {
    let state = world.state(0);
    let op = state.operators.into_iter().find(|op| op.number == number)?;
    let mine = op.e3s.into_iter().find(|mine| mine.e3 == 1)?;
    mine.progress
        .map(|progress| (progress.step, progress.failed))
}

#[test]
fn each_member_moves_along_its_track() {
    let mut world = world(Setup::default());
    until(&mut world, Until::Time { at: 5 });
    assert_eq!(track(&world, 4), Some((0, false)));
    stage(&mut world, "CommitteeFinalized");
    let aggregator = party(&world, 0);
    let roster = Until::Step {
        input: "Roster".into(),
        source: Some("announced".into()),
    };
    until(&mut world, roster);
    let dkg = track(&world, aggregator).expect("a member holds the E3");
    assert!((1..=4).contains(&dkg.0), "{dkg:?}");
    stage(&mut world, "CiphertextReady");
    assert_eq!(track(&world, aggregator), Some((5, false)));
    // The operator the lottery left out holds nothing for the E3 any more.
    assert_eq!(track(&world, 2), None);
    ended(&mut world);
    assert_eq!(track(&world, aggregator), None);
}

#[test]
fn a_run_stops_at_the_first_step_of_a_kind() {
    let mut world = world(Setup::default());
    let roster = Until::Step {
        input: "Roster".into(),
        source: Some("announced".into()),
    };
    until(&mut world, roster);
    let last = world
        .events()
        .iter()
        .rev()
        .find_map(|event| match &event.body {
            Body::Step(step) => Some(format!("{} {}", step.input.kind, step.input.name)),
            _ => None,
        });
    assert_eq!(last.as_deref(), Some("announced Roster"));
}

/// What the row of operator `lane`'s step at `at` says after the lane's name, for the step whose
/// input has `name`: the last one, when the second holds several.
fn did(world: &World, lane: u64, at: UnixSecs, name: &str) -> String {
    let rows = world.events().iter().rev();
    let row = rows
        .filter(|event| event.lane == lane && event.at == at)
        .find(|event| matches!(&event.body, Body::Step(step) if step.input.name == name))
        .unwrap_or_else(|| panic!("op {lane}'s {name} at {at}"));
    row.did.clone()
}

#[test]
fn every_event_tells_what_happened() {
    let mut world = world(Setup::default());
    ended(&mut world);
    for event in world.events() {
        assert!(!event.did.is_empty(), "{event:?}");
        assert!(!event.summary.is_empty(), "{event:?}");
    }
    // A row is one sentence, which the name of its lane starts. The aggregator's steps, as
    // Appendix E tells them.
    assert_eq!(
        did(&world, 4, 102, "CommitteeFinalized"),
        "started making its encryption key"
    );
    assert_eq!(
        did(&world, 4, 104, "EncryptionKey"),
        "asked for the blobs of op 3's encryption key"
    );
    assert_eq!(
        did(&world, 4, 109, "Shares"),
        "started checking op 3's shares"
    );
    assert_eq!(
        did(&world, 4, 107, "DealerProofs"),
        "sent its shares to op 3 and op 1"
    );
    // One step can do several things: the roster's proposal, its acceptance, and step 5.
    assert_eq!(
        did(&world, 4, 111, "Ready"),
        "noted that 3 of the 3 members have reported Ready"
    );
    let roster = world
        .events()
        .iter()
        .find(|event| event.lane == 4 && event.did.contains("proposed the roster"))
        .expect("the aggregator proposes the roster");
    assert_eq!(roster.did, "proposed the roster: op 4 and op 3");
    assert!(roster
        .summary
        .contains("accepted it, and started adding up its secret key share"));
    assert!(roster
        .summary
        .starts_with("op 4 heard op 3 announce its Ready report. It noted"));
    // A node names itself only as the lane does.
    assert_eq!(
        did(&world, 4, 118, "KeyshareChecked"),
        "finished checking op 3's share of the public key: valid"
    );
    let own = world.events().iter().any(|event| {
        event.lane == 4 && event.did == "finished checking its own share of the public key: valid"
    });
    assert!(own);
    // The operator the lottery left out, and the chain's own rows.
    assert_eq!(
        did(&world, 2, 102, "CommitteeFinalized"),
        "let the E3 go: it is not on the committee"
    );
    let left = world
        .events()
        .iter()
        .find(|e| e.lane == 2 && e.did.contains("not on the committee"))
        .unwrap();
    assert!(world
        .inspect(left.id)
        .unwrap()
        .removed
        .iter()
        .any(|f| f.name == "Its ticket"));
    let chain: Vec<&str> = world
        .events()
        .iter()
        .filter(|event| event.lane == 0 && !event.setup)
        .map(|event| event.did.as_str())
        .collect();
    assert_eq!(chain[0], "took the request for E3 1, and logged it");
    assert!(chain.contains(&"took op 4's ticket"));
    assert!(chain.contains(&"logged the committee: op 4, op 3 and op 1"));
    assert!(chain.contains(&"accepted the plaintext from op 4 and completed the E3"));
}

#[test]
fn each_row_belongs_to_a_step_of_the_protocol() {
    let mut world = world(Setup::default());
    ended(&mut world);
    let part = |event: &crate::world::Event| serde_json::json!(event.part);
    // Every row of the E3 belongs to a step, and a row that names none is a timer with nothing
    // due.
    for event in world.events().iter().filter(|event| !event.setup) {
        let idle = matches!(&event.body, Body::Step(step) if step.input.kind == "tick");
        assert!(event.part.is_some() || idle, "{event:?}");
    }
    // The steps start in the book's order, where those that run side by side count as one: the
    // page opens a heading at each.
    let order = [
        vec!["selection"],
        vec!["dkg-1"],
        vec!["dkg-2"],
        vec!["dkg-3", "dkg-4"],
        vec!["dkg-5", "dkg-6", "dkg-7"],
        vec!["dkg-8"],
        vec!["decryption"],
        vec!["end"],
    ];
    let first = |parts: &[&str]| {
        let mut rows = world.events().iter();
        let at = rows.position(|event| parts.iter().any(|name| part(event) == *name));
        at.unwrap_or_else(|| panic!("no row of {parts:?}"))
    };
    let starts: Vec<usize> = order.iter().map(|parts| first(parts)).collect();
    assert!(starts.is_sorted(), "{starts:?}");
    // As Appendix E's last column has them: a row belongs to the step of what it delivered.
    let steps = |lane: u64| -> Vec<(UnixSecs, String, String)> {
        let rows = world.events().iter().filter(|event| event.lane == lane);
        rows.filter_map(|event| match &event.body {
            Body::Step(step) => Some((event.at, step.input.name.clone(), part(event).to_string())),
            _ => None,
        })
        .collect()
    };
    let of = |at: UnixSecs, name: &str| {
        let step = steps(4)
            .into_iter()
            .find(|(time, input, _)| *time == at && input == name);
        step.unwrap_or_else(|| panic!("{name} at {at}")).2
    };
    assert_eq!(of(5, "SeedReady"), "\"selection\"");
    assert_eq!(of(101, "Tick"), "\"selection\"");
    assert_eq!(of(103, "EncryptionKeyMade"), "\"dkg-1\"");
    assert_eq!(of(107, "DealerProofs"), "\"dkg-2\"");
    assert_eq!(of(111, "Ready"), "\"dkg-3\"");
    assert_eq!(of(112, "DecryptionKeyMade"), "\"dkg-5\"");
    assert_eq!(of(113, "FoldAttestation"), "\"dkg-7\"");
    assert_eq!(of(118, "RosterFolded"), "\"dkg-8\"");
    assert_eq!(of(121, "KeyPublished"), "\"dkg-8\"");
    assert_eq!(of(421, "CiphertextReady"), "\"decryption\"");
    assert_eq!(of(428, "StageChanged"), "\"end\"");
}

#[test]
fn an_accusation_s_rows_are_its_own_step() {
    let mut world = world(Setup::default());
    stage(&mut world, "CommitteeFinalized");
    let cheat = party(&world, 1);
    world.set_faulty(cheat, true).expect("an operator");
    stage(&mut world, "KeyPublished");
    let rows: Vec<&str> = world
        .events()
        .iter()
        .filter(|event| serde_json::json!(event.part) == "accusation")
        .map(|event| event.did.as_str())
        .collect();
    let accused = format!("accused op {cheat} of a failing C2a proof");
    assert!(rows.iter().any(|row| row.ends_with(&accused)), "{rows:?}");
    // The accused hears it of itself.
    assert!(world
        .events()
        .iter()
        .any(|event| event.lane == cheat
            && event.summary.contains("accuse it of a failing C2a proof")));
    let slashed = format!("logged op {cheat}'s expulsion");
    assert!(rows.iter().any(|row| row.ends_with(&slashed)), "{rows:?}");
    assert!(rows.contains(&"stopped its DKG: the chain expelled it"));
}

/// The facts of operator `lane`'s state after its last step so far, by name.
fn facts(world: &World, lane: u64) -> Vec<(String, String, Option<String>)> {
    let mut rows = world.events().iter().rev();
    let last = rows
        .find(|event| {
            event.lane == lane && matches!(event.body, Body::Step(_)) && event.e3.is_some()
        })
        .expect("a step");
    let inspection = world.inspect(last.id).expect("its state");
    let facts = inspection.facts.into_iter();
    facts
        .map(|fact| (fact.name, fact.value, fact.was))
        .collect()
}

fn fact(facts: &[(String, String, Option<String>)], name: &str) -> String {
    let found = facts.iter().find(|(fact, _, _)| fact == name);
    found
        .unwrap_or_else(|| panic!("no fact {name} in {facts:?}"))
        .1
        .clone()
}

#[test]
fn a_step_says_what_the_node_holds_and_what_it_changed() {
    let mut world = world(Setup::default());
    // The aggregator's second key check closes its key collection.
    until(&mut world, Until::Time { at: 106 });
    let held = facts(&world, 4);
    assert_eq!(fact(&held, "This node"), "DKG 2 · making its shares");
    assert_eq!(
        fact(&held, "1 · Encryption keys"),
        "valid: op 4 (itself), op 3 and op 1"
    );
    let (_, _, was) = held
        .iter()
        .find(|(name, _, _)| name == "1 · Encryption keys")
        .expect("the keys");
    assert_eq!(
        was.as_deref(),
        Some("valid: op 4 (itself) and op 1; received, and not valid so far: op 3")
    );
    assert_eq!(
        fact(&held, "The committee"),
        "op 4 (itself) as party 0, op 3 as party 1 and op 1 as party 2"
    );
    assert_eq!(
        fact(&held, "2 · Shares dealt to it"),
        "none from op 3 and op 1"
    );
    assert_eq!(
        fact(&held, "The DKG's clock"),
        "a key counts until 1100 s; from 7600 s nobody waits for a missing dealer; the deadline \
         is 10100 s"
    );

    // Just before the key lands: every step of the DKG has left something in the state. A field
    // of the state that this card no longer finds would say "none" here.
    until(&mut world, Until::Time { at: 120 });
    let held = facts(&world, 4);
    assert_eq!(
        fact(&held, "2 · Shares dealt to it"),
        "verified: op 3 and op 1"
    );
    assert_eq!(
        fact(&held, "3 · Ready reports"),
        "op 4 (itself) verified op 4, op 3 and op 1; op 3 verified op 4, op 3 and op 1; op 1 \
         verified op 4, op 3 and op 1"
    );
    assert_eq!(
        fact(&held, "4 · The roster"),
        "op 4 (itself) and op 3: proposed by op 4 (itself), and accepted by this node"
    );
    assert_eq!(
        fact(&held, "5 · Its secret key share"),
        "made: the roster's shares added up, and sealed in the blob store"
    );
    assert_eq!(
        fact(&held, "5 · The others' proofs of their secret key shares"),
        "valid: op 3"
    );
    assert_eq!(
        fact(&held, "6 · Shares of the public key"),
        "from op 4 (itself) and op 3"
    );
    assert_eq!(
        fact(&held, "7 · Node folds"),
        "from op 4 (itself) and op 3; its own is sent"
    );
    assert_eq!(
        fact(&held, "8 · The committee key"),
        "this node asked its writer to publish the committee key"
    );
    assert_eq!(
        fact(&held, "Who publishes the key"),
        "op 4 (itself), until 2517 s by this node's clock; then the next member in party order"
    );
    assert_eq!(
        fact(&held, "It sends again, while each is still of use"),
        "its encryption key, its shares for op 3, its shares for op 1, its Ready report, its \
         roster, the proofs of its secret key share, its share of the public key and its node fold"
    );
    assert_eq!(
        fact(&held, "It wakes up"),
        "at 133 s, unless an input comes first"
    );
    // A member outside the roster adds up no key share.
    assert_eq!(
        fact(&facts(&world, 1), "5 · Its secret key share"),
        "none: this node is outside the roster"
    );

    // Decryption takes its roster from the chain, and any member holds the shares.
    stage(&mut world, "Complete");
    let held = facts(&world, 1);
    assert_eq!(fact(&held, "The roster, from the chain"), "op 4 and op 3");
    assert_eq!(
        fact(&held, "Its secret key share"),
        "none for this roster: it sends no decryption share"
    );
    assert_eq!(
        fact(&held, "Decryption shares it holds"),
        "from op 4 and op 3; 2 are needed to decrypt"
    );
    assert_eq!(
        fact(&held, "The ciphertext"),
        "fetched, and checked against the chain's hash; the plaintext is due by 4021 s"
    );

    // Only idle members use the plaintext takeover deadline. The aggregator keeps its turn
    // while checking and combining, even though its round still stores a deadline.
    assert!(fact(&held, "Who publishes the plaintext").contains("until"));
    for job in ["CheckShares", "AggregatePlaintext"] {
        let event = world
            .events()
            .iter()
            .find(|event| {
                let Body::Step(step) = &event.body else {
                    return false;
                };
                event.lane == 4
                    && event.part == Some(crate::view::Part::Decryption)
                    && step.effects.iter().any(|fx| fx.label.name == job)
            })
            .expect("the plaintext aggregator started the job");
        let inspected = world.inspect(event.id).unwrap();
        let round = inspected
            .facts
            .iter()
            .find(|f| f.name == "Who publishes the plaintext")
            .unwrap();
        assert_eq!(round.value, "op 4 (itself)");
    }
}

#[test]
fn accepting_a_stored_roster_reports_the_handover_and_starts_the_waiting_checks() {
    let mut world = world(Setup::default());
    until(&mut world, Until::Time { at: 110 });
    let (first, last) = (party(&world, 0), party(&world, 2));
    // The last party's roster budget starts ten seconds after the others'.
    for f in world
        .state(0)
        .flights
        .into_iter()
        .filter(|f| f.name == "Ready" && f.lane == last)
    {
        world.act(f.id, "delay", 10).unwrap();
    }
    until(&mut world, Until::Time { at: 111 });
    for f in world
        .state(0)
        .flights
        .into_iter()
        .filter(|f| f.name == "Roster")
    {
        world.act(f.id, "drop", 0).unwrap();
    }
    until(&mut world, Until::Time { at: 116 });
    world.set_online(first, false).unwrap();
    until(&mut world, Until::Time { at: 720 });
    let name = "5 · The others' proofs of their secret key shares";
    let waiting = fact(&facts(&world, last), name);
    assert!(waiting.contains("waiting for the roster"), "{waiting}");
    let timer = world
        .state(0)
        .flights
        .into_iter()
        .find(|f| f.kind == "tick" && f.lane == last)
        .unwrap();
    assert_eq!(timer.due, 721);
    world.act(timer.id, "delay", 5).unwrap();
    until(&mut world, Until::Time { at: 726 });
    let row = world
        .events()
        .iter()
        .find(|e| e.item == Some(timer.id))
        .unwrap();
    let Body::Step(step) = &row.body else {
        panic!("a timer")
    };
    assert!(row.summary.contains("its timer fired"));
    assert!(row.summary.contains("as the aggregator for the roster"));
    assert!(step
        .deadlines
        .iter()
        .any(|fx| fx.label.name == "RosterAccepted"));
    let inspected = world.inspect(row.id).unwrap();
    assert!(inspected
        .facts
        .iter()
        .all(|f| f.name != "Who proposes the roster"));
    let checks = inspected.facts.iter().find(|f| f.name == name).unwrap();
    assert!(checks.value.contains("being checked"));
    assert_eq!(checks.was.as_deref(), Some(waiting.as_str()));
    let first_accepts = world
        .events()
        .iter()
        .find(|e| e.lane == first && e.summary.contains("accepted it"))
        .unwrap();
    assert!(matches!(&first_accepts.body, Body::Step(s) if s.change.handovers.is_empty()));
}

#[test]
fn a_larger_ready_list_in_a_small_committee_changes_that_reporters_fact() {
    use crate::view::{changed, facts, Names};
    use e3_protocol::{
        dkg::{Dealer, DkgMessage},
        node::{Body, ChainFact, Input, Node, PeerMessage},
        testing::{finalized, requested},
        Machine,
    };
    let me = address(1);
    let names = Names::new((1..=19).map(|n| (address(n), n)));
    let mut node = Node::new(me);
    let mut request = requested(1, e3(1));
    let Input::Chain(event) = &mut request else {
        unreachable!()
    };
    let ChainFact::E3Requested { params, .. } = &mut event.fact else {
        unreachable!()
    };
    params.committee_size = Size::Small.committee();
    node.step(1, request);
    node.step(2, finalized(2, e3(1), (1..=19).map(address).collect()));
    let ready = |count| {
        let mut dealers: Vec<_> = (1..=count)
            .map(|n| Dealer {
                member: address(n),
                contribution: B256::ZERO,
            })
            .collect();
        dealers.sort_by_key(|dealer| dealer.member);
        Input::Peer(PeerMessage {
            e3: e3(1),
            sender: address(2),
            body: Body::Dkg(DkgMessage::Ready(dealers)),
        })
    };
    node.step(3, ready(14));
    let before = facts(&node, Some(&e3(1)), me, &names);
    node.step(4, ready(15));
    let (after, _) = changed(before, facts(&node, Some(&e3(1)), me, &names));
    let updated = after
        .iter()
        .find(|f| f.name.contains("op 2") && f.was.is_some())
        .unwrap();
    assert!(updated.value.contains("op 15"));
    assert!(!updated.was.as_ref().unwrap().contains("op 15"));
}

#[test]
fn a_key_cutoff_failure_groups_the_tick_under_encryption_keys() {
    use crate::view::{step_part, Part};
    use e3_protocol::{
        node::{Input, Node},
        testing::{finalized, requested, TIMING},
        Machine,
    };
    let mut node = Node::new(address(1));
    node.step(1, requested(1, e3(1)));
    node.step(2, finalized(2, e3(1), (1..=3).map(address).collect()));
    let cutoff = TIMING.key_cutoff();
    let idle = node.step(cutoff - 1, Input::Tick);
    assert_eq!(step_part(&Input::Tick, &idle), None);
    let failed = node.step(cutoff, Input::Tick);
    assert_eq!(step_part(&Input::Tick, &failed), Some(Part::EncryptionKey));
}

#[test]
fn a_recipe_replays_to_the_same_world() {
    let mut world = world(Setup::default());
    world.make(Move::Steps { count: 3 }).expect("steps");
    // The tickets are in by 50, and nothing is due until the ticket deadline: the clock still
    // moves to 50, which a recipe keeps as a wait.
    until(&mut world, Until::Time { at: 50 });
    stage(&mut world, "CommitteeFinalized");
    world.make(Move::Steps { count: 3 }).expect("steps");
    world.make(Move::Crash { operator: 4 }).expect("a crash");
    let cut = Network {
        links: vec![Link {
            operator: 1,
            cut: true,
            ..Link::default()
        }],
        ..Network::default()
    };
    world.make(Move::Network { network: cut }).expect("a split");
    let state = world.state(0);
    let item = state
        .flights
        .iter()
        .find(|flight| flight.actions.contains(&"delay"))
        .map(|flight| flight.id)
        .expect("something to delay");
    drop(state);
    let delay = Move::Act {
        item,
        action: "delay".into(),
        secs: 60,
    };
    world.make(delay).expect("a delay");
    let requested = world.make(Move::Request {
        terms: Terms::default(),
    });
    assert_eq!(requested.expect("a request").requested, Some(2));
    stage(&mut world, "KeyPublished");
    world.make(Move::Steps { count: 300 }).expect("steps");

    // As a link carries it: through JSON.
    let json = serde_json::to_string(&world.recipe()).expect("the recipe serializes");
    let recipe: Recipe = serde_json::from_str(&json).expect("the recipe parses");
    assert!(recipe.moves.contains(&Move::Wait { at: 50 }));
    let replayed = World::replay(&recipe, 1).expect("the recipe replays");
    let state = |world: &World| serde_json::to_string(&world.state(0)).expect("the state");
    assert_eq!(state(&replayed), state(&world));
    assert_eq!(replayed.recipe(), world.recipe());
}

#[test]
fn a_recipe_with_a_bad_change_names_it() {
    let mut recipe = world(Setup::default()).recipe();
    recipe.moves = vec![Move::Steps { count: 5 }, Move::Crash { operator: 9 }];
    let error = World::replay(&recipe, 1)
        .err()
        .expect("op 9 does not exist");
    assert_eq!(
        error,
        "this run cannot be rebuilt: change 2 of 2: there is no operator 9"
    );
}

/// Delivers one thing at a time until `found` finds what a test waits for. Each step must deliver
/// something: a world that runs dry fails the test, as one that takes too long does.
fn step_until<T>(world: &mut World, what: &str, mut found: impl FnMut(&World) -> Option<T>) -> T {
    for _ in 0..5_000 {
        if let Some(found) = found(world) {
            return found;
        }
        let made = world.make(Move::Steps { count: 1 }).expect("a step");
        let delivered = made.ran.map_or(0, |ran| ran.steps);
        assert_eq!(delivered, 1, "the world ran dry before {what}");
    }
    panic!("no {what} after 5,000 steps");
}

/// The first item in flight whose actions `wanted` picks, stepping until there is one.
fn in_flight(world: &mut World, wanted: impl Fn(&[&str]) -> bool) -> u64 {
    step_until(world, "item of the kind in flight", |world| {
        let state = world.state(0);
        let found = state.flights.iter().find(|f| wanted(&f.actions));
        found.map(|f| f.id)
    })
}

#[test]
fn a_fetch_fails_once() {
    let mut world = world(Setup::default());
    let fetch = in_flight(&mut world, |actions| actions.contains(&"fail"));
    world.act(fetch, "fail", 0).expect("a fetch fails");
    let actions = world
        .state(0)
        .flights
        .iter()
        .find(|flight| flight.id == fetch)
        .map(|flight| flight.actions.clone())
        .expect("the failure is still in flight, for the node to take");
    assert!(!actions.contains(&"fail"));
    let again = world
        .act(fetch, "fail", 0)
        .expect_err("it has failed already");
    assert!(again.contains("does not apply"), "{again}");
}

#[test]
fn a_queued_fetch_shows_what_step_will_deliver_on_the_current_network() {
    let mut world = world(Setup::default());
    let id = in_flight(&mut world, |actions| actions.contains(&"fail"));
    world.act(id, "expedite", 0).unwrap();
    let next = world.state(0).flights.remove(0);
    assert_eq!((next.id, next.input_kind), (id, Some("peer")));
    let split = Network {
        links: vec![Link {
            operator: next.lane,
            cut: true,
            ..Link::default()
        }],
        ..Network::default()
    };
    world.set_network(split.clone()).unwrap();
    assert_eq!(world.state(0).flights[0].input_kind, Some("fetch_failed"));
    world.set_network(Network::default()).unwrap();
    assert_eq!(world.state(0).flights[0].input_kind, Some("peer"));
    world.set_network(split).unwrap();
    until(&mut world, Until::Steps { count: 1 });
    let event = world.events().iter().find(|e| e.item == Some(id)).unwrap();
    assert!(matches!(&event.body, Body::Step(step) if step.input.kind == "fetch_failed"));
}

#[test]
fn a_copy_and_a_dropped_announcement_identify_the_gossip_effect_that_sent_them() {
    let mut world = world(Setup::default());
    until(&mut world, Until::Time { at: 107 });
    let shares = world
        .state(0)
        .flights
        .into_iter()
        .find(|f| f.from == Some(4) && f.lane == 3 && f.name == "Shares")
        .unwrap();
    let sender = &world.events()[shares.cause.unwrap() as usize - 1];
    let Body::Step(step) = &sender.body else {
        panic!("Signed sent the two Shares messages")
    };
    let effect = step
        .effects
        .iter()
        .find(|fx| fx.items.contains(&shares.id))
        .unwrap();
    let key = Some(effect.key.clone());
    assert_eq!(shares.gossip_key, key);
    world.act(shares.id, "duplicate", 0).unwrap();
    let copy = world
        .state(0)
        .flights
        .into_iter()
        .find(|f| f.cause == shares.cause && f.gossip_key == key && f.id != shares.id)
        .unwrap();
    world.act(shares.id, "drop", 0).unwrap();
    landed(&mut world, copy.id);
    for id in [shares.id, copy.id] {
        let event = world.events().iter().find(|e| e.item == Some(id)).unwrap();
        assert_eq!((event.cause, &event.gossip_key), (shares.cause, &key));
    }
}

#[test]
fn a_ciphertext_after_the_compute_deadline_is_refused_and_the_e3_fails() {
    // The requester computes a second longer than the hour in which its ciphertext is due.
    let terms = Terms {
        compute: Some(3_601),
        compute_window: 3_600,
        ..Terms::default()
    };
    let mut world = world(Setup {
        terms,
        ..Setup::default()
    });
    ended(&mut world);
    let publication = world
        .events()
        .iter()
        .find_map(|event| match &event.body {
            Body::Tx(tx) if tx.name == "PublishCiphertext" => Some(tx),
            _ => None,
        })
        .expect("the requester published");
    assert!(!publication.accepted);
    assert_eq!(publication.reason, Some("after the compute deadline"));
    assert_eq!(world.reached(1, "CiphertextReady"), None);
    assert_eq!(world.stage(1), Some(Stage::Failed));
}

#[test]
fn the_next_fact_is_one_of_the_e3_s_own() {
    let mut world = world(Setup::default());
    stage(&mut world, "CommitteeFinalized");
    for _ in 0..2 {
        world
            .make(Move::Request {
                terms: Terms::default(),
            })
            .expect("another E3");
    }
    let start = world.events().len();
    until(&mut world, Until::Fact { e3: 3 });
    let facts: Vec<u64> = world.events()[start..]
        .iter()
        .filter(|event| matches!(&event.body, Body::Tx(tx) if !tx.facts.is_empty()))
        .filter_map(|event| event.e3)
        .collect();
    assert_eq!(facts.last(), Some(&3), "{facts:?}");
    assert!(facts.contains(&2), "E3 2's fact came first: {facts:?}");
}

#[test]
fn an_unreachable_milestone_leaves_other_e3s_deliveries_in_place() {
    let mut world = world(Setup::default());
    ended(&mut world);
    world
        .make(Move::Request {
            terms: Terms::default(),
        })
        .unwrap();
    until(&mut world, Until::Fact { e3: 2 });
    let next = world.state(0).flights[0].id;
    let recipe = world.recipe();
    for target in [
        Until::Fact { e3: 1 },
        Until::Stage {
            e3: 1,
            stage: "Failed".into(),
        },
        Until::Fact { e3: 3 }, // Never requested.
    ] {
        let ran = world.run(&target).unwrap();
        assert_eq!((ran.steps, ran.reached), (0, false), "{target:?}");
        assert_eq!(world.state(0).flights[0].id, next);
        assert_eq!(world.recipe(), recipe);
    }
    assert_eq!(world.stage(2), Some(Stage::Requested));
}

#[test]
fn with_all_writers_down_only_outstanding_calls_can_log_a_fact() {
    let mut world = world(Setup::default());
    until(&mut world, Until::Fact { e3: 1 });
    for operator in 1..=4 {
        world.make(Move::Down { operator }).unwrap();
    }
    until(&mut world, Until::Fact { e3: 1 }); // Randomness is already on its way.
    world.request(Terms::default()).unwrap();
    let ran = world.run(&Until::Fact { e3: 1 }).unwrap();
    assert_eq!((ran.steps, ran.reached), (0, false));
    assert!(world.stage(2).is_none());
}

#[test]
fn a_step_reports_its_own_queue_item_even_when_its_reader_is_down() {
    let mut world = world(Setup::default());
    world.make(Move::Down { operator: 1 }).unwrap();
    // Another tab landed the request. This page still needs those events with its reply.
    until(&mut world, Until::Steps { count: 1 });
    let id = world.state(0).flights[0].id;
    let answer = crate::api::answer(
        &mut world,
        "POST",
        "/api/command",
        "",
        br#"{"since":0,"run":1,"command":{"op":"step","count":1}}"#,
    );
    let reply: serde_json::Value = serde_json::from_slice(&answer.body).unwrap();
    assert_eq!(reply["ran"]["steps"], 1);
    assert_eq!(reply["stepped"]["id"], id);
    assert_eq!(reply["stepped"]["unavailable"], "reader offline");
    let events = reply["state"]["events"].as_array().unwrap();
    assert!(events.iter().any(|e| e["name"] == "RequestE3"));
    assert!(!events.iter().any(|e| e["item"].as_u64() == Some(id)));
}

#[test]
fn a_stage_wait_stops_on_failure_but_settlement_and_release_are_still_facts() {
    let mut world = world(Setup {
        terms: Terms {
            compute: None,
            ..Terms::default()
        },
        ..Setup::default()
    });
    let ran = world
        .run(&Until::Stage {
            e3: 1,
            stage: "Complete".into(),
        })
        .unwrap();
    assert!(!ran.reached);
    for expected in ["Failed", "FailureSettled", "DependenciesReleased"] {
        let Body::Tx(tx) = &world.events().last().unwrap().body else {
            panic!("the wait must stop at the chain fact {expected}")
        };
        assert!(tx.facts.iter().any(|fact| fact.name == expected));
        if expected != "DependenciesReleased" {
            until(&mut world, Until::Fact { e3: 1 });
        }
    }
}

#[test]
fn a_delayed_seed_can_still_log_a_fact_after_the_nodes_let_go() {
    let mut world = world(Setup::default());
    let seed = call_in_flight(&mut world, "FulfillRandomness");
    world.act(seed, "delay", 86_400).unwrap();
    ended(&mut world);
    // The governance release can still be queued too.
    while world.state(0).flights.iter().any(|f| f.id == seed) {
        until(&mut world, Until::Fact { e3: 1 });
    }
    let last = world.events().last().unwrap();
    assert!(matches!(&last.body, Body::Tx(tx) if tx.facts.iter().any(|f| f.name == "SeedReady")));
}

#[test]
fn a_replay_refuses_what_its_world_cannot_do() {
    let mut recipe = world(Setup::default()).recipe();
    // The world runs dry long before: the run it records went less far.
    recipe.moves = vec![Move::Steps { count: 900_000 }];
    let error = World::replay(&recipe, 1)
        .err()
        .expect("more than the world delivers");
    assert!(error.contains("stopped before"), "{error}");
    // Counts that add up past the budget, or past what a number holds.
    recipe.moves = vec![Move::Steps { count: usize::MAX }, Move::Steps { count: 2 }];
    let error = World::replay(&recipe, 1)
        .err()
        .expect("too many deliveries");
    assert!(error.contains("at most"), "{error}");
    // A time past where the clock can go.
    recipe.moves = vec![Move::Wait { at: UnixSecs::MAX }];
    let error = World::replay(&recipe, 1).err().expect("too late");
    assert!(error.contains("the clock goes up to"), "{error}");
}

#[test]
fn a_wait_delivers_no_more_than_its_limit() {
    let mut world = world(Setup::default());
    let ran = world
        .run_within(&Until::Time { at: 1_000 }, 3)
        .expect("a wait");
    assert_eq!((ran.steps, ran.reached), (3, false));
}

/// The call named `name` that the chain saw, as it took it or refused it.
fn call<'a>(world: &'a World, name: &str) -> &'a TxView {
    world
        .events()
        .iter()
        .find_map(|event| match &event.body {
            Body::Tx(tx) if tx.name == name => Some(tx),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {name} call"))
}

/// The call named `name` in flight, stepping until there is one.
fn call_in_flight(world: &mut World, name: &str) -> u64 {
    step_until(world, &format!("{name} call in flight"), |world| {
        let state = world.state(0);
        let call = state
            .flights
            .iter()
            .find(|f| f.kind == "tx" && f.name == name);
        call.map(|flight| flight.id)
    })
}

/// Steps until the item `item` has landed.
fn landed(world: &mut World, item: u64) {
    step_until(world, "the item landing", |world| {
        let state = world.state(0);
        (!state.flights.iter().any(|flight| flight.id == item)).then_some(())
    });
}

#[test]
fn a_key_that_lands_after_the_dkg_deadline_is_refused() {
    // The key is on its way at 120, due at 121. A 100 s DKG window ends at 200: delayed by 80 s,
    // the key lands at 201, before any node can mark the E3 failed.
    let terms = Terms {
        dkg: 100,
        ..Terms::default()
    };
    let mut world = world(Setup {
        terms,
        ..Setup::default()
    });
    let key = call_in_flight(&mut world, "PublishCommittee");
    world.act(key, "delay", 80).expect("a delay");
    ended(&mut world);
    let landed = world
        .events()
        .iter()
        .find_map(|event| match &event.body {
            Body::Tx(tx) if event.item == Some(key) => Some(tx),
            _ => None,
        })
        .expect("the key landed");
    assert!(!landed.accepted);
    assert_eq!(landed.reason, Some("after the DKG deadline"));
    assert_eq!(world.reached(1, "KeyPublished"), None);
    assert_eq!(world.stage(1), Some(Stage::Failed));
}

#[test]
fn a_plaintext_that_lands_after_the_decryption_deadline_is_refused() {
    // The plaintext is due at 428. A 10 s decryption window from the ciphertext at 421 ends at
    // 431: delayed by 4 s, the plaintext lands at 432, before any node can mark the E3 failed.
    let terms = Terms {
        decryption_window: 10,
        ..Terms::default()
    };
    let mut world = world(Setup {
        terms,
        ..Setup::default()
    });
    let plaintext = call_in_flight(&mut world, "PublishPlaintext");
    world.act(plaintext, "delay", 4).expect("a delay");
    ended(&mut world);
    let publication = call(&world, "PublishPlaintext");
    assert!(!publication.accepted);
    assert_eq!(publication.reason, Some("after the decryption deadline"));
    assert_eq!(world.stage(1), Some(Stage::Failed));
}

#[test]
fn an_e3_has_not_ended_while_a_node_has_yet_to_read_it() {
    let mut world = world(Setup::default());
    // Op 2 reads the chain a day late: the others are done with E3 1 long before it sees it.
    world
        .make(Move::Lag {
            operator: 2,
            secs: 86_400,
        })
        .expect("a lag");
    ended(&mut world);
    assert!(world.state(0).now > 86_400);
    // The late reader took the very same log. Its delivery still has its own time and row ID.
    let reads: Vec<_> = world
        .events()
        .iter()
        .filter_map(|event| match &event.body {
            Body::Step(step) if step.input.name == "E3Requested" => {
                Some((event, step.log.unwrap()))
            }
            _ => None,
        })
        .collect();
    let (last, position) = reads.last().unwrap();
    assert_eq!(last.lane, 2);
    assert_eq!(reads.len(), 4);
    assert!(reads[..3]
        .iter()
        .all(|(early, log)| log == position && early.at < last.at && early.id < last.id));
}

#[test]
fn gossip_in_flight_across_a_new_split_is_lost() {
    let mut world = world(Setup::default());
    let (item, to) = step_until(&mut world, "gossip in flight", |world| {
        let state = world.state(0);
        let gossip = state.flights.iter().find(|flight| flight.kind == "gossip");
        gossip.map(|flight| (flight.id, flight.lane))
    });
    // Cut its recipient off before it lands.
    let split = Network {
        links: vec![Link {
            operator: to,
            cut: true,
            ..Link::default()
        }],
        ..Network::default()
    };
    world
        .make(Move::Network { network: split })
        .expect("a split");
    landed(&mut world, item);
    let landed = world
        .events()
        .iter()
        .find(|event| event.item == Some(item))
        .expect("it landed");
    assert!(
        matches!(&landed.body, Body::Lost { reason, .. } if reason.contains("split")),
        "{:?}",
        landed.summary
    );
}

#[test]
fn a_delayed_timer_keeps_its_time_while_its_deadline_holds() {
    let mut world = world(Setup::default());
    stage(&mut world, "Requested");
    let timer = |world: &World| {
        let state = world.state(0);
        let tick = state
            .flights
            .iter()
            .find(|f| f.kind == "tick" && f.lane == 4);
        tick.map(|flight| (flight.id, flight.due))
    };
    let (tick, due) = step_until(&mut world, "op 4's timer", &timer);
    world.act(tick, "delay", 60).expect("a delay");
    // Op 4's drain setting reaches it, and leaves its deadline as it was.
    world
        .make(Move::Drain {
            operator: 4,
            on: true,
        })
        .expect("a drain");
    let setting = |world: &World| {
        let state = world.state(0);
        state
            .flights
            .iter()
            .any(|f| f.kind == "setting" && f.lane == 4)
    };
    step_until(&mut world, "op 4's drain setting landing", |world| {
        (!setting(world)).then_some(())
    });
    assert_eq!(timer(&world).map(|(_, due)| due), Some(due + 60));
}

#[test]
fn a_run_records_no_more_than_a_replay_takes() {
    let mut world = world(Setup::default());
    for secs in 0..10_000 {
        world
            .make(Move::Lag {
                operator: 1,
                secs: secs % 2,
            })
            .expect("a change");
    }
    let full = world.make(Move::Lag {
        operator: 1,
        secs: 5,
    });
    let Err(error) = full else {
        panic!("the recipe is full");
    };
    assert!(error.contains("at most 10000 changes"), "{error}");
    assert!(World::replay(&world.recipe(), 1).is_ok());
}

#[test]
fn a_setup_names_each_link_once_and_holds_its_seed_exactly() {
    let twice = Network {
        links: vec![
            Link {
                operator: 1,
                latency: 5,
                ..Link::default()
            },
            Link {
                operator: 1,
                cut: true,
                ..Link::default()
            },
        ],
        ..Network::default()
    };
    let error = twice.check(4).expect_err("two links for op 1");
    assert!(error.contains("more than one link"), "{error}");
    let seed = Setup {
        seed: 1 << 53,
        ..Setup::default()
    };
    assert!(seed.check().is_err());
}

#[test]
fn an_e3_has_not_ended_while_a_node_that_is_down_has_yet_to_read_it() {
    let mut world = world(Setup::default());
    // Op 2 is down before the request lands, and takes no seat: it reads the request as it starts.
    world
        .make(Move::Down { operator: 2 })
        .expect("op 2 goes down");
    let ran = world.run(&Until::Ended { e3: 1 }).expect("a valid wait");
    assert!(!ran.reached, "the E3 ended while op 2 had yet to read it");
    assert_eq!(world.stage(1), Some(Stage::Complete));
    world.make(Move::Up { operator: 2 }).expect("op 2 starts");
    ended(&mut world);
}

#[test]
fn a_member_outside_the_roster_collects_shares_once_it_has_the_ciphertext() {
    let mut world = world(Setup::default());
    stage(&mut world, "KeyPublished");
    // Party 2 is outside the roster of two.
    let outside = party(&world, 2);
    let label = |world: &World| {
        let state = world.state(0);
        let op = state.operators.iter().find(|op| op.number == outside);
        let e3 = op.and_then(|op| op.e3s.iter().find(|e3| e3.e3 == 1));
        e3.and_then(|e3| e3.progress.as_ref())
            .map(|p| p.label.clone())
    };
    let fetch = |world: &World| {
        let state = world.state(0);
        let flight = state
            .flights
            .iter()
            .find(|f| f.kind == "ciphertext" && f.lane == outside);
        flight.map(|flight| flight.id)
    };
    // Its node reads the ciphertext's publication, and fetches its bytes: they are on their way.
    let item = step_until(&mut world, "the ciphertext's fetch", &fetch);
    assert_eq!(
        label(&world).as_deref(),
        Some("decryption · fetching the ciphertext")
    );
    landed(&mut world, item);
    assert_eq!(
        label(&world).as_deref(),
        Some("decryption · no secret key share: it collects shares")
    );
}

#[test]
fn a_full_committee_waits_its_dkg_window_for_a_mark_made_before_the_seed() {
    let mut world = world(Setup::default());
    // Op 4, first in turn, reads the chain 98 s late: it marks the E3 failed at the ticket
    // deadline, before it reads the seed, while the others' N tickets are in.
    world
        .make(Move::Lag {
            operator: 4,
            secs: 98,
        })
        .expect("a lag");
    stage(&mut world, "CommitteeFinalized");
    let mark = call(&world, "MarkFailed");
    assert!(!mark.accepted);
    assert_eq!(mark.reason, Some("the stage's deadline has not passed"));
    ended(&mut world);
    assert_eq!(world.stage(1), Some(Stage::Complete));
}

/// A proposal to slash `accused`, with the H votes of a Minimum committee, whose window ends at
/// `deadline`.
fn slash(accused: Address, deadline: UnixSecs) -> Transaction {
    let vote = |voter: u64| SignedVote {
        vote: Vote {
            e3: e3(1),
            accusation_id: B256::ZERO,
            voter: address(voter),
            data_hash: B256::ZERO,
            issued_at: 110,
            deadline,
        },
        signature: Bytes::new(),
    };
    Transaction::ProposeSlash {
        manager: Address::ZERO,
        accused,
        proof_type: ProofType::C0PkBfv,
        proof: proof(1),
        votes: vec![vote(1), vote(2)],
    }
}

#[test]
fn a_slash_counts_its_votes_until_their_deadline_and_not_after() {
    for (at, refusal) in [(3_710, None), (3_711, Some("after the votes' deadline"))] {
        let mut contracts = Contracts::default();
        contracts.request(e3(1), Terms::default(), 1);
        let landed = contracts.execute(address(4), e3(1), &slash(address(3), 3_710), at);
        assert_eq!(landed.err(), refusal, "landing at {at}");
    }
}

#[test]
fn a_slash_after_the_release_is_refused() {
    let mut contracts = Contracts::default();
    contracts.request(e3(1), Terms::default(), 1);
    contracts.release(e3(1)).expect("a release");
    let landed = contracts.execute(address(4), e3(1), &slash(address(3), 3_710), 200);
    assert_eq!(landed.err(), Some("already released"));
}

#[test]
fn a_run_at_its_delivery_limit_can_still_move_the_clock() {
    let mut world = world(Setup::default());
    until(&mut world, Until::Idle);
    world.delivered_already(1_000_000);
    // Nothing is in flight: the clock moves, and nothing needs delivering.
    let at = world.state(0).now + 60;
    let ran = world.run(&Until::Time { at }).expect("a wait");
    assert!(ran.reached);
    assert_eq!(ran.steps, 0);
    assert_eq!(world.state(0).now, at);
    // A run that needs a delivery says why it cannot have one.
    world
        .make(Move::Request {
            terms: Terms::default(),
        })
        .expect("a request");
    let Err(error) = world.make(Move::Steps { count: 1 }) else {
        panic!("a delivery past the limit");
    };
    assert!(error.contains("at most 1000000 things"), "{error}");
}
