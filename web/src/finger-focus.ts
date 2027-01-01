/*
 * A finger's press leaves the focus where it was.
 *
 * The focus says where a keyboard stands, and a phone has one only while a
 * field is typed in. Given to every button a finger pressed, it served nobody
 * and was dear: at each change of it the browser goes through the whole page,
 * twice, for the fields its keyboard would step to, and the press waits for
 * the end of that. Measured over the home page on a phone of 2016, 66 ms went
 * by before anything the press was for began to move, and more on a page that
 * holds more.
 *
 * A field pressed still takes the focus, and a press anywhere else still takes
 * it from a field, which is what puts the keyboard away.
 */

import { typedIn } from "./keyboard-rings";

export function fingersLeaveTheFocus(): void {
  let byFinger = false;
  document.addEventListener("pointerdown", (event) => (byFinger = event.pointerType === "touch"), true);
  document.addEventListener(
    "mousedown",
    (event) => {
      const held = document.activeElement;
      const onAField = event.target instanceof Element && event.target.closest("input, textarea, select, [contenteditable]");
      if (byFinger && !onAField && !(held && typedIn(held))) {
        event.preventDefault();
      }
    },
    true,
  );
}
