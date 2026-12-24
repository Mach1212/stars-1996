// What the client wants and only the page can do.

/**
 * @param {{ wish: string, text?: string, name?: string, kind?: string, bytes?: Uint8Array }} wish
 * @param {import("./online.js").Online} online
 * @param {(text: string) => void} paste
 */
export function grant(wish, online, paste) {
  switch (wish.wish) {
    case "download":
      return download(wish.name, wish.kind, wish.bytes);
    case "sign_in":
      return online.signIn();
    case "sign_out":
      return online.signOut();
    case "manage_account":
      return online.manageAccount();
    case "visit":
      return void open(wish.text, "_blank", "noopener");
    case "copy":
      return copy(wish.text);
    case "copy_link":
      return copy(new URL(wish.text, location.origin).href);
    case "paste":
      return void navigator.clipboard.readText().then(paste, () => {
        alert("Your browser does not let the game read the clipboard. Press Ctrl+V instead.");
      });
    default:
      console.warn("The page cannot do this:", wish);
  }
}

/** @param {string} text */
function copy(text) {
  navigator.clipboard.writeText(text).catch(() => {
    // Without the right to the clipboard, the player can still copy it by hand.
    prompt("Copy this:", text);
  });
}

/** @param {string} name @param {string} kind @param {Uint8Array} bytes */
function download(name, kind, bytes) {
  const url = URL.createObjectURL(new Blob([bytes], { type: kind }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
