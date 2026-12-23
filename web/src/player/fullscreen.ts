/*
 * Whether the player is filling the screen, and how it is asked to.
 *
 * On its own because two places need it and neither is the owner of the other:
 * the button in the controls, and a double click on the picture itself. Held
 * in one place so that both do exactly the same thing, and so that the state
 * comes from the browser rather than from whoever pressed last: a viewer who
 * leaves fullscreen with the escape key never told either of them.
 *
 * On a phone, a film opens filling the screen, and a filled screen is turned
 * on its side for a picture wider than tall. One filmed upright leaves the
 * screen the way the phone is held.
 *
 * For a moment after the screen is filled or left, the stage says it is
 * settling, and the picture is drawn a hair short of opaque (player.css). On
 * the maintainer's Windows laptop, Brave now and then kept showing the last
 * picture at its former size after leaving fullscreen, squashed for a second,
 * and for as long as the film stayed paused: the picture had been handed to
 * the graphics chip on its own, outside the page, and stayed there at the old
 * size until another came. A picture not quite opaque is never handed over,
 * so it is drawn with the page, at the size the page gives it. The page's own
 * sizes were right all along (the journal's "around a change to or from the
 * whole screen").
 */

import { useCallback, useEffect, useState } from "react";
import { COARSE, ON_A_PHONE } from "../media-query";
import { appPlayer } from "./app-player";
import type { Picture } from "./picture";

export interface Fullscreen {
  /** Whether the screen is filled right now. */
  filling: boolean;
  /** Fill the screen, or leave it when it is already filled. */
  toggle: () => void;
}

/** How long the picture stays drawn with the page after the screen is filled
 *  or left: longer than the second it was seen squashed for. */
const SETTLING_MS = 1500;

/** Whether a film opens filling the screen: on a phone, except in an
 *  application too old to be told which way to turn it. */
function opensFilled(): boolean {
  return (
    window.matchMedia(COARSE).matches &&
    window.matchMedia(ON_A_PHONE).matches &&
    (!appPlayer || appPlayer.turnScreen !== undefined)
  );
}

/** Turns the browser's filled screen on its side, or lets it follow the
 *  phone again. Refused by a screen that does not turn. */
function turnTheBrowser(sideways: boolean) {
  const screen = window.screen.orientation as ScreenOrientation & {
    lock?: (way: "landscape") => Promise<void>;
  };
  if (sideways) {
    screen?.lock?.("landscape").catch(() => {});
  } else {
    screen?.unlock?.();
  }
}

/**
 * What goes fullscreen is the picture and its controls together: an element
 * sent on its own leaves every control behind on a page nobody can see.
 *
 * `expectedWide` is what the picture is taken for until its size is known, so
 * that a film turns the screen as it opens rather than once it has loaded.
 */
export function useFullscreen(
  stage: React.RefObject<HTMLDivElement | null>,
  expectedWide: boolean,
): Fullscreen {
  const [opening] = useState(opensFilled);
  const [filling, setFilling] = useState(appPlayer !== null && opening);
  const [wide, setWide] = useState(expectedWide);

  useEffect(() => {
    if (appPlayer) {
      return;
    }
    let settled: number | undefined;
    const tell = () => setFilling(document.fullscreenElement !== null);
    const changed = () => {
      tell();
      const settling = stage.current;
      if (!settling) {
        return;
      }
      settling.dataset.settling = "";
      window.clearTimeout(settled);
      settled = window.setTimeout(() => {
        delete settling.dataset.settling;
      }, SETTLING_MS);
    };
    tell();
    document.addEventListener("fullscreenchange", changed);
    if (opening) {
      // Refused when no press led here, a film sent from another device.
      stage.current?.requestFullscreen?.().catch(() => {});
    }
    return () => {
      document.removeEventListener("fullscreenchange", changed);
      window.clearTimeout(settled);
    };
  }, [stage, opening]);

  /* Heard on the stage, on their way down to the picture: one picture gives
     way to another there from one track or episode to the next. */
  useEffect(() => {
    const surface = stage.current;
    const sized = (event: Event) => {
      const { videoWidth, videoHeight } = event.target as Picture;
      if (videoWidth && videoHeight) {
        setWide(videoWidth > videoHeight);
      }
    };
    surface?.addEventListener("loadedmetadata", sized, true);
    surface?.addEventListener("resize", sized, true);
    return () => {
      surface?.removeEventListener("loadedmetadata", sized, true);
      surface?.removeEventListener("resize", sized, true);
    };
  }, [stage]);

  useEffect(() => {
    if (appPlayer) {
      appPlayer.turnScreen?.(wide);
      appPlayer.fillScreen(filling);
    } else if (filling && window.matchMedia(COARSE).matches) {
      turnTheBrowser(wide);
    }
  }, [filling, wide]);

  useEffect(() => () => appPlayer?.fillScreen(false), []);

  const toggle = useCallback(() => {
    // Inside the application, the page already fills its window: what is
    // left to fill is the room of the phone's own bars, which only the
    // application can take.
    if (appPlayer) {
      setFilling((filled) => !filled);
      return;
    }
    if (document.fullscreenElement) {
      void document.exitFullscreen();
    } else {
      void stage.current?.requestFullscreen?.();
    }
  }, [stage]);

  return { filling, toggle };
}
