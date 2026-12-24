// Accounts and the connection to the multiplayer server.

// Where the link is kept while someone signs in.
const LINK = "link";
const PATIENCE = 20_000;
const LONGEST_PAUSE = 30_000;
// The client numbers what it asks from 1, extensions from here.
const FIRST_OF_EXTENSIONS = 1_000_000_000;

/** @param {string} src @param {string} [key] */
function loadScript(src, key) {
  return new Promise((resolve, reject) => {
    const script = document.createElement("script");
    script.src = src;
    // Without this they run in any order, and Clerk needs its interface first.
    script.async = false;
    script.crossOrigin = "anonymous";
    if (key) script.dataset.clerkPublishableKey = key;
    script.onload = resolve;
    script.onerror = () => reject(new Error(`could not load ${src}`));
    document.head.append(script);
  });
}

// Clerk's windows in the gray and square of the game's own, under its own name.
const LOOK = {
  appearance: {
    variables: {
      fontFamily: "Arial, Helvetica, sans-serif",
      borderRadius: "0",
      colorBackground: "#c0c0c0",
      colorForeground: "#000",
      colorMutedForeground: "#303030",
      colorInput: "#fff",
      colorPrimary: "#000080",
    },
  },
  localization: {
    signIn: { start: { title: "Sign in to Stars!", titleCombined: "Sign in to Stars!" } },
    signUp: { start: { title: "Create your account", titleCombined: "Create your account" } },
  },
};

/** @param {{ key: string, host: string }} config */
async function loadClerk({ key, host }) {
  const scripts = Promise.all([
    loadScript(`https://${host}/npm/@clerk/ui@1/dist/ui.browser.js`),
    loadScript(`https://${host}/npm/@clerk/clerk-js@6/dist/clerk.browser.js`, key),
  ]);
  const late = new Promise((_, reject) =>
    setTimeout(() => reject(new Error("Clerk took too long to load")), PATIENCE),
  );
  await Promise.race([scripts, late]);
  await Promise.race([window.Clerk.load({ ...LOOK, ui: { ClerkUI: window.__internal_ClerkUICtor } }), late]);
  return window.Clerk;
}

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
      this.clerk = await loadClerk(this.config.clerk);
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
