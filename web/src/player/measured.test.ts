import { describe, expect, it } from "vitest";
import { measuredAt } from "./measured";

const at = (time: string) => new Date(`2026-12-05T${time}Z`);

describe("measuredAt", () => {
  it("says now for a film that plays, whatever it said before", () => {
    const first = measuredAt(null, 120, false, at("10:00:00"));
    expect(first).toEqual({ seconds: 120, at: "2026-12-05T10:00:00.000Z" });
    expect(measuredAt(first, 130, false, at("10:00:10"))).toEqual({ seconds: 130, at: "2026-12-05T10:00:10.000Z" });
  });

  it("says the instant it stopped, again and again, for a film left paused", () => {
    const stopped = measuredAt({ seconds: 130, at: "2026-12-05T10:00:10.000Z" }, 131, true, at("10:00:11"));
    expect(stopped.at).toBe("2026-12-05T10:00:11.000Z");
    const later = measuredAt(stopped, 131, true, at("10:45:00"));
    expect(later).toBe(stopped);
    expect(measuredAt(later, 131, true, at("23:00:00")).at).toBe("2026-12-05T10:00:11.000Z");
  });

  it("says now again once the viewer moves a paused film, or plays it", () => {
    const stopped = { seconds: 131, at: "2026-12-05T10:00:11.000Z" };
    expect(measuredAt(stopped, 500, true, at("11:00:00")).at).toBe("2026-12-05T11:00:00.000Z");
    expect(measuredAt(stopped, 131, false, at("11:00:00")).at).toBe("2026-12-05T11:00:00.000Z");
  });
});
