/*
 * Where a trailer hosted elsewhere is played from, inside this interface.
 *
 * The sites a provider links trailers to offer a player of their own for
 * other pages to hold. YouTube's is held without its controls, under this
 * interface's own (you-tube.ts); any other is played whole, with everything
 * it draws. The server fetches nothing either way.
 */

/** A trailer on another site that plays here: a YouTube video, or the
 *  address of the player another site offers. */
export type Hosted = { youTube: string } | { embed: string };

/** How a link plays here, or nothing for a link to a site that offers no
 *  player this interface knows. */
export function hostedOf(link: string): Hosted | null {
  let address: URL;
  try {
    address = new URL(link);
  } catch {
    return null;
  }
  const host = address.hostname.replace(/^(www|m)\./, "");

  const youTube =
    host === "youtube.com" && address.pathname === "/watch"
      ? address.searchParams.get("v")
      : host === "youtu.be"
        ? address.pathname.slice(1)
        : null;
  if (youTube) {
    return { youTube };
  }

  const vimeo = host === "vimeo.com" ? address.pathname.slice(1) : null;
  if (vimeo && /^\d+$/.test(vimeo)) {
    return { embed: `https://player.vimeo.com/video/${vimeo}?autoplay=1` };
  }
  return null;
}
