// Choose an integer display divisor, not a millisecond cutoff. At 144 Hz
// a 15 ms cutoff skips two refreshes and draws at 48 Hz. Small variations
// near a cutoff can also alternate short and long frames.
export function presentationCadence() {
  let intervals = [], stride = 1, left = 0;
  return (delta) => {
    if (!(delta > 0)) {
      left = 0;
      intervals = [];
      stride = 1;
      return true;
    }
    if (delta < 24) intervals.push(delta);
    if (intervals.length === 12) {
      intervals.sort((a, b) => a - b);
      const median = (intervals[5] + intervals[6]) / 2;
      // Keep the current divisor through small refresh jitter around a
      // half-step (90/150/210 Hz). A real display change still takes
      // effect within the next full sample window.
      const ratio = 1000 / (60 * median);
      if (Math.abs(ratio - stride) > 0.56) {
        stride = Math.max(1, Math.round(ratio));
        left = Math.min(left, stride - 1);
      }
      intervals = [];
    }
    if (left > 0 && delta < 13) {
      left--;
      return false;
    }
    left = stride - 1;
    return true;
  };
}
