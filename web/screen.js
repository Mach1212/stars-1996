// The canvas: shows what the client draws, and hands it the mouse and the keyboard.

const TICK = 50;
// Two presses this soon after one another, in milliseconds, and this near, in pixels, are a double click.
const DOUBLE = 450;
const NEAR = 6;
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
    const width = Math.round(pixels ?? entry.contentRect.width * devicePixelRatio);
    if (width === 0 || width === this.canvas.width) return;
    this.canvas.width = width;
    this.canvas.height = Math.round((width * 3) / 4);
    this.app.resize(width);
    this.cursors.clear();
  }

  show() {
    const changed = this.app.draw();
    if (changed) {
      const { top, pixels } = changed;
      this.context.putImageData(new ImageData(pixels, this.canvas.width), 0, top);
      changed.free();
    }
    this.canvas.style.cursor = this.cursor(this.app.pointer());
  }

  /** @param {string | undefined} name */
  cursor(name) {
    if (!name) return "default";
    const known = this.cursors.get(name);
    if (known) return known;
    const cursor = this.app.cursor(name);
    // A pointer the original leaves to Windows has no picture: the beam over a text is one.
    let style = name === "text" ? "text" : "default";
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
    /** Alt is down and nothing else was done since: letting it go is a key of its own then. */
    let alone = false;
    const press = (/** @type {PointerEvent} */ event, /** @type {number} */ which) => {
      const near = Math.hypot(event.clientX - last.x, event.clientY - last.y) < NEAR;
      const again = near && event.timeStamp - last.time < DOUBLE && which === button;
      last = { time: event.timeStamp, x: event.clientX, y: event.clientY, count: again ? last.count + 1 : 1 };
      button = which;
      app.pressed(which, last.count, event.timeStamp);
    };
    canvas.addEventListener("pointerdown", (event) => {
      if (!event.isPrimary || event.button > 2) return;
      event.preventDefault();
      alone = false;
      canvas.focus();
      canvas.setPointerCapture(event.pointerId);
      move(event);
      if (event.pointerType === "touch") {
        hold = setTimeout(() => {
          app.released(button, event.timeStamp + HOLD);
          press(event, 2);
        }, HOLD);
      }
      press(event, event.button);
    });
    canvas.addEventListener("pointermove", (event) => {
      if (!event.isPrimary) return;
      if (Math.hypot(event.clientX - last.x, event.clientY - last.y) >= NEAR) clearTimeout(hold);
      move(event);
    });
    const release = (/** @type {PointerEvent} */ event) => {
      if (!event.isPrimary || event.button > 2) return;
      clearTimeout(hold);
      app.released(event.pointerType === "touch" ? button : Math.max(0, event.button), event.timeStamp);
    };
    canvas.addEventListener("pointerup", release);
    canvas.addEventListener("pointercancel", release);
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
   * Keys that stay the browser's: full screen, the developer's tools, reloading and pasting.
   * @param {KeyboardEvent} event
   */
  isForBrowser(event) {
    const command = event.ctrlKey || event.metaKey;
    const own = ["F11", "F12"].includes(event.key);
    return own || (command && ["r", "v"].includes(event.key.toLowerCase()));
  }
}
