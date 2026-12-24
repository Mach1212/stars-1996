// The canvas: shows what the client draws, and hands it the mouse and the keyboard.

const TICK = 50;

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
    let style = "default";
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
    const move = (/** @type {PointerEvent} */ event) => {
      const area = canvas.getBoundingClientRect();
      const scale = canvas.width / area.width;
      app.modifiers(event.shiftKey, event.ctrlKey || event.metaKey, event.altKey);
      app.moved((event.clientX - area.left) * scale, (event.clientY - area.top) * scale, event.timeStamp);
    };
    canvas.addEventListener("pointermove", move);
    canvas.addEventListener("mousedown", (event) => {
      event.preventDefault();
      canvas.focus();
      if (event.button !== 1) app.pressed(event.button, event.detail, event.timeStamp);
    });
    canvas.addEventListener("pointerdown", (event) => {
      canvas.setPointerCapture(event.pointerId);
      move(event);
    });
    canvas.addEventListener("mouseup", (event) => {
      if (event.button !== 1) app.released(event.button, event.timeStamp);
    });
    canvas.addEventListener("contextmenu", (event) => event.preventDefault());
    canvas.addEventListener(
      "wheel",
      (event) => {
        event.preventDefault();
        app.wheel(-Math.sign(event.deltaY), event.timeStamp);
      },
      { passive: false },
    );
    canvas.addEventListener("keydown", (event) => {
      app.modifiers(event.shiftKey, event.ctrlKey || event.metaKey, event.altKey);
      if (!this.isForBrowser(event) && app.key(event.key, event.timeStamp)) event.preventDefault();
    });
    canvas.addEventListener("keyup", (event) => {
      app.modifiers(event.shiftKey, event.ctrlKey || event.metaKey, event.altKey);
    });
  }

  /**
   * Keys that stay the browser's: full screen, the developer's tools, and reloading with Ctrl.
   * @param {KeyboardEvent} event
   */
  isForBrowser(event) {
    const command = event.ctrlKey || event.metaKey;
    return event.key === "F11" || event.key === "F12" || (command && event.key.toLowerCase() === "r");
  }
}
