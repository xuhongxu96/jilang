// The only delayRender gate in the engine: children (which may measure text
// via fitText) don't mount until every declared font is loaded.

import React, { useEffect, useState } from "react";
import { cancelRender, useDelayRender } from "remotion";
import { ResolvedFont } from "../dsl/types";
import { loadResolvedFont } from "./fonts";

export const FontLoader: React.FC<{
  fonts: ResolvedFont[];
  children: React.ReactNode;
}> = ({ fonts, children }) => {
  const { delayRender, continueRender } = useDelayRender();
  const [handle] = useState(() =>
    fonts.length > 0 ? delayRender("Loading fonts") : null,
  );
  const [ready, setReady] = useState(fonts.length === 0);

  useEffect(() => {
    if (handle === null) {
      return;
    }
    let mounted = true;
    Promise.all(fonts.map(loadResolvedFont))
      .then(() => {
        if (mounted) {
          setReady(true);
        }
        continueRender(handle);
      })
      .catch((err) => cancelRender(err));
    return () => {
      mounted = false;
    };
    // The font list is fixed per composition; loading once is intentional.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  if (!ready) {
    return null;
  }
  return <>{children}</>;
};
