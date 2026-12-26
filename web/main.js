import start, { App } from "./stars_web.js";
import { run } from "./extensions.js";
import { GAME, Online } from "./online.js";
import { Screen } from "./screen.js";
import { Storage } from "./storage.js";
import { grant } from "./wishes.js";

const notice = document.getElementById("notice");

/** @param {string} path */
async function load(path) {
  const response = await fetch(path);
  if (!response.ok) throw new Error(`${path}: ${response.status}`);
  return response;
}

try {
  const [pack, config, , storage] = await Promise.all([
    load("/pack").then((response) => response.arrayBuffer()),
    load("/config.json").then((response) => response.json()),
    start(),
    Storage.open(),
  ]);
  const app = new App(new Uint8Array(pack));
  await storage.load(app);
  const online = new Online(app, config);
  app.set_discord(config.discord ?? undefined);
  const canvas = /** @type {HTMLCanvasElement} */ (document.getElementById("screen"));
  const paste = (/** @type {string} */ text) => app.paste(text, performance.now());
  new Screen(canvas, app, () => {
    for (const wish of app.wishes()) grant(wish, online, paste);
    online.send();
    storage.save(app);
  });
  const path = Online.keptLink() ?? location.pathname;
  const link = path.match(/^\/(join|play)\/([a-z0-9]+)$/);
  if (link) {
    online.link = path;
    history.replaceState(null, "", GAME);
    app.follow(link[1], link[2]);
  }
  notice.textContent = "";
  online.start();
  run(config.extensions, app, online);
} catch (error) {
  console.error(error);
  notice.textContent = "Stars! could not start. Reload the page to try again.";
}
