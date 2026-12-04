// Reading paths and concept relationships are editorial. Cargo supplies the crate edges.
const crateGuide = {
  "e3-protocol": ["Protocol rules", 3],
  "e3-engine": ["Durable execution", 4],
  "e3-journal": ["Disk journal", 4],
  "e3-blobs": ["Blob storage", 5],
  "e3-chain": ["Chain adapter", 13],
  "e3-p2p": ["Peer network", 14],
  "e3-jobs": ["Cryptographic jobs", 15],
  "e3-node": ["Node runtime", 12],
  "e3-sim": ["Committee simulator", 17],
  "e3-playground": ["Interactive playground", 17],
};

const concepts = {
  machine: {
    title: "State machine",
    description:
      "An input and its recorded time advance the node by one step. The result is a list of effects for the runtime to carry out.",
    chapter: 3,
    source: "crates/protocol/src/machine.rs",
    crates: ["e3-protocol", "e3-engine", "e3-node", "e3-sim"],
  },
  outbox: {
    title: "Outbox",
    description:
      "The engine commits new effects with the input that caused them. After a restart and chain catch-up, the runtime retries the effects it still owes.",
    chapter: 4,
    source: "crates/state/journal/src/lib.rs",
    crates: ["e3-engine", "e3-journal", "e3-node", "e3-sim"],
  },
  blobs: {
    title: "Blobs",
    description:
      "Keys, shares and proofs live outside the machine state. A reference names the bytes by hash and length; only the public space can serve bytes to committee peers.",
    chapter: 5,
    source: "crates/state/blobs/src/lib.rs",
    crates: ["e3-blobs", "e3-p2p", "e3-jobs", "e3-chain"],
  },
  selection: {
    title: "Selection",
    description:
      "Operators score their tickets against the request’s seed. The registry finalizes a committee only when all N seats are filled.",
    chapter: 6,
    source: "crates/protocol/src/selection.rs",
    crates: ["e3-protocol", "e3-chain"],
  },
  messages: {
    title: "Peer messages",
    description:
      "A signed envelope announces a member’s contribution. The receiving node decides whether to hold, fetch, deliver or drop it before it writes to the journal.",
    chapter: 7,
    source: "crates/protocol/src/wire.rs",
    crates: ["e3-p2p", "e3-protocol", "e3-node"],
  },
  dkg: {
    title: "Key generation",
    description:
      "In distributed key generation (DKG), committee members exchange and check contributions. An aggregator publishes one BFV public key and its proof.",
    chapter: 8,
    source: "crates/protocol/src/dkg/mod.rs",
    crates: ["e3-protocol", "e3-jobs", "e3-p2p", "e3-chain", "e3-sim"],
  },
  roster: {
    title: "Roster",
    description:
      "The roster is the H dealers whose contributions make the key. Decryption uses the roster in the published key proof; a local DKG proposal alone does not establish it.",
    chapter: 8,
    section: "4-the-roster",
    source: "crates/protocol/src/dkg/roster.rs",
    crates: ["e3-protocol", "e3-chain"],
  },
  decryption: {
    title: "Decryption",
    description:
      "Once the ciphertext is available, the aggregator combines T + 1 valid shares from non-expelled members of the published roster and submits the plaintext and proof.",
    chapter: 9,
    source: "crates/protocol/src/decryption/mod.rs",
    crates: ["e3-protocol", "e3-jobs", "e3-chain", "e3-sim"],
  },
  accusations: {
    title: "Accusations",
    description:
      "A failing signed proof gives committee members evidence to check. H votes can establish local conviction; a slash proposal and on-chain expulsion are separate steps.",
    chapter: 10,
    source: "crates/protocol/src/accusation/cases.rs",
    crates: ["e3-protocol", "e3-jobs", "e3-chain"],
  },
  endings: {
    title: "E3 endings",
    description:
      "Completion or failure changes what the node still owes. Open evidence work, settlement or release obligations can keep an E3 after its computation has ended.",
    chapter: 11,
    source: "crates/protocol/src/e3.rs",
    crates: ["e3-protocol", "e3-node", "e3-blobs"],
  },
};

// Each triple is a sentence: subject → relationship → object.
const conceptEdges = [
  ["machine", "emits effects recorded in", "outbox"],
  ["machine", "runs", "selection"],
  ["selection", "names the committee for", "dkg"],
  ["dkg", "exchanges", "messages"],
  ["messages", "can reference", "blobs"],
  ["dkg", "forms a", "roster"],
  ["dkg", "publishes the key for", "decryption"],
  ["roster", "defines eligible senders for", "decryption"],
  ["dkg", "can supply evidence for", "accusations"],
  ["decryption", "can supply evidence for", "accusations"],
  ["decryption", "can lead to", "endings"],
  ["accusations", "can delay", "endings"],
];
