import { createRoot } from "react-dom/client";
import { fixture } from "./demo.mjs";
import { Ignition } from "./preview";
const demo = fixture();
createRoot(document.getElementById("root")).render(
  <Ignition
    {...demo}
    onStats={(stats) => {
      window.presentation = stats;
      window.instrumentPresentation?.(stats);
    }}
  />,
);
