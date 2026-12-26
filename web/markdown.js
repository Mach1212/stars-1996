// Draws the Markdown of an answer. An answer comes from a model that quotes web pages, so nothing in it
// is trusted: its letters only ever become text, and a link leads to a web address or is none.

const ITEM = /^(\s*)([-*+]|\d{1,9}[.)])\s+(.*)$/;
const HEADING = /^#{1,6}\s+(.*?)\s*#*$/;
const RULE = /^\s*([-*_])(\s*\1){2,}\s*$/;
const FENCE = /^\s*(```|~~~)/;
const COLUMNS = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;
// Code, a link, bold, italic and struck text, each as it is written within a line.
const MARKS =
  /(`+)(.+?)\1(?!`)|\[([^\]]+)\]\(<?((?:[^\s()<>]|\([^\s()]*\))+)>?(?:\s+"[^"]*")?\)|<(https?:\/\/[^\s<>]+)>|\*\*(.+?)\*\*|__(.+?)__|\*([^\s*](?:.*?[^\s*])?)\*|(?<!\w)_([^\s_](?:.*?[^\s_])?)_(?!\w)|~~(.+?)~~|(https?:\/\/[^\s<>()]*[^\s<>().,;:!?'"*_])/;

/** @param {string} tag @param {(Node | string)[]} inside */
function element(tag, inside) {
  const made = document.createElement(tag);
  made.append(...inside);
  return made;
}

/**
 * Where a link may lead, or nothing.
 * @param {string} address
 */
export function webAddress(address) {
  const url = URL.canParse(address) ? new URL(address) : null;
  return url && /^https?:$/.test(url.protocol) ? url : null;
}

/** @param {string} address @param {(Node | string)[]} inside */
export function link(address, inside) {
  const url = webAddress(address);
  if (!url) return element("span", inside);
  const made = /** @type {HTMLAnchorElement} */ (element("a", inside));
  made.href = url.href;
  made.target = "_blank";
  made.rel = "noopener noreferrer nofollow";
  return made;
}

/**
 * @param {string} text
 * @returns {(Node | string)[]}
 */
function inline(text) {
  const parts = [];
  for (let rest = text; rest; ) {
    const found = MARKS.exec(rest);
    if (!found) {
      parts.push(plain(rest));
      break;
    }
    parts.push(plain(rest.slice(0, found.index)));
    const [all, , code, label, address, bare, bold, bold2, italic, italic2, struck, typed] = found;
    if (code) parts.push(element("code", [code.trim()]));
    else if (label) parts.push(link(address, inline(label)));
    else if (bare ?? typed) parts.push(link(bare ?? typed, [bare ?? typed]));
    else if (bold ?? bold2) parts.push(element("b", inline(bold ?? bold2)));
    else if (italic ?? italic2) parts.push(element("i", inline(italic ?? italic2)));
    else parts.push(element("s", inline(struck)));
    rest = rest.slice(found.index + all.length);
  }
  return parts;
}

/** Text with the signs that a backslash kept from meaning something. @param {string} text */
function plain(text) {
  return text.replace(/\\([\\`*_{}[\]()#+\-.!|<>~])/g, "$1");
}

/** @param {string} line */
function cells(line) {
  const inside = line.trim().replace(/^\|/, "").replace(/(?<!\\)\|$/, "");
  return inside.split(/(?<!\\)\|/).map((cell) => inline(cell.trim()));
}

/** Whether a line begins something that is no paragraph. @param {string} line */
function begins(line) {
  return [ITEM, HEADING, RULE, FENCE, /^\s*>/].some((sign) => sign.test(line));
}

/**
 * @param {string[]} lines
 * @returns {Node[]}
 */
function blocks(lines) {
  const made = [];
  let at = 0;
  /** Takes the lines from here for as long as they fit. @param {(line: string) => boolean} fits */
  const take = (fits) => {
    const from = at;
    while (at < lines.length && fits(lines[at])) at += 1;
    return lines.slice(from, at);
  };
  while (at < lines.length) {
    const line = lines[at];
    if (!line.trim()) {
      at += 1;
    } else if (FENCE.test(line)) {
      at += 1;
      const code = take((other) => !FENCE.test(other));
      at += 1;
      made.push(element("pre", [element("code", [code.join("\n")])]));
    } else if (HEADING.test(line)) {
      at += 1;
      made.push(element("h4", inline(line.match(HEADING)[1])));
    } else if (RULE.test(line)) {
      at += 1;
      made.push(element("hr", []));
    } else if (/^\s*>/.test(line)) {
      const quoted = take((other) => /^\s*>/.test(other));
      made.push(element("blockquote", blocks(quoted.map((l) => l.replace(/^\s*>\s?/, "")))));
    } else if (ITEM.test(line)) {
      made.push(list(take((other) => !/^\S/.test(other) || ITEM.test(other))));
    } else if (line.includes("|") && COLUMNS.test(lines[at + 1] ?? "")) {
      const [head, , ...rows] = take((other) => other.includes("|"));
      const row = (tag, of) => element("tr", cells(of).map((cell) => element(tag, cell)));
      const table = element("table", [row("th", head), ...rows.map((of) => row("td", of))]);
      const box = element("div", [table]);
      box.className = "wide";
      made.push(box);
    } else {
      at += 1;
      const rest = take((other) => other.trim() !== "" && !begins(other));
      const text = [line, ...rest].map((l) => l.trim()).join("\n");
      made.push(element("p", inline(text)));
    }
  }
  return made;
}

/** A list with the lists in its items. @param {string[]} lines */
function list(lines) {
  const [, depth, sign] = lines[0].match(ITEM);
  /** @type {string[][]} */
  const items = [];
  for (const line of lines) {
    const found = line.match(ITEM);
    if (found && found[1].length <= depth.length) items.push([found[3]]);
    else items.at(-1).push(line);
  }
  const made = element(
    /\d/.test(sign) ? "ol" : "ul",
    items.map(([first, ...more]) => {
      const indent = Math.min(...more.filter((l) => l.trim()).map((l) => l.search(/\S/)));
      const inside = blocks(more.map((l) => l.slice(indent)));
      return element("li", [...inline(first), ...inside]);
    }),
  );
  if (made instanceof HTMLOListElement) made.start = parseInt(sign, 10);
  return made;
}

/** @param {string} text */
export function draw(text) {
  return blocks(text.replaceAll("\r", "").replaceAll("\t", "    ").split("\n"));
}
