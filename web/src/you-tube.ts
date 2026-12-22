/*
 * YouTube's embedded player, driven from this interface.
 *
 * Driven by the messages the player trades with the page holding it, which
 * is all YouTube's own script does underneath: loading that script would run
 * someone else's code inside Melyxar, beside the signed-in session, for
 * nothing the messages do not already do.
 */

import { useCallback, useEffect, useRef, useState } from "react";
import type { RefObject } from "react";

/** Where the player is served from, the only page its messages are taken from. */
export const PLAYER_ORIGIN = "https://www.youtube-nocookie.com";

/** The player's own address for a video, without its controls, telling it
 *  which page drives it. */
export function youTubeAddress(video: string, from: string): string {
  const asked = new URLSearchParams({
    autoplay: "1",
    controls: "0",
    enablejsapi: "1",
    rel: "0",
    iv_load_policy: "3",
    playsinline: "1",
    origin: from,
  });
  return `${PLAYER_ORIGIN}/embed/${encodeURIComponent(video)}?${asked}`;
}

/** Where the player stands, by YouTube's own numbers. */
export const UNSTARTED = -1;
export const PLAYING = 1;
export const PAUSED = 2;
export const BUFFERING = 3;

/** What the player says of itself, each part only once it has said it. */
export interface Heard {
  state?: number;
  /** Between nothing and one, as the rest of the interface counts it. */
  volume?: number;
  muted?: boolean;
}

/** What one message of the player says of it, or nothing for a message that
 *  is not one of its own. */
export function heardIn(message: unknown): Heard | null {
  if (typeof message !== "string") {
    return null;
  }
  let read: unknown;
  try {
    read = JSON.parse(message);
  } catch {
    return null;
  }
  if (typeof read !== "object" || read === null) {
    return null;
  }
  const { event, info } = read as { event?: unknown; info?: unknown };
  if (event === "onStateChange" && typeof info === "number") {
    return { state: info };
  }
  if ((event !== "infoDelivery" && event !== "initialDelivery") || typeof info !== "object" || info === null) {
    return null;
  }
  const said = info as { playerState?: unknown; volume?: unknown; muted?: unknown };
  const heard: Heard = {};
  if (typeof said.playerState === "number") {
    heard.state = said.playerState;
  }
  if (typeof said.volume === "number") {
    heard.volume = Math.min(1, Math.max(0, said.volume / 100));
  }
  if (typeof said.muted === "boolean") {
    heard.muted = said.muted;
  }
  return heard;
}

/** How often the page calls out to a player not answering yet, and for how
 *  long before it stops. */
const CALLED_EVERY_MS = 250;
const CALLED_FOR_MS = 15_000;

export interface YouTubePlayer {
  state: number;
  volume: number;
  muted: boolean;
  /** Whether it has answered once, and so hears what it is told. */
  answered: boolean;
  play: () => void;
  pause: () => void;
  setVolume: (volume: number) => void;
  setMuted: (muted: boolean) => void;
}

/** Follows and drives the player in this frame, from the moment its page has
 *  loaded. */
export function useYouTube(frame: RefObject<HTMLIFrameElement | null>): YouTubePlayer {
  const [state, setState] = useState(UNSTARTED);
  const [volume, setVolumeHeard] = useState(1);
  const [muted, setMutedHeard] = useState(false);
  const [answered, setAnswered] = useState(false);

  const tell = useCallback(
    (func: string, args: unknown[] = []) => {
      frame.current?.contentWindow?.postMessage(
        JSON.stringify({ event: "command", func, args, id: 1, channel: "widget" }),
        PLAYER_ORIGIN,
      );
    },
    [frame],
  );

  const heardOnce = useRef(false);
  useEffect(() => {
    const framed = frame.current;
    if (!framed) {
      return;
    }
    const hear = (event: MessageEvent) => {
      if (event.origin !== PLAYER_ORIGIN || event.source !== framed.contentWindow) {
        return;
      }
      const heard = heardIn(event.data);
      if (!heard) {
        return;
      }
      if (!heardOnce.current) {
        heardOnce.current = true;
        setAnswered(true);
      }
      if (heard.state !== undefined) {
        setState(heard.state);
      }
      if (heard.volume !== undefined) {
        setVolumeHeard(heard.volume);
      }
      if (heard.muted !== undefined) {
        setMutedHeard(heard.muted);
      }
    };
    /* The player only talks to a page that has said it listens, and only hears
       that once its own page is up: said again until it answers. */
    let calling = 0;
    let stopCalling = 0;
    const call = () => {
      window.clearInterval(calling);
      window.clearTimeout(stopCalling);
      const listen = () =>
        framed.contentWindow?.postMessage(JSON.stringify({ event: "listening", id: 1, channel: "widget" }), PLAYER_ORIGIN);
      listen();
      calling = window.setInterval(() => (heardOnce.current ? window.clearInterval(calling) : listen()), CALLED_EVERY_MS);
      stopCalling = window.setTimeout(() => window.clearInterval(calling), CALLED_FOR_MS);
    };
    window.addEventListener("message", hear);
    framed.addEventListener("load", call);
    return () => {
      window.removeEventListener("message", hear);
      framed.removeEventListener("load", call);
      window.clearInterval(calling);
      window.clearTimeout(stopCalling);
    };
  }, [frame]);

  const play = useCallback(() => tell("playVideo"), [tell]);
  const pause = useCallback(() => tell("pauseVideo"), [tell]);
  const setVolume = useCallback(
    (wanted: number) => {
      setVolumeHeard(wanted);
      tell("setVolume", [Math.round(wanted * 100)]);
    },
    [tell],
  );
  const setMuted = useCallback(
    (wanted: boolean) => {
      setMutedHeard(wanted);
      tell(wanted ? "mute" : "unMute");
    },
    [tell],
  );

  return { state, volume, muted, answered, play, pause, setVolume, setMuted };
}
