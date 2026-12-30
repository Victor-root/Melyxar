/*
 * A row that can hold hundreds of cards: the first ones, then more each time
 * the row nears the last of those it has. Made all at once, the five hundred
 * guests of a long series held the page for a quarter of a second, nearly all
 * of it spent on faces nobody goes as far as.
 */

import { startTransition, useCallback, useRef, useState } from "react";
import type { ReactNode } from "react";
import { useReachEnd } from "./reach-end";
import { Row } from "./row";

/** How many cards the row starts with, and takes on at a time: more than two
 *  screens of them on the widest one. */
const AT_A_TIME = 40;

export function LongRow({ children }: { children: ReactNode[] }) {
  const [made, setMade] = useState(AT_A_TIME);
  const end = useRef<HTMLSpanElement>(null);
  const takeMore = useCallback(() => startTransition(() => setMade((was) => was + AT_A_TIME)), []);
  const more = made < children.length;
  useReachEnd(end, more ? takeMore : null, 0, made);
  return (
    <Row>
      {children.slice(0, made)}
      {more && <span key="to-come" ref={end} className="row-to-come" aria-hidden="true" />}
    </Row>
  );
}
