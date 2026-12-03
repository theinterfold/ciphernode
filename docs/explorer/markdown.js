"use strict";

// Renders the book's Markdown: headings, paragraphs, block quotes, lists, tables, fenced code,
// rules, inline code, bold, emphasis, and inline and reference links. Every node is built from
// text; nothing is parsed as HTML.

const INLINE =
  /(`+)(.+?)\1|\[((?:[^[\]]|\[[^\]]*\])+)\](?:\(([^)\s]+)\)|\[([^\]]*)\])?|\*\*(.+?)\*\*|(?<!\w)_(.+?)_(?!\w)/g;
const LIST_ITEM = /^(\s*)([-*]|\d+\.)\s+(.*)$/;
const FENCE = /^\s*```/;
const HEADING = /^(#{1,6})\s+(.*)$/;
const RULE = /^\s*(-{3,}|\*{3,}|_{3,})\s*$/;
const QUOTE = /^\s*>/;
const TABLE_RULE = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;
const DEFINITION = /^\s{0,3}\[([^\]]+)\]:\s*(\S*)\s*$/;

const indentOf = (line) => line.match(/^\s*/)[0].length;
const refKey = (label) => label.trim().replace(/\s+/g, " ").toLowerCase();

function node(tag, className, text) {
  const made = document.createElement(tag);
  if (className) made.className = className;
  if (text !== undefined) made.textContent = text;
  return made;
}

function filled(tag, children) {
  const made = node(tag);
  made.append(...children);
  return made;
}

function anchor(href, children) {
  const made = filled("a", children);
  made.href = href;
  return made;
}

// Rust blocks get a class per token: keyword, type, function, macro, constant, number, string,
// lifetime, attribute and comment. Comments and strings are matched first, so the words and
// slashes inside them stay theirs: `"// no"`, `'static`.
const RUST_KEYWORDS = new Set(
  `as async await break const continue crate dyn else enum extern false fn for if impl in let
  loop match mod move mut pub ref return self Self static struct super trait true type unsafe
  use where while`.split(/\s+/),
);
const RUST_PRIMITIVES = new Set(
  "bool char f32 f64 i8 i16 i32 i64 i128 isize str u8 u16 u32 u64 u128 usize".split(" "),
);
const RUST_TOKEN = new RegExp(
  [
    String.raw`(?<comment>\/\/[^\n]*|\/\*[\s\S]*?\*\/)`,
    String.raw`(?<string>b?"(?:\\[\s\S]|[^"\\])*"|b?'(?:\\.|[^\\'\n])')`,
    String.raw`(?<lifetime>'\w+)`,
    String.raw`(?<attribute>#!?\[[^\]\n]*\])`,
    String.raw`(?<number>\b\d[\d_]*(?:\.\d[\d_]*)?\w*)`,
    String.raw`(?<word>\b[A-Za-z_]\w*\b)`,
  ].join("|"),
  "g",
);

// A word's kind can depend on what follows it: `name!(` is a macro, `name(` a function call.
function rustWord(word, rest) {
  if (RUST_KEYWORDS.has(word)) return "keyword";
  if (/^!(?!=)/.test(rest)) return "macro";
  if (RUST_PRIMITIVES.has(word) || /^[A-Z](?:\w*[a-z]\w*)?$/.test(word)) return "type";
  if (/^[A-Z][A-Z\d_]+$/.test(word)) return "constant";
  if (/^\s*(?:::\s*<[^>]*>\s*)?\(/.test(rest)) return "function";
  return null;
}

function highlightRust(source) {
  const out = [];
  let at = 0;
  for (const match of source.matchAll(RUST_TOKEN)) {
    let [token] = match;
    let kind = Object.keys(match.groups).find((name) => match.groups[name] !== undefined);
    if (kind === "word") {
      kind = rustWord(token, source.slice(match.index + token.length));
      if (kind === "macro") token += "!";
    }
    if (!kind) continue;
    out.push(source.slice(at, match.index), node("span", `tok-${kind}`, token));
    at = match.index + token.length;
  }
  out.push(source.slice(at));
  return out.filter((part) => part !== "");
}

function inline(text, context) {
  const out = [];
  let at = 0;
  for (const match of text.matchAll(INLINE)) {
    const [whole, , code, label, url, ref, strong, emphasis] = match;
    out.push(text.slice(at, match.index));
    at = match.index + whole.length;
    if (code !== undefined) {
      const span = node("code", "", code);
      const href = context.code(code);
      out.push(href ? anchor(href, [span]) : span);
    } else if (label !== undefined) {
      // A label without a URL or a known reference is plain text in brackets.
      const target = url ?? context.refs.get(refKey(ref || label));
      const content = inline(label, { ...context, code: () => null });
      const href = target === undefined ? null : context.link(target);
      if (href) out.push(anchor(href, content));
      else out.push(...(target === undefined ? ["[", ...content, "]"] : content));
    } else if (strong !== undefined) {
      out.push(filled("strong", inline(strong, context)));
    } else {
      out.push(filled("em", inline(emphasis, context)));
    }
  }
  out.push(text.slice(at));
  return out.filter((part) => part !== "");
}

// GitHub's heading anchors: lower case, punctuation dropped, spaces as hyphens, repeats numbered.
function section(heading, seen) {
  const base = heading.textContent
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\s_-]/gu, "")
    .replace(/\s/g, "-");
  const count = seen.get(base) ?? 0;
  seen.set(base, count + 1);
  return count ? `${base}-${count}` : base;
}

function cells(line) {
  const out = [""];
  let code = false;
  for (const char of line.trim().replace(/^\||\|$/g, "")) {
    if (char === "`") code = !code;
    if (char === "|" && !code) out.push("");
    else out[out.length - 1] += char;
  }
  return out.map((cell) => cell.trim());
}

function table(lines, i, context, out) {
  const grid = node("table");
  const head = grid.createTHead().insertRow();
  for (const cell of cells(lines[i])) {
    const th = filled("th", inline(cell, context));
    th.scope = "col";
    head.append(th);
  }
  const body = grid.createTBody();
  for (i += 2; i < lines.length && /^\s*\|/.test(lines[i]); i += 1) {
    const row = body.insertRow();
    for (const cell of cells(lines[i])) row.insertCell().append(...inline(cell, context));
  }
  const wrap = node("div", "table-wrap");
  wrap.append(grid);
  out.append(wrap);
  return i;
}

// An item owns the lines indented past its marker, including blank lines inside it.
function list(lines, i, context, out) {
  const depth = indentOf(lines[i]);
  const ordered = /^\s*\d/.test(lines[i]);
  const sibling = (j) => {
    const item = (lines[j] ?? "").match(LIST_ITEM);
    return item && item[1].length === depth && /\d/.test(item[2]) === ordered;
  };
  const nextFilled = (j) => {
    while (j < lines.length && !lines[j].trim()) j += 1;
    return j;
  };
  const items = node(ordered ? "ol" : "ul");
  if (ordered) items.start = parseInt(lines[i], 10);
  while (sibling(i)) {
    const [, lead, marker, first] = lines[i].match(LIST_ITEM);
    const content = lead.length + marker.length + 1;
    const body = [first];
    for (i += 1; i < lines.length; i += 1) {
      const blank = !lines[i].trim();
      if (blank && indentOf(lines[nextFilled(i)] ?? "") <= depth) break;
      if (!blank && indentOf(lines[i]) <= depth) break;
      body.push(lines[i].slice(Math.min(content, indentOf(lines[i]))));
    }
    items.append(filled("li", [blocks(body, context)]));
    if (sibling(nextFilled(i))) i = nextFilled(i);
  }
  out.append(items);
  return i;
}

function blocks(lines, context) {
  const isTable = (j) => /^\s*\|/.test(lines[j]) && TABLE_RULE.test(lines[j + 1] ?? "");
  const opensBlock = (j) =>
    [FENCE, HEADING, RULE, QUOTE, LIST_ITEM].some((rule) => rule.test(lines[j])) || isTable(j);
  const out = document.createDocumentFragment();
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (!line.trim()) {
      i += 1;
    } else if (FENCE.test(line)) {
      const fence = indentOf(line);
      const language = line.trim().slice(3).trim();
      const source = [];
      for (i += 1; i < lines.length && !FENCE.test(lines[i]); i += 1) {
        source.push(lines[i].slice(Math.min(fence, indentOf(lines[i]))));
      }
      i += 1;
      const code = node("code");
      if (language === "rust") code.append(...highlightRust(source.join("\n")));
      else code.textContent = source.join("\n");
      out.append(filled("pre", [code]));
    } else if (HEADING.test(line)) {
      const [, marks, title] = line.match(HEADING);
      const heading = filled(marks.length <= 2 ? "h3" : "h4", inline(title, context));
      heading.dataset.section = section(heading, context.sections);
      heading.tabIndex = -1;
      out.append(heading);
      i += 1;
    } else if (RULE.test(line)) {
      out.append(node("hr"));
      i += 1;
    } else if (QUOTE.test(line)) {
      const quoted = [];
      for (; i < lines.length && QUOTE.test(lines[i]); i += 1) {
        quoted.push(lines[i].replace(/^\s*>\s?/, ""));
      }
      out.append(filled("blockquote", [blocks(quoted, context)]));
    } else if (isTable(i)) {
      i = table(lines, i, context, out);
    } else if (LIST_ITEM.test(line)) {
      i = list(lines, i, context, out);
    } else {
      const words = [];
      while (i < lines.length && lines[i].trim() && (!words.length || !opensBlock(i))) {
        words.push(lines[i].trim());
        i += 1;
      }
      out.append(filled("p", inline(words.join(" "), context)));
    }
  }
  return out;
}

// `link(target)` returns an href for a link target, or null to show only its text.
// `code(text)` returns an href for inline code, or null.
function renderMarkdown(text, { link, code }) {
  const refs = new Map();
  const lines = [];
  const source = text.split("\n");
  let fenced = false;
  for (let i = 0; i < source.length; i += 1) {
    if (FENCE.test(source[i])) fenced = !fenced;
    const definition = !fenced && source[i].match(DEFINITION);
    if (!definition) {
      lines.push(source[i]);
      continue;
    }
    let [, label, target] = definition;
    if (!target && /^\s+\S+\s*$/.test(source[i + 1] ?? "")) target = source[++i].trim();
    if (!refs.has(refKey(label))) refs.set(refKey(label), target);
  }
  return blocks(lines, { link, code, refs, sections: new Map() });
}
