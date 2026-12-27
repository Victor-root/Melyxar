/*
 * Names on a line of the credits, each opening the page of whoever or
 * whatever it names.
 */

import { Fragment } from "react";
import { Link } from "react-router-dom";

export function CreditNames({ names }: { names: { name: string; to: string }[] }) {
  return (
    <dd>
      {names.map((one, index) => (
        <Fragment key={one.to}>
          {index > 0 && ", "}
          <Link className="work-credit-name" to={one.to}>
            {one.name}
          </Link>
        </Fragment>
      ))}
    </dd>
  );
}
