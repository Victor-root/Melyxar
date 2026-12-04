import { describe, expect, it } from "vitest";
import { TRY_THE_DECODER_AGAIN_AFTER_MS, mayOpenAgainAfterDecodeError } from "./decode-retry";

describe("opening a film again after a decoding error", () => {
  it("is done the first time", () => {
    expect(mayOpenAgainAfterDecodeError(null, 1_000)).toBe(true);
  });

  it("is not done again right after, which would loop on a film that cannot be decoded", () => {
    expect(mayOpenAgainAfterDecodeError(1_000, 1_000 + 5_000)).toBe(false);
    expect(mayOpenAgainAfterDecodeError(1_000, 1_000 + TRY_THE_DECODER_AGAIN_AFTER_MS - 1)).toBe(false);
  });

  it("is done again for a decoder lost a second time, after another long pause", () => {
    expect(mayOpenAgainAfterDecodeError(1_000, 1_000 + TRY_THE_DECODER_AGAIN_AFTER_MS)).toBe(true);
    expect(mayOpenAgainAfterDecodeError(1_000, 1_000 + 20 * 60_000)).toBe(true);
  });
});
