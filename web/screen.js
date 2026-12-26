// The canvas: shows what the client draws, and hands it the mouse, the fingers and the keyboard.

import { Keyboard, Zoom } from "./touch.js";

const TICK = 50;
// Two presses this soon after one another, in milliseconds, and this near, in pixels, are a double click.
const DOUBLE = 450;
const NEAR = 6;
// Fingers come down less exactly, and tremble.
const NEAR_FINGER = 24;
const STILL_FINGER = 10;
// A finger presses only after this time, in milliseconds, as a second one may come to enlarge the picture.
const WAIT = 80;
// How many pixels wide an enlarged picture is drawn at most.
const WIDEST = 2560;
// A finger held still this long holds down the right button.
const HOLD = 500;

/**
 * Whether Alt is held only to write another sign, as for @ on many keyboards: AltGr, which Windows takes
 * for Ctrl and Alt, and Option on a Mac.
 * @param {MouseEvent | KeyboardEvent} event
 */
function writesWithAlt(event) {
  if (event.getModifierState("AltGraph")) return true;
  const sign = event instanceof KeyboardEvent && event.key.length === 1 && !/[a-z0-9]/i.test(event.key);
  return sign && event.altKey && navigator.platform.startsWith("Mac");
}

export class Screen {
  /**
   * @param {HTMLCanvasElement} canvas
   * @param {import("./stars_web.js").App} app
   * @param {() => void} settle is called after the client had something to do
   */
  constructor(canvas, app, settle) {
    this.canvas = canvas;
    this.app = app;
    // What the client draws before it hears how large the page is.
    [canvas.width, canvas.height] = [1024, 768];
    this.context = canvas.getContext("2d", { alpha: false });
    /** @type {Map<string, string>} */
    this.cursors = new Map();
    /** How many pixels wide the canvas is on the page while it is not enlarged. */
    this.width = 0;
    this.listen();
    new ResizeObserver(([entry]) => this.resize(entry)).observe(canvas, { box: "content-box" });
    setInterval(() => app.tick(performance.now()), TICK);
    const frame = () => {
      requestAnimationFrame(frame);
      settle();
      this.show();
    };
    requestAnimationFrame(frame);
    canvas.focus();
  }

  /** @param {ResizeObserverEntry} entry */
  resize(entry) {
    const pixels = entry.devicePixelContentBoxSize?.[0].inlineSize;
    this.width = Math.round(pixels ?? entry.contentRect.width * devicePixelRatio);
    this.zoom.reset();
    this.sharpen();
  }

  /** Draws as many pixels as the page shows of the canvas. */
  sharpen() {
    const width = Math.max(this.width, Math.min(WIDEST, Math.round(this.width * this.zoom.times)));
    if (width === 0 || width === this.canvas.width) return;
    this.canvas.width = width;
    this.canvas.height = Math.round((width * 3) / 4);
    this.app.resize(width);
    this.cursors.clear();
    this.show();
  }

  show() {
    const changed = this.app.draw();
    if (changed) {
      const { top, pixels } = changed;
      this.context.putImageData(new ImageData(pixels, this.canvas.width), 0, top);
      changed.free();
      this.keyboard.settle();
    }
    this.canvas.style.cursor = this.cursor(this.app.pointer());
  }

  /** @param {string | undefined} name */
  cursor(name) {
    if (!name) return "default";
    const known = this.cursors.get(name);
    if (known) return known;
    const cursor = this.app.cursor(name);
    // A pointer the original leaves to Windows has no picture: the beam over a text, the hourglass.
    let style = ["text", "wait"].includes(name) ? name : "default";
    if (cursor) {
      const { width, height, pixels, hot_x, hot_y } = cursor;
      const scale = this.canvas.clientWidth / 1024;
      const drawn = new OffscreenCanvas(width, height);
      drawn.getContext("2d").putImageData(new ImageData(new Uint8ClampedArray(pixels), width), 0, 0);
      const picture = document.createElement("canvas");
      // Browsers refuse pointers larger than 128 pixels.
      picture.width = Math.min(128, Math.round(width * scale));
      picture.height = Math.min(128, Math.round(height * scale));
      const context = picture.getContext("2d");
      context.imageSmoothingEnabled = false;
      context.drawImage(drawn, 0, 0, picture.width, picture.height);
      const hot = [hot_x, hot_y].map((n) => Math.round((n * picture.width) / width));
      style = `url(${picture.toDataURL()}) ${hot.join(" ")}, default`;
      cursor.free();
    }
    this.cursors.set(name, style);
    return style;
  }

  listen() {
    const { canvas, app } = this;
    const modifiers = (/** @type {MouseEvent | KeyboardEvent} */ event) => {
      const writes = writesWithAlt(event);
      app.modifiers(event.shiftKey, !writes && (event.ctrlKey || event.metaKey), !writes && event.altKey);
    };
    const move = (/** @type {PointerEvent} */ event) => {
      const area = canvas.getBoundingClientRect();
      const scale = canvas.width / area.width;
      modifiers(event);
      app.moved((event.clientX - area.left) * scale, (event.clientY - area.top) * scale, event.timeStamp);
    };
    /** The last press, to tell a double click from two. */
    let last = { time: -Infinity, x: 0, y: 0, count: 0 };
    /** A finger that may still turn out to hold down the right button. */
    let hold = 0;
    let button = 0;
    let pressed = false;
    /** A finger that came down and did not press yet. @type {PointerEvent | null} */
    let coming = null;
    let wait = 0;
    /** Alt is down and nothing else was done since: letting it go is a key of its own then. */
    let alone = false;
    const press = (/** @type {PointerEvent} */ event, /** @type {number} */ which) => {
      const near = event.pointerType === "touch" ? NEAR_FINGER : NEAR;
      const again =
        Math.hypot(event.clientX - last.x, event.clientY - last.y) < near &&
        event.timeStamp - last.time < DOUBLE &&
        which === button;
      last = { time: event.timeStamp, x: event.clientX, y: event.clientY, count: again ? last.count + 1 : 1 };
      button = which;
      pressed = true;
      app.pressed(which, last.count, event.timeStamp);
    };
    const release = (/** @type {number} */ which, /** @type {number} */ now) => {
      if (pressed) app.released(which, now);
      pressed = false;
    };
    /** The finger presses where it came down. */
    const land = () => {
      clearTimeout(wait);
      if (!coming) return;
      const event = coming;
      coming = null;
      move(event);
      press(event, 0);
    };
    /** Whatever the finger was about to do, it does not. */
    const forget = () => {
      clearTimeout(wait);
      clearTimeout(hold);
      coming = null;
      release(button, performance.now());
    };
    this.zoom = new Zoom(canvas, { begin: forget, end: () => this.sharpen() });
    const field = /** @type {HTMLInputElement} */ (document.getElementById("typing"));
    this.keyboard = new Keyboard(field, canvas, app);
    canvas.addEventListener("pointerdown", (event) => {
      if (!event.isPrimary || event.button > 2) return;
      event.preventDefault();
      alone = false;
      canvas.setPointerCapture(event.pointerId);
      if (event.pointerType === "touch") {
        coming = event;
        wait = setTimeout(land, WAIT);
        hold = setTimeout(() => {
          release(button, event.timeStamp + HOLD);
          press(event, 2);
        }, HOLD);
        return;
      }
      canvas.focus();
      move(event);
      press(event, event.button);
    });
    canvas.addEventListener("pointermove", (event) => {
      if (!event.isPrimary || this.zoom.active) return;
      if (event.pointerType === "touch") {
        const from = coming ? { x: coming.clientX, y: coming.clientY } : last;
        const far = Math.hypot(event.clientX - from.x, event.clientY - from.y) >= STILL_FINGER;
        if (far) {
          clearTimeout(hold);
          land();
        } else if (coming) {
          return;
        }
      }
      move(event);
    });
    canvas.addEventListener("pointerup", (event) => {
      if (!event.isPrimary || event.button > 2) return;
      if (event.pointerType !== "touch") {
        release(Math.max(0, event.button), event.timeStamp);
        return;
      }
      clearTimeout(hold);
      land();
      if (!pressed) return;
      release(button, event.timeStamp);
      // The keyboard opens only while the finger's own event is handled, so the screen is drawn at once.
      this.show();
      this.keyboard.tapped(event.clientX, event.clientY);
    });
    canvas.addEventListener("pointercancel", (event) => {
      if (event.isPrimary) forget();
    });
    canvas.addEventListener("contextmenu", (event) => event.preventDefault());
    // Some browsers paste what is selected elsewhere when the middle button is let go.
    canvas.addEventListener("auxclick", (event) => event.preventDefault());
    canvas.addEventListener(
      "wheel",
      (event) => {
        event.preventDefault();
        app.wheel(-Math.sign(event.deltaY), event.timeStamp);
      },
      { passive: false },
    );
    canvas.addEventListener("keydown", (event) => {
      modifiers(event);
      alone = event.key === "Alt";
      if (alone || (!this.isForBrowser(event) && app.key(event.key, event.timeStamp))) event.preventDefault();
    });
    canvas.addEventListener("keyup", (event) => {
      modifiers(event);
      if (alone && event.key === "Alt") app.key(event.key, event.timeStamp);
      alone = false;
    });
    canvas.addEventListener("blur", () => {
      alone = false;
    });
    document.addEventListener("paste", (event) => {
      if (document.activeElement !== canvas) return;
      app.paste(event.clipboardData?.getData("text") ?? "", event.timeStamp);
    });
  }

  /**
   * Keys that stay the browser's: full screen, reloading and pasting.
   * @param {KeyboardEvent} event
   */
  isForBrowser(event) {
    const command = event.ctrlKey || event.metaKey;
    return event.key === "F11" || (command && ["r", "v"].includes(event.key.toLowerCase()));
  }
}
