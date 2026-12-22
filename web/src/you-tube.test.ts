import { describe, expect, it } from "vitest";
import { BUFFERING, PAUSED, PLAYING, heardIn, youTubeAddress } from "./you-tube";

describe("youTubeAddress", () => {
  it("asks for the player without its controls, driven by this page", () => {
    const address = new URL(youTubeAddress("abc 1", "https://media.example"));
    expect(address.origin).toBe("https://www.youtube-nocookie.com");
    expect(address.pathname).toBe("/embed/abc%201");
    expect(address.searchParams.get("controls")).toBe("0");
    expect(address.searchParams.get("enablejsapi")).toBe("1");
    expect(address.searchParams.get("autoplay")).toBe("1");
    expect(address.searchParams.get("origin")).toBe("https://media.example");
  });
});

describe("heardIn", () => {
  const said = (event: string, info: unknown) => JSON.stringify({ event, info, id: 1, channel: "widget" });

  it("reads where the player stands and its sound, volume as a share", () => {
    expect(heardIn(said("infoDelivery", { playerState: PLAYING, volume: 40, muted: false, currentTime: 3 }))).toEqual({
      state: PLAYING,
      volume: 0.4,
      muted: false,
    });
    expect(heardIn(said("initialDelivery", { playerState: BUFFERING }))).toEqual({ state: BUFFERING });
    expect(heardIn(said("onStateChange", PAUSED))).toEqual({ state: PAUSED });
  });

  it("keeps only what the message says, and a volume within bounds", () => {
    expect(heardIn(said("infoDelivery", { currentTime: 5 }))).toEqual({});
    expect(heardIn(said("infoDelivery", { volume: 140 }))).toEqual({ volume: 1 });
  });

  it("ignores what is not one of the player's messages", () => {
    expect(heardIn(said("onReady", null))).toBeNull();
    expect(heardIn(said("infoDelivery", null))).toBeNull();
    expect(heardIn("not json")).toBeNull();
    expect(heardIn(JSON.stringify(7))).toBeNull();
    expect(heardIn({ event: "infoDelivery" })).toBeNull();
  });
});
