// Accounts and the connection to the multiplayer server.

import { loadClerk } from "./clerk.js";

/** The address of the game without a link. */
export const GAME = "/play";
// Where the link is kept while someone signs in.
const LINK = "link";
const LONGEST_PAUSE = 30_000;
// The client numbers what it asks from 1, extensions from here.
const FIRST_OF_EXTENSIONS = 1_000_000_000;

export class Online {
  /**
   * @param {import("./stars_web.js").App} app
   * @param {{ clerk: { key: string, host: string } | null }} config
   */
  constructor(app, config) {
    this.app = app;
    this.config = config;
    this.clerk = null;
    /** @type {WebSocket | null} */
    this.socket = null;
    this.failures = 0;
    this.person = null;
    /** The path of the link the player came by, until they are signed in. @type {string | null} */
    this.link = null;
    /** @type {((news: object) => void)[]} */
    this.listeners = [];
    this.last = FIRST_OF_EXTENSIONS;
    /** @type {Map<number, { resolve: Function, reject: Function }>} */
    this.asked = new Map();
  }

  /** Loads Clerk, and connects whoever is signed in. */
  async start() {
    if (!this.config.clerk) return;
    this.app.set_line("signed_out");
    try {
      this.clerk = await loadClerk(this.config.clerk, GAME);
    } catch (error) {
      console.error(error);
      this.app.set_line("none");
      return;
    }
    this.clerk.addListener(({ user }) => {
      // Nothing is known yet while it is undefined.
      if (user === undefined || user?.id === this.person) return;
      this.person = user?.id ?? null;
      this.connect();
    });
  }

  /** Signing in with Google or another service loads the page anew, without the link. */
  static keptLink() {
    const link = sessionStorage.getItem(LINK);
    sessionStorage.removeItem(LINK);
    return link;
  }

  signIn() {
    if (this.link) sessionStorage.setItem(LINK, this.link);
    this.clerk?.openSignIn();
  }

  signOut() {
    this.clerk?.signOut();
  }

  manageAccount() {
    this.clerk?.openUserProfile();
  }

  async connect() {
    this.socket?.close();
    this.socket = null;
    if (!this.person) {
      this.app.set_line("signed_out");
      return;
    }
    this.app.set_line("connecting");
    const person = this.person;
    const token = await this.clerk.session?.getToken().catch(() => null);
    if (person !== this.person) return;
    if (!token) {
      this.again();
      return;
    }
    const socket = new WebSocket(new URL("/online", location.href));
    this.socket = socket;
    socket.onopen = () => socket.send(JSON.stringify({ id: 0, ask: { sign_in: { token } } }));
    socket.onmessage = ({ data }) => {
      const message = JSON.parse(data);
      if (message.answer?.id === 0) {
        this.failures = 0;
        this.link = null;
        sessionStorage.removeItem(LINK);
        this.app.set_line("open");
      } else if (message.refused?.id === 0) {
        console.warn(message.refused.why);
        socket.close();
      } else if (this.asked.has((message.answer ?? message.refused)?.id)) {
        this.settle(message);
      } else {
        this.app.hear(data);
        if (message.news) this.listeners.forEach((tell) => tell(message.news));
      }
    };
    socket.onclose = () => {
      if (this.socket !== socket) return;
      this.socket = null;
      this.app.set_line("connecting");
      this.asked.forEach(({ reject }) => reject(new Error("The connection is gone.")));
      this.asked.clear();
      this.again();
    };
  }

  /** Tries to connect once more, after a longer pause each time. */
  again() {
    const pause = Math.min(LONGEST_PAUSE, 1000 * 2 ** this.failures);
    this.failures += 1;
    setTimeout(() => {
      if (!this.socket) this.connect();
    }, pause * (0.5 + Math.random() / 2));
  }

  /**
   * Asks something for an extension.
   * @param {object | string} ask
   */
  ask(ask) {
    if (this.socket?.readyState !== WebSocket.OPEN) {
      return Promise.reject(new Error("There is no connection."));
    }
    const id = ++this.last;
    this.socket.send(JSON.stringify({ id, ask }));
    return new Promise((resolve, reject) => this.asked.set(id, { resolve, reject }));
  }

  settle({ answer, refused }) {
    const { id } = answer ?? refused;
    const { resolve, reject } = this.asked.get(id);
    this.asked.delete(id);
    if (answer) resolve(answer.answer);
    else reject(new Error(refused.why));
  }

  /** Sends what the client wants to ask. */
  send() {
    if (this.socket?.readyState !== WebSocket.OPEN) return;
    for (const letter of this.app.letters()) this.socket.send(letter);
  }
}
