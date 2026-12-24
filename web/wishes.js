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
    case "beep":
      return beep();
    default:
      console.warn("The page cannot do this:", wish);
  }
}

/** @type {AudioContext | undefined} */
let speaker;

/**
 * The PC speaker's beep of Windows 3.1, as near as a browser gets. The game beeps only for something
 * the player did, so the context is made within that press or key, which is when a browser allows
 * sound; where it does not, the beep is left out without a word.
 */
function beep() {
  try {
    speaker ??= new AudioContext();
    if (speaker.state === "suspended") speaker.resume().catch(() => {});
    const at = speaker.currentTime;
    const tone = speaker.createOscillator();
    tone.type = "square";
    tone.frequency.value = 880;
    const volume = speaker.createGain();
    volume.gain.setValueAtTime(0.06, at);
    volume.gain.setValueAtTime(0.06, at + 0.11);
    volume.gain.linearRampToValueAtTime(0, at + 0.12);
    tone.connect(volume).connect(speaker.destination);
    tone.start(at);
    tone.stop(at + 0.12);
  } catch {
    // No sound here.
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
