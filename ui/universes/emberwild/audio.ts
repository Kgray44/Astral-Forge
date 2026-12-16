import type { Preferences } from "../registry.ts";

// No downloaded samples, microphone, autoplay or notification oscillator.
export function startSound() {
  const ctx = new AudioContext();
  const gain = (value = 0) => {
    const node = ctx.createGain();
    node.gain.value = value;
    node.connect(ctx.destination);
    return node;
  };
  const air = gain(),
    water = gain(),
    resonator = gain();
  const buffer = ctx.createBuffer(1, ctx.sampleRate * 5, ctx.sampleRate);
  const samples = buffer.getChannelData(0);
  for (let i = 0; i < samples.length; i++) samples[i] = Math.random() * 2 - 1;
  for (const [index, destination] of [air, water].entries()) {
    const source = ctx.createBufferSource(),
      filter = ctx.createBiquadFilter();
    filter.type = "bandpass";
    filter.Q.value = 0.55;
    filter.frequency.value = index ? 1650 : 310;
    source.buffer = buffer;
    source.loop = true;
    source.playbackRate.value = index ? 0.94 : 0.63;
    source.connect(filter).connect(destination);
    const slow = ctx.createOscillator(),
      sweep = ctx.createGain();
    slow.frequency.value = index ? 0.079 : 0.044;
    sweep.gain.value = index ? 430 : 115;
    slow.connect(sweep).connect(filter.frequency);
    slow.start();
    source.start();
  }
  const hum = ctx.createOscillator();
  hum.frequency.value = 146.83;
  hum.connect(resonator);
  hum.start();
  let last = "",
    struck = -1;
  return {
    update(p: Preferences, page: number, id: string, activity: number | null) {
      const t = ctx.currentTime;
      const v = p.ambient / 100;
      air.gain.setTargetAtTime(v * 0.28, t, 0.65);
      water.gain.setTargetAtTime(
        v * (p.rain ? 0.21 : page === 2 ? 0.13 : 0.03),
        t,
        0.65,
      );
      resonator.gain.setTargetAtTime(
        p.resonance && activity != null ? v * activity * 0.055 : 0,
        t,
        0.48,
      );
      if (id && last !== id && p.interaction && t - struck > 0.25) {
        struck = t;
        const bell = ctx.createOscillator(),
          amp = gain();
        bell.frequency.value = 440;
        amp.gain.linearRampToValueAtTime(p.interaction * 0.00065, t + 0.018);
        amp.gain.exponentialRampToValueAtTime(0.00001, t + 0.72);
        bell.connect(amp);
        bell.onended = () => {
          amp.disconnect();
          bell.disconnect();
        };
        bell.start();
        bell.stop(t + 0.74);
      }
      last = id;
    },
    resume: () => ctx.resume(),
    close: () => void ctx.close(),
  };
}
