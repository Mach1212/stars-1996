// The page of the chatbot.

import { loadClerk } from "./clerk.js";
import { draw, link, webAddress } from "./markdown.js";

/**
 * @typedef {{ title: string, url: string | null }} Source
 * @typedef {"done" | "stopped" | "interrupted" | "elsewhere" | { failed: string }} Outcome
 * @typedef {{ question: string, answer: string, sources: Source[], tested: Game[], reports: Source[],
 *   notes: string[], outcome: Outcome }} Turn
 * @typedef {"rebuild" | "original"} Game
 */

const EXAMPLES = [
  "What does Jack of All Trades do?",
  "How do minefields work?",
  "How many advantage points does a new custom race start with? Try it.",
];
const FOUND_A_BUG = "I found a bug.";
const COMPARE = "Does the race wizard show the same as in the original? Compare them.";
/** @type {Record<Game, string>} */
const GAMES = { rebuild: "The rebuild", original: "The original in DOSBox" };
const ENDS = {
  stopped: "Stopped.",
  interrupted: "This answer was interrupted.",
  elsewhere: "Still being answered in another tab.",
};

const find = (/** @type {string} */ id) => document.getElementById(id);
const log = find("log");
const heading = find("title");
const said = find("said");
const form = /** @type {HTMLFormElement} */ (find("question"));
const typed = /** @type {HTMLTextAreaElement} */ (form.elements.namedItem("text"));
const send = /** @type {HTMLButtonElement} */ (find("send"));
const listButton = /** @type {HTMLButtonElement} */ (find("list"));
const newButton = /** @type {HTMLButtonElement} */ (find("new"));

let clerk = null;
/** The conversation that is shown, once it has an id. @type {string | null} */
let conversation = null;
/** Stops the answer that is coming. @type {AbortController | null} */
let coming = null;
/** Counts what is shown, so that what comes late for something else is left out. */
let shown = 0;

/** @param {string} tag @param {object} about @param {(Node | string)[]} inside */
function make(tag, about, ...inside) {
  const made = Object.assign(document.createElement(tag), about);
  made.append(...inside);
  return made;
}

/** @param {string} text @param {() => void} press */
function button(text, press, about = {}) {
  return make("button", { type: "button", onclick: press, ...about }, text);
}

const line = (/** @type {string} */ text) => make("p", { className: "aside" }, text);

/**
 * Asks the server for something, as whoever is signed in.
 * @param {string} path @param {RequestInit} [request]
 */
async function call(path, request = {}) {
  const token = await clerk.session?.getToken();
  const headers = { authorization: `Bearer ${token}`, "content-type": "application/json" };
  const response = await fetch(path, { ...request, headers }).catch((error) => {
    throw request.signal?.aborted ? error : new Error("The server did not answer. Try again.");
  });
  if (!response.ok) throw new Error((await response.text()) || "This did not work. Try again.");
  return response;
}

/** The buttons for what can be done now. */
function settle() {
  send.textContent = coming ? "Stop" : "Ask";
  send.disabled = !coming && !typed.value.trim();
  listButton.disabled = Boolean(coming);
  newButton.disabled = Boolean(coming);
}

/** How far the end of the conversation is below what is seen of it. */
function below() {
  const last = log.lastElementChild;
  return last ? last.getBoundingClientRect().bottom - form.getBoundingClientRect().top : 0;
}

/** Shows the end of the conversation, or as much of the last answer as fits below its question. */
function showEnd() {
  const last = log.lastElementChild;
  if (!last) return;
  // On a phone the page scrolls, and not the conversation in it.
  const itself = getComputedStyle(log).overflowY === "auto";
  const top = itself ? log.getBoundingClientRect().top : 0;
  const by = Math.min(below() + 12, last.getBoundingClientRect().top - top);
  if (by > 0) (itself ? log : window).scrollBy(0, by);
}

/** Keeps the end in view for whoever is looking at it. @param {() => void} change */
function follow(change) {
  const atEnd = below() < 40;
  change();
  if (atEnd) showEnd();
}

/** One question with what has come of its answer. */
class Exchange {
  /** @param {string} question */
  constructor(question) {
    this.question = question;
    this.text = "";
    this.drawing = 0;
    this.badge = make("p", { className: "tested", hidden: true });
    /** The screen of each game that was tried out. @type {Map<Game, HTMLImageElement>} */
    this.screens = new Map();
    this.pictures = make("div", { className: "screens" });
    this.answer = make("div", { className: "answer" });
    this.reports = make("div", {});
    this.notes = make("div", {});
    this.status = make("p", { className: "status", hidden: true });
    this.sources = make("ul", {});
    this.from = make("div", { className: "sources", hidden: true }, make("h4", {}, "Sources"));
    this.from.append(this.sources);
    this.end = make("div", {});
    const parts = [this.badge, this.pictures, this.answer, this.reports, this.notes, this.status, this.from];
    const asked = make("p", { className: "asked" }, make("b", {}, "You: "), question);
    this.element = make("section", {}, asked, ...parts, this.end);
  }

  /** @param {string} text */
  add(text) {
    this.text += text;
    this.status.hidden = true;
    // Many pieces come between two pictures of the screen.
    this.drawing ||= requestAnimationFrame(() => {
      this.drawing = 0;
      follow(() => this.answer.replaceChildren(...draw(this.text)));
    });
  }

  /** @param {string} text */
  tell(text) {
    this.status.textContent = text;
    this.status.hidden = false;
    said.textContent = text;
  }

  /** @param {Source} source */
  cite({ title, url }) {
    const host = url && webAddress(url)?.hostname.replace(/^www\./, "");
    const item = make("li", {}, host ? link(url, [title]) : title);
    if (host && host !== title) item.append(make("small", {}, ` ${host}`));
    this.sources.append(item);
    this.from.hidden = false;
  }

  /** @param {Source} report */
  tellReport({ title, url }) {
    this.reports.append(make("p", { className: "reported" }, "Reported on GitHub: ", link(url, [title])));
  }

  /** Says what it was tried out in. @param {Game[]} games */
  test(games) {
    this.badge.hidden = games.length === 0;
    if (games.length > 1) this.badge.textContent = "Compared with the original in DOSBox";
    else if (games[0] === "original") this.badge.textContent = "Tried out in the original in DOSBox";
    else this.badge.textContent = "Tried out in a test Stars!";
  }

  /** @param {{ game: Game, png: string }} shown */
  show({ game, png }) {
    let screen = this.screens.get(game);
    if (!screen) {
      const alt = `The screen of the test Stars!: ${GAMES[game]}`;
      screen = make("img", { alt, width: 1024, height: 768 });
      this.screens.set(game, screen);
      this.pictures.append(make("figure", {}, screen, make("figcaption", {}, GAMES[game])));
      this.test([...this.screens.keys()]);
    }
    screen.src = `data:image/png;base64,${png}`;
  }

  /** @param {Outcome} outcome */
  finish(outcome) {
    this.status.hidden = true;
    const failed = typeof outcome === "object";
    const text = failed ? outcome.failed : ENDS[outcome];
    if (!text) return;
    this.end.replaceChildren(line(text));
    if (failed) this.end.append(button("Try again", () => ask(this.question)));
    if (outcome === "elsewhere") {
      this.end.append(button("Check again", () => open(conversation)));
    }
  }

  /** @param {Turn} turn */
  static of(turn) {
    const exchange = new Exchange(turn.question);
    exchange.answer.append(...draw(turn.answer));
    exchange.test(turn.tested);
    turn.sources.forEach((source) => exchange.cite(source));
    turn.reports.forEach((report) => exchange.tellReport(report));
    exchange.notes.append(...turn.notes.map(line));
    exchange.finish(turn.outcome);
    return exchange;
  }
}

/** @param {string} title @param {(Node | string)[]} inside */
function show(title, ...inside) {
  shown += 1;
  heading.textContent = title;
  log.replaceChildren(...inside);
  settle();
  return shown;
}

/** What there is before the first question. */
async function begin() {
  conversation = null;
  const examples = EXAMPLES.map((text) => make("li", {}, button(text, () => ask(text), { className: "link" })));
  const recent = make("div", {});
  const now = show("New conversation", make("p", {}, "For example:"), make("ul", {}, ...examples), recent);
  try {
    const list = await (await call("/api/chats")).json();
    if (now !== shown || !list.length) return;
    recent.append(make("p", {}, "Your last conversations:"), entries(list.slice(0, 5)));
  } catch (error) {
    if (now === shown) recent.append(line(error.message));
  }
}

/** @param {{ id: string, title: string, at: number }[]} list */
function entries(list, deletes = false) {
  const items = list.map(({ id, title, at }) => {
    const item = make("li", {}, button(title, () => open(id), { className: "link" }));
    item.append(make("small", {}, ` ${new Date(at).toLocaleString()} `));
    if (deletes) item.append(button("Delete", () => remove(id, title), { ariaLabel: `Delete ${title}` }));
    return item;
  });
  return make("ul", {}, ...items);
}

async function showList() {
  conversation = null;
  const now = show("Your conversations", line("Loading…"));
  try {
    const list = await (await call("/api/chats")).json();
    if (now !== shown) return;
    log.replaceChildren(list.length ? entries(list, true) : line("There are none yet."));
  } catch (error) {
    if (now === shown) log.replaceChildren(line(error.message), button("Try again", showList));
  }
}

/** @param {string} id */
async function open(id) {
  conversation = null;
  const now = show("Your conversations", line("Loading…"));
  try {
    const { title, turns } = await (await call(`/api/chats/${id}`)).json();
    if (now !== shown) return;
    conversation = id;
    show(title, ...turns.map((/** @type {Turn} */ turn) => Exchange.of(turn).element));
    showEnd();
  } catch (error) {
    if (now === shown) log.replaceChildren(line(error.message), button("Try again", () => open(id)));
  }
}

/** @param {string} id @param {string} title */
async function remove(id, title) {
  if (!confirm(`Delete “${title}”? Its questions and answers are gone for good.`)) return;
  try {
    await call(`/api/chats/${id}`, { method: "DELETE" });
    await showList();
  } catch (error) {
    alert(error.message);
  }
}

/** The events of a response, as they come. @param {Response} response */
async function* events(response) {
  const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
  let rest = "";
  for (;;) {
    const { done, value } = await reader.read();
    if (done) return;
    const parts = (rest + value).split("\n\n");
    rest = parts.pop();
    for (const part of parts) {
      if (part.startsWith("data:")) yield JSON.parse(part.slice(5));
    }
  }
}

/** @param {string} question */
async function ask(question) {
  if (coming) return;
  const stop = new AbortController();
  coming = stop;
  if (!conversation) show("New conversation");
  const exchange = new Exchange(question);
  log.append(exchange.element);
  exchange.tell("Looking it up…");
  settle();
  // The keyboard of a phone would cover the answer.
  if (matchMedia("(pointer: coarse)").matches) typed.blur();
  showEnd();
  /** @type {Outcome} */
  let outcome = { failed: "The connection to the server broke off. Try again." };
  try {
    const body = JSON.stringify({ id: conversation, question });
    const response = await call("/api/chats", { method: "POST", body, signal: stop.signal });
    for await (const event of events(response)) {
      const [[kind, what]] = Object.entries(event);
      if (kind === "ended") outcome = what;
      else follow(() => hear(exchange, kind, what));
    }
  } catch (error) {
    outcome = stop.signal.aborted ? "stopped" : { failed: error.message };
  }
  coming = null;
  follow(() => exchange.finish(outcome));
  said.textContent = outcome === "done" ? "The answer is ready." : exchange.end.textContent;
  settle();
}

/** @param {Exchange} exchange @param {string} kind @param {any} what */
function hear(exchange, kind, what) {
  switch (kind) {
    case "started":
      conversation = what.id;
      heading.textContent = what.title;
      return;
    case "status":
      return exchange.tell(what);
    case "text":
      return exchange.add(what);
    case "source":
      return exchange.cite(what);
    case "report":
      return exchange.tellReport(what);
    case "screen":
      return exchange.show(what);
    case "note":
      return exchange.notes.append(line(what));
  }
}

function askTyped() {
  const question = typed.value.trim();
  if (!question || coming) return;
  typed.value = "";
  ask(question);
}

form.onsubmit = (event) => {
  event.preventDefault();
  if (coming) coming.abort();
  else askTyped();
};
typed.oninput = settle;
typed.onkeydown = (event) => {
  if (event.key !== "Enter" || event.shiftKey || event.isComposing) return;
  event.preventDefault();
  if (!event.repeat) askTyped();
};
listButton.onclick = showList;
newButton.onclick = begin;

/** Shows the chatbot to whoever is signed in, and to others only how to sign in. @param {boolean} known */
function admit(known) {
  form.hidden = listButton.hidden = newButton.hidden = !known;
  if (known) {
    begin();
    return;
  }
  coming?.abort();
  const signIn = button("Sign in", () => clerk.openSignIn());
  show("Sign in to ask", line("It answers people with an account, the same as for multiplayer."), signIn);
}

try {
  const response = await fetch("/config.json");
  if (!response.ok) throw new Error(`/config.json: ${response.status}`);
  const config = await response.json();
  if (config.chat && config.dosbox) {
    EXAMPLES.push(COMPARE);
    find("dosbox").hidden = false;
  }
  if (config.chat && config.issues) {
    EXAMPLES.push(FOUND_A_BUG);
    const bugs = /** @type {HTMLAnchorElement} */ (find("bugs"));
    bugs.href = `https://github.com/${config.issues}/issues`;
    find("reports").hidden = false;
  }
  if (config.chat) {
    clerk = await loadClerk(config.clerk, location.pathname);
    /** @type {string | null | undefined} */
    let person;
    clerk.addListener(({ user }) => {
      // Nothing is known yet while it is undefined.
      if (user === undefined || (user?.id ?? null) === person) return;
      person = user?.id ?? null;
      admit(person !== null);
    });
  } else {
    show("No chatbot", line("Whoever runs this server has not set up the chatbot."));
  }
} catch (error) {
  console.error(error);
  show("No connection", line("The chatbot could not start. Reload the page to try again."));
}
