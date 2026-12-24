// Runs the scripts of the server's extensions. docs/extensions.md describes what they get.

/**
 * @param {{ id: string, name: string, script: string | null }[]} extensions
 * @param {import("./stars_web.js").App} app
 * @param {import("./online.js").Online} online
 */
export async function run(extensions, app, online) {
  for (const { id, script } of extensions) {
    if (!script) continue;
    const base = new URL(`/extensions/${id}/`, location.href);
    try {
      const { default: begin } = await import(new URL(script, base).href);
      await begin({
        base,
        ask: (ask) => online.ask(ask),
        onNews: (listener) => online.listeners.push(listener),
        /** Draws another picture in the place of a bitmap of the original. */
        async setPicture(bitmap, address) {
          const response = await fetch(new URL(address, base));
          const picture = await createImageBitmap(await response.blob());
          const { width, height } = picture;
          const context = new OffscreenCanvas(width, height).getContext("2d");
          context.drawImage(picture, 0, 0);
          app.set_picture(bitmap, width, height, context.getImageData(0, 0, width, height).data);
        },
      });
    } catch (error) {
      console.error(`The extension ${id} did not start:`, error);
    }
  }
}
