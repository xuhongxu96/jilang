// DSL transition → @remotion/transitions presentation.

import { TransitionPresentation } from "@remotion/transitions";
import { fade } from "@remotion/transitions/fade";
import { slide } from "@remotion/transitions/slide";
import { wipe } from "@remotion/transitions/wipe";
import { ResolvedTransition } from "../dsl/types";

type Presentation = TransitionPresentation<Record<string, unknown>>;

const DIRECTIONS = {
  left: "from-left",
  right: "from-right",
  up: "from-top",
  down: "from-bottom",
} as const;

export const presentationFor = (
  transition: ResolvedTransition,
): Presentation => {
  const direction = DIRECTIONS[transition.direction ?? "right"];
  switch (transition.type) {
    case "slide":
      return slide({ direction }) as Presentation;
    case "wipe":
      return wipe({ direction }) as Presentation;
    default:
      return fade() as Presentation;
  }
};
