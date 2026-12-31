import { afterEach, describe, expect, it, vi } from "vitest";
import { chooseSystem, readForTheSystem, shownOnThePage, systemCanSay, systemSays, theAppSaysIt } from "./system";

function anApp(on: boolean) {
  return {
    on: vi.fn(() => on),
    start: vi.fn(),
    choose: vi.fn(),
    arrived: vi.fn(),
    seen: vi.fn(),
    read: vi.fn(),
  };
}

afterEach(() => vi.unstubAllGlobals());

describe("the notifications of the application", () => {
  it("are the application's to say, and answered once the phone was asked", async () => {
    const app = anApp(true);
    vi.stubGlobal("window", { MelyxarNotes: app });
    expect(systemCanSay()).toBe(true);
    expect(systemSays()).toBe(true);
    expect(theAppSaysIt()).toBe(true);
    expect(app.arrived).toHaveBeenCalledOnce();
    const chosen = chooseSystem(true);
    expect(app.choose).toHaveBeenCalledWith(true);
    window.melyxarNotesChosen?.(false);
    expect(await chosen).toBe(false);
    readForTheSystem(["a", "b"]);
    readForTheSystem();
    expect(app.read.mock.calls).toEqual([["a,b"], [null]]);
  });

  it("are not told of what a hidden page did not show", () => {
    const app = anApp(true);
    vi.stubGlobal("window", { MelyxarNotes: app });
    vi.stubGlobal("document", { visibilityState: "hidden" });
    shownOnThePage("a");
    expect(app.seen).not.toHaveBeenCalled();
    vi.stubGlobal("document", { visibilityState: "visible" });
    shownOnThePage("a");
    expect(app.seen).toHaveBeenCalledWith("a");
  });

  it("are nobody's in a browser that knows none", () => {
    vi.stubGlobal("window", {});
    expect(systemCanSay()).toBe(false);
    expect(theAppSaysIt()).toBe(false);
  });
});
