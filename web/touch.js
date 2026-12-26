// What fingers need that a mouse does not: a larger picture, and the keyboard of the phone.

/** How much larger the picture gets at most. */
const LARGEST = 5;
/** How far beside a field a finger may come down, in pixels of the page. */
const BESIDE = 10;
/** Something for Backspace to delete, so that the phone tells of it. */
const NOTHING = " ";

/** Two fingers enlarge the picture and move it about. */
export class Zoom {
  /**
   * @param {HTMLCanvasElement} canvas
   * @param {{ begin: () => void, end: () => void }} tell when the second finger comes, and when all have gone
   */
  constructor(canvas, { begin, end }) {
    this.canvas = canvas;
    /** Whether fingers are at it, and mean nothing else. */
    this.active = false;
    this.reset();
    /** @type {Map<number, { x: number, y: number }>} */
    const fingers = new Map();
    const pair = () => {
      const [a, b] = fingers.values();
      return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, apart: Math.hypot(a.x - b.x, a.y - b.y) || 1 };
    };
    // Before the canvas hears of them, wherever on the page they are.
    const listen = (/** @type {string} */ name, /** @type {(event: PointerEvent) => void} */ hear) =>
      document.addEventListener(name, hear, { capture: true });
    listen("pointerdown", (event) => {
      // Those on a window of Clerk's are not for the picture.
      if (event.pointerType !== "touch" || ![canvas, document.body].includes(event.target)) return;
      fingers.set(event.pointerId, { x: event.clientX, y: event.clientY });
      if (fingers.size !== 2) return;
      this.active = true;
      begin();
    });
    listen("pointermove", (event) => {
      if (!fingers.has(event.pointerId)) return;
      const before = fingers.size > 1 && pair();
      fingers.set(event.pointerId, { x: event.clientX, y: event.clientY });
      if (before) this.move(before, pair());
    });
    const lift = (/** @type {PointerEvent} */ event) => {
      if (!fingers.delete(event.pointerId) || fingers.size || !this.active) return;
      this.active = false;
      end();
    };
    listen("pointerup", lift);
    listen("pointercancel", lift);
  }

  reset() {
    /** How much larger it is, and how far its corner is from where it would be. */
    [this.times, this.x, this.y] = [1, 0, 0];
    this.canvas.style.transform = "";
  }

  /**
   * What was between the fingers stays between them.
   * @param {{ x: number, y: number, apart: number }} before
   * @param {{ x: number, y: number, apart: number }} now
   */
  move(before, now) {
    const { offsetLeft: left, offsetTop: top, offsetWidth: width, offsetHeight: height } = this.canvas;
    const times = Math.min(LARGEST, Math.max(1, (this.times * now.apart) / before.apart));
    const by = times / this.times;
    this.times = times;
    // The page never shows more black than it has to.
    const within = (/** @type {number} */ at, /** @type {number} */ size, /** @type {number} */ room, /** @type {number} */ rest) =>
      size <= room ? rest : Math.min(0, Math.max(room - size, at));
    const x = now.x - (before.x - left - this.x) * by;
    const y = now.y - (before.y - top - this.y) * by;
    this.x = within(x, width * times, innerWidth, (innerWidth - width * times) / 2) - left;
    this.y = within(y, height * times, innerHeight, top) - top;
    this.canvas.style.transform = `translate(${this.x}px, ${this.y}px) scale(${times})`;
  }
}

/**
 * The keyboard of a phone or tablet. It only opens for a field of the page, so an unseen one lies over the
 * field of the game that is written in.
 */
export class Keyboard {
  /**
   * @param {HTMLInputElement} field
   * @param {HTMLCanvasElement} canvas
   * @param {import("./stars_web.js").App} app
   */
  constructor(field, canvas, app) {
    this.field = field;
    this.canvas = canvas;
    this.app = app;
    /** What the field held when the game last heard of it. */
    this.told = NOTHING;
    field.addEventListener("input", (event) => {
      this.tell(event.timeStamp);
      // A word that is still being put together belongs to the phone.
      if (!(/** @type {InputEvent} */ (event).isComposing)) this.clear();
    });
    field.addEventListener("compositionend", () => this.clear());
    field.addEventListener("keydown", (event) => {
      // Letters and Backspace change the field, and are told from there.
      if (event.key.length === 1 || ["Backspace", "Unidentified", "Process"].includes(event.key)) return;
      if (app.key(event.key, event.timeStamp)) event.preventDefault();
    });
    // A phone may have moved the page to show the field above the keyboard.
    field.addEventListener("blur", () => scrollTo(0, 0));
  }

  /** Closes the keyboard when the game has no field any more, as after Enter in a dialog. */
  settle() {
    if (document.activeElement === this.field && !this.app.writing()) this.canvas.focus({ preventScroll: true });
  }

  clear() {
    this.field.value = this.told = NOTHING;
  }

  /** Tells the game how the field changed, as the keys that would have done it. @param {number} now */
  tell(now) {
    const [before, after] = [[...this.told], [...this.field.value]];
    let same = 0;
    while (same < before.length && before[same] === after[same]) same += 1;
    for (let gone = same; gone < before.length; gone += 1) this.app.key("Backspace", now);
    this.app.paste(after.slice(same).join(""), now);
    this.told = this.field.value;
  }

  /**
   * A finger was lifted: opens the keyboard over a field that is written in, and closes it elsewhere.
   * @param {number} x @param {number} y
   */
  tapped(x, y) {
    const [left, top, right, bottom] = this.app.writing() ?? [];
    const frame = this.canvas.getBoundingClientRect();
    const scale = frame.width / this.canvas.width;
    const area = {
      left: frame.left + left * scale,
      top: frame.top + top * scale,
      width: (right - left) * scale,
      height: (bottom - top) * scale,
    };
    const beside = (/** @type {number} */ at, /** @type {number} */ from, /** @type {number} */ size) =>
      Math.max(from - at, at - from - size);
    // Without a field nothing is a number, and nothing is near it.
    if (!(Math.max(beside(x, area.left, area.width), beside(y, area.top, area.height)) <= BESIDE)) {
      this.canvas.focus({ preventScroll: true });
      return;
    }
    for (const [side, pixels] of Object.entries(area)) this.field.style.setProperty(side, `${pixels}px`);
    this.clear();
    this.field.focus();
  }
}
