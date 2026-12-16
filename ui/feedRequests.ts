// A native snapshot describes the window when the IPC call was serviced.
// Replies issued before a hide must never bring the scene back to life.
export function feedRequests(
  hidden: () => boolean,
  hide: () => void,
  read: (current: () => boolean) => Promise<void>,
  failed: () => void,
) {
  let generation = 0;
  let active = true;
  let pending = false;
  let refresh = false;

  async function poll() {
    if (!active || pending || hidden()) return;
    pending = true;
    const ticket = generation;
    const current = () => active && ticket === generation && !hidden();
    try {
      await read(current);
    } catch {
      if (current()) failed();
    } finally {
      pending = false;
      if (refresh) {
        refresh = false;
        await poll();
      }
    }
  }

  function suspend() {
    generation++;
    refresh = false;
    hide();
  }

  function restore() {
    // Focus and resize can both fire on restore. Coalesce them while an
    // obsolete request is finishing. The next snapshot decides visibility.
    if (!active || hidden()) return;
    if (pending) {
      generation++;
      refresh = true;
    } else void poll();
  }

  return {
    poll,
    suspend,
    restore,
    visibility: () => (hidden() ? suspend() : restore()),
    close: () => { active = false; },
  };
}
