import { DirectoryIndex, type Command } from "./directory.ts";

const index = new DirectoryIndex();
self.onmessage = ({ data }: { data: Command }) => {
  try {
    switch (data.type) {
      case "load":
        index.load(data.bytes, data.expected);
        postMessage({});
        break;
      case "sync":
        postMessage({ missing: index.sync(data.manifest) });
        break;
      case "view":
        postMessage({ view: index.view(data.query) });
        break;
      case "pick":
        postMessage({ choice: index.pick(data.target) });
        break;
    }
  } catch (error) {
    postMessage({
      error:
        error instanceof Error &&
        !(error instanceof SyntaxError || error instanceof TypeError)
          ? error.message
          : "Invalid Sentinel catalog",
    });
  }
};
