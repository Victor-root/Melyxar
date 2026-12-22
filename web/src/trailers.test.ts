import { describe, expect, it } from "vitest";
import { hostedOf } from "./trailers";

describe("hostedOf", () => {
  it("gives the YouTube video for the links the server writes, and the short ones", () => {
    expect(hostedOf("https://www.youtube.com/watch?v=abc123XYZ_-")).toEqual({ youTube: "abc123XYZ_-" });
    expect(hostedOf("https://youtu.be/abc123")).toEqual({ youTube: "abc123" });
    expect(hostedOf("https://m.youtube.com/watch?v=abc123&t=4")).toEqual({ youTube: "abc123" });
  });

  it("gives Vimeo's own player for a Vimeo video", () => {
    expect(hostedOf("https://vimeo.com/12345")).toEqual({ embed: "https://player.vimeo.com/video/12345?autoplay=1" });
  });

  it("gives nothing for another page, another site, or no link at all", () => {
    expect(hostedOf("https://www.youtube.com/channel/abc")).toBeNull();
    expect(hostedOf("https://www.youtube.com/watch")).toBeNull();
    expect(hostedOf("https://vimeo.com/channels/staff")).toBeNull();
    expect(hostedOf("https://example.com/trailer")).toBeNull();
    expect(hostedOf("not a link")).toBeNull();
  });
});
