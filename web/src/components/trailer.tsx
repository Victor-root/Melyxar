/*
 * A trailer, in a panel over the page it was opened from.
 *
 * One on YouTube plays in YouTube's player under this interface's controls.
 * One on Vimeo plays in the player Vimeo offers other pages, whole. One
 * sitting next to the film plays in the browser's own. Either way the page
 * stays underneath, where it was, and shutting the panel is being back on it.
 */

import { useEffect, useRef, useState } from "react";
import { PauseIcon, PlayIcon } from "../player/icons";
import { rememberLoudness, storedLoudness } from "../player/loudness";
import { FADES_AFTER_MS } from "../player/settings";
import { PLAY_ICON, SoundControl } from "../player/sound";
import { useSettings } from "../settings";
import type { Hosted } from "../trailers";
import { BUFFERING, PLAYING, useYouTube, youTubeAddress } from "../you-tube";
import { Modal } from "./modal";

/** Where a trailer plays from: another site's player, or a file here. */
export type Trailer = Hosted | { file: string };

export function TrailerDialog({
  trailer,
  title,
  onClose,
}: {
  trailer: Trailer;
  /** The work it is the trailer of. */
  title: string;
  onClose: () => void;
}) {
  const { t } = useSettings();
  const [failed, setFailed] = useState(false);
  const named = t("work.trailer_of", { title });

  return (
    <Modal title={named} onClose={onClose} className="modal-trailer">
      {"youTube" in trailer ? (
        <YouTubeTrailer video={trailer.youTube} named={named} />
      ) : "embed" in trailer ? (
        <iframe
          className="trailer-picture"
          src={trailer.embed}
          title={named}
          allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
          allowFullScreen
          /* Where it is played from is said to the site, which some players
             refuse to start without. */
          referrerPolicy="strict-origin-when-cross-origin"
        />
      ) : failed ? (
        <p className="notice trailer-notice">{t("player.cannot_play")}</p>
      ) : (
        <video
          className="trailer-picture"
          src={trailer.file}
          controls
          autoPlay
          onError={() => setFailed(true)}
        />
      )}
    </Modal>
  );
}

/**
 * YouTube's player under the controls of the film player, cut down to what a
 * trailer needs: playing or pausing it, and its sound.
 *
 * YouTube draws its title and its buttons over the picture under a pointer.
 * Once the player answers, a clear layer takes the pointer, so YouTube never
 * sees it, and a click on the picture plays or pauses as in a film. Until
 * then its own screen is left to answer, should it never do.
 */
function YouTubeTrailer({ video, named }: { video: string; named: string }) {
  const { t } = useSettings();
  const frame = useRef<HTMLIFrameElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const player = useYouTube(frame);
  const running = player.state === PLAYING || player.state === BUFFERING;
  const [address] = useState(() => youTubeAddress(video, window.location.origin));

  /* The sound a viewer last chose for a film, set once the player hears. */
  const { answered, setVolume, setMuted } = player;
  useEffect(() => {
    if (answered) {
      const loudness = storedLoudness();
      setVolume(loudness.volume);
      setMuted(loudness.muted);
    }
  }, [answered, setVolume, setMuted]);

  /* A press on YouTube's own screen hands it the keyboard; playing again
     takes it back, so escape still shuts the panel. */
  useEffect(() => {
    if (running && document.activeElement === frame.current) {
      stage.current?.focus({ preventScroll: true });
    }
  }, [running]);

  const { play, pause } = player;
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      if ((event.key !== " " && event.key.toLowerCase() !== "k") || event.repeat) {
        return;
      }
      if (event.target instanceof HTMLInputElement) {
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      if (running) {
        pause();
      } else {
        play();
      }
    };
    window.addEventListener("keydown", press, true);
    return () => window.removeEventListener("keydown", press, true);
  }, [running, play, pause]);

  /* Out while a mouse moves over the picture, gone once it rests, and held
     while nothing plays: a paused trailer is one about to be played. A finger
     has no hover: its touch on the picture brings the strip out, or sends it
     away while it is out, as in the film player. */
  const [away, setAway] = useState(false);
  const touched = useRef(() => {});
  useEffect(() => {
    const surface = stage.current;
    if (!surface || !running) {
      setAway(false);
      touched.current = () => {};
      return;
    }
    let timer = 0;
    let out = true;
    const wake = () => {
      out = true;
      setAway(false);
      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        out = false;
        setAway(true);
      }, FADES_AFTER_MS);
    };
    const hide = () => {
      out = false;
      window.clearTimeout(timer);
      setAway(true);
    };
    const byMouse = (then: () => void) => (event: PointerEvent) => {
      if (event.pointerType === "mouse") {
        then();
      }
    };
    const moved = byMouse(wake);
    const left = byMouse(hide);
    touched.current = () => (out ? hide() : wake());
    wake();
    surface.addEventListener("pointermove", moved);
    surface.addEventListener("pointerdown", moved);
    surface.addEventListener("pointerleave", left);
    return () => {
      window.clearTimeout(timer);
      surface.removeEventListener("pointermove", moved);
      surface.removeEventListener("pointerdown", moved);
      surface.removeEventListener("pointerleave", left);
    };
  }, [running]);

  const sound = (loudness: { volume: number; muted: boolean }) => {
    setVolume(loudness.volume);
    setMuted(loudness.muted);
    rememberLoudness(loudness);
  };

  return (
    <div
      ref={stage}
      className="trailer-stage"
      tabIndex={-1}
      data-answered={answered ? "yes" : "no"}
      data-away={running && away ? "yes" : "no"}
    >
      <iframe
        ref={frame}
        className="trailer-picture"
        src={address}
        title={named}
        allow="autoplay; encrypted-media"
        referrerPolicy="strict-origin-when-cross-origin"
      />
      <div
        className="trailer-cover"
        aria-hidden="true"
        onClick={(event) => {
          if ((event.nativeEvent as PointerEvent).pointerType === "touch") {
            touched.current();
          } else if (running) {
            pause();
          } else {
            play();
          }
        }}
      />
      <div className="trailer-controls player-bottom">
        <div className="player-zone">
          <button
            type="button"
            className="player-button player-button-play"
            onClick={running ? pause : play}
            aria-label={t(running ? "player.pause" : "player.play")}
          >
            {running ? <PauseIcon size={PLAY_ICON} /> : <PlayIcon size={PLAY_ICON} />}
          </button>
          <SoundControl
            loudness={player.volume}
            muted={player.muted}
            onMuted={(muted) => sound({ volume: player.volume, muted })}
            onLoudness={(volume) => sound({ volume, muted: volume === 0 })}
            t={t}
          />
        </div>
      </div>
    </div>
  );
}
