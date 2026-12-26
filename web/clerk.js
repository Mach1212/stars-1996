// Clerk, which keeps the accounts.

const PATIENCE = 20_000;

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

/**
 * @param {{ key: string, host: string }} config
 * @param {string} page where people are again after signing in or out
 */
export async function loadClerk({ key, host }, page) {
  const scripts = Promise.all([
    loadScript(`https://${host}/npm/@clerk/ui@1/dist/ui.browser.js`),
    loadScript(`https://${host}/npm/@clerk/clerk-js@6/dist/clerk.browser.js`, key),
  ]);
  const late = new Promise((_, reject) =>
    setTimeout(() => reject(new Error("Clerk took too long to load")), PATIENCE),
  );
  await Promise.race([scripts, late]);
  const options = {
    ...LOOK,
    ui: { ClerkUI: window.__internal_ClerkUICtor },
    signInFallbackRedirectUrl: page,
    signUpFallbackRedirectUrl: page,
    afterSignOutUrl: page,
  };
  await Promise.race([window.Clerk.load(options), late]);
  return window.Clerk;
}
