/*
 * The system's own notifications, chosen on each device, since the permission
 * is given to a device and not to an account.
 *
 * In a browser, said outside the page while a Melyxar tab is open in the
 * background; nothing reaches a closed tab, by decision. In the Android
 * application, said by the application itself, which asks the server on its
 * own while it is closed: the page only tells it what it chose, that
 * something arrived while hidden, and what was shown or read here.
 */

import { safeRead, safeWrite } from "../i18n";

const CHOSEN = "melyxar.notifications.system";

interface AppNotes {
  /** Whether the phone says them, wanted and allowed. */
  on(): boolean;
  /** An account is in. */
  start(): void;
  /** This and the first start are answered by `melyxarNotesChosen`, once the
   *  phone was asked. */
  choose(wanted: boolean): void;
  arrived(): void;
  seen(newest: string): void;
  /** Identifiers one after the other, or null for every one. */
  read(ids: string | null): void;
}

declare global {
  interface Window {
    MelyxarNotes?: AppNotes;
    melyxarNotesChosen?: (on: boolean) => void;
  }
}

/** The application's notifications; nothing in a browser, nor in an
 *  application older than this page. */
function appNotes(): AppNotes | null {
  return typeof window !== "undefined" ? (window.MelyxarNotes ?? null) : null;
}

/** Whether it is the application that says them. */
export function theAppSays(): boolean {
  return appNotes() !== null;
}

/** Whether this device can say anything outside the page at all. */
export function systemCanSay(): boolean {
  return theAppSays() || browserCanSay();
}

function browserCanSay(): boolean {
  return typeof window !== "undefined" && "Notification" in window;
}

/** Whether this device chose them, and lets them through. */
export function systemSays(): boolean {
  const app = appNotes();
  if (app) {
    return app.on();
  }
  return browserCanSay() && safeRead(CHOSEN) === "yes" && Notification.permission === "granted";
}

/** Whether the browser refused them for good, which only its own settings
 *  can undo. */
export function systemRefused(): boolean {
  return !theAppSays() && browserCanSay() && Notification.permission === "denied";
}

/** Chooses them on this device, asking its permission first. Answers whether
 *  they are on. */
export async function chooseSystem(wanted: boolean): Promise<boolean> {
  const app = appNotes();
  if (app) {
    return new Promise((done) => {
      window.melyxarNotesChosen = (on) => {
        window.melyxarNotesChosen = undefined;
        done(on);
      };
      app.choose(wanted);
    });
  }
  if (!wanted || !browserCanSay()) {
    safeWrite(CHOSEN, "no");
    return false;
  }
  const permission =
    Notification.permission === "default" ? await Notification.requestPermission() : Notification.permission;
  safeWrite(CHOSEN, permission === "granted" ? "yes" : "no");
  return permission === "granted";
}

/** An account is in: the application says its notifications from now on,
 *  asking the phone's permission the first time, whose answer is `told`. */
export function systemStarts(told: (on: boolean) => void) {
  const app = appNotes();
  if (app) {
    window.melyxarNotesChosen = told;
    app.start();
  }
}

/** The page on the screen has shown every notification up to this one. */
export function shownOnThePage(newest: string | undefined) {
  if (newest && document.visibilityState === "visible") {
    appNotes()?.seen(newest);
  }
}

/** Read here or on another device: these, or every one. */
export function readForTheSystem(ids?: string[]) {
  appNotes()?.read(ids ? ids.join(",") : null);
}

/** Has the application say what just arrived; false in a browser. */
export function theAppSaysIt(): boolean {
  const app = appNotes();
  app?.arrived();
  return app !== null;
}

/** Says a notification outside the page; pressing it brings the page back. */
export function sayToTheSystem(title: string, detail: string | null, icon: string | null, onOpen: () => void) {
  const said = new Notification(title, { body: detail ?? undefined, icon: icon ?? undefined });
  said.onclick = () => {
    window.focus();
    onOpen();
    said.close();
  };
}
