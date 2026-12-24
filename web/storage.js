// The player's files and settings, kept in the browser between visits.

const NAME = "stars";
const FILES = "files";
const SETTINGS = "settings";

/** @template T @param {IDBRequest<T>} request @returns {Promise<T>} */
function done(request) {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

export class Storage {
  /** @param {IDBDatabase | null} database */
  constructor(database) {
    this.database = database;
  }

  /** Without a place to keep them, which some browsers' private windows lack, files last for the visit. */
  static async open() {
    try {
      const request = indexedDB.open(NAME, 1);
      request.onupgradeneeded = () => {
        request.result.createObjectStore(FILES);
        request.result.createObjectStore(SETTINGS);
      };
      const database = await done(request);
      navigator.storage?.persist?.();
      return new Storage(database);
    } catch (error) {
      console.warn("Files cannot be kept in this browser:", error);
      return new Storage(null);
    }
  }

  /** Hands the client everything that was kept. @param {import("./stars_web.js").App} app */
  async load(app) {
    if (!this.database) return;
    const transaction = this.database.transaction([FILES, SETTINGS]);
    const [names, contents, settings] = await Promise.all([
      done(transaction.objectStore(FILES).getAllKeys()),
      done(transaction.objectStore(FILES).getAll()),
      done(transaction.objectStore(SETTINGS).get("all")),
    ]);
    names.forEach((name, i) => app.put_file(String(name), contents[i]));
    if (settings) app.put_settings(settings);
  }

  /** Keeps what the client changed since the last time. @param {import("./stars_web.js").App} app */
  save(app) {
    const files = app.changed_files();
    const settings = app.changed_settings();
    if (!this.database || (files.length === 0 && settings === undefined)) return;
    const transaction = this.database.transaction([FILES, SETTINGS], "readwrite");
    for (const { name, bytes } of files) {
      const store = transaction.objectStore(FILES);
      if (bytes) store.put(bytes, name);
      else store.delete(name);
    }
    if (settings !== undefined) transaction.objectStore(SETTINGS).put(settings, "all");
    transaction.onerror = () => console.error("Files were not kept:", transaction.error);
  }
}
