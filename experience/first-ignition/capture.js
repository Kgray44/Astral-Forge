import { studio } from "./renderer.js";
import { OBJExporter } from "three/addons/exporters/OBJExporter.js";
window.start = (w, h, master) => {
  const app = studio(document.querySelector("canvas"), w, h, master);
  window.app = app;
  window.model = () => new OBJExporter().parse(app.pieces);
  window.snap = (t, kind = "png", cut = false) => {
    app.render(t, false, cut);
    return document
      .querySelector("canvas")
      .toDataURL("image/" + kind, 0.97)
      .split(",")[1];
  };
  return app.stats;
};
