import { describe, expect, it } from "vitest";
import type { Release } from "./api";
import { releaseWords } from "./release-words";

const t = (key: string) => key;

function release(known: Partial<Release>): Release {
  return { country: "FR", stage: "out", streaming: [], on_demand: [], on_disc: false, ...known };
}

describe("the words for where a title is out", () => {
  it("names the service that shows it before any other way", () => {
    const everywhere = release({ streaming: ["Nimbus", "Harbour"], on_demand: ["Rentals"], on_disc: true });
    expect(releaseWords(everywhere, t)?.words).toBe("Nimbus");
  });

  it("says it is rented, then on disc, then only that it is out", () => {
    const said = (known: Partial<Release>) => releaseWords(release(known), t)?.words;
    expect(said({ on_demand: ["Rentals"], on_disc: true })).toBe("requests.release.on_demand");
    expect(said({ on_disc: true })).toBe("requests.release.on_disc");
    expect(said({})).toBe("requests.release.out");
  });

  it("says how far a title not out here has come", () => {
    expect(releaseWords(release({ stage: "cinemas" }), t)).toEqual({
      words: "requests.release.cinemas",
      stage: "cinemas",
    });
  });

  it("says nothing when nobody can tell, or before it is known", () => {
    expect(releaseWords(release({ stage: null }), t)).toBeNull();
    expect(releaseWords(undefined, t)).toBeNull();
    expect(releaseWords(null, t)).toBeNull();
  });
});
