/*
 * The line and the glow of a piece of glass that grows and shrinks by sliding,
 * in two pieces, one for each of its ends. Each runs on well past where they
 * meet, so that its glow is whole there, and is cut there by the box it stands
 * in: blended into one another, they took three surfaces more to put together
 * at every step of the slide.
 */

/** `className` says which piece of glass, and so where the two meet. */
export function Rims({ className }: { className: string }) {
  return (
    <span className={`rims ${className}`} aria-hidden="true">
      <span className="rims-start">
        <span className="glass-rim" />
      </span>
      <span className="rims-end">
        <span className="glass-rim" />
      </span>
    </span>
  );
}
