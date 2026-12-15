import Shell from "../restricted-assets/astral-shell";
import Reveal from "../restricted-assets/staggered-text";
import Chart from "../restricted-assets/particle-chart";
import { memo, useMemo } from "react";
const colors = ["#82aaff", "#e4ffff"];
export const Globe = memo(({ compact }) => (
  <Shell
    colors={colors}
    backgroundColor="transparent"
    style={{ height: "100%" }}
    nodes={compact ? 540 : 1250}
    connections={4}
    spin={0.54}
    interactive
    draggable
    radius={0.426}
    lineOpacity={0.96}
    nodeSize={1.18}
    depthFade={0.55}
    reach={0.24}
    chords={0.17}
    seed={44}
    dpr={1}
  />
));
export function Title({ text }) {
  return (
    <Reveal
      as="span"
      text={text}
      duration={0.36}
      delay={45}
      direction="bottom"
    />
  );
}
export const ParticleBar = memo(function ParticleBar({ value, color }) {
  const data = useMemo(() => [{ label: "Usage", value }], [value]);
  return (
    <Chart
      data={data}
      max={100}
      autoplay={false}
      height={80}
      barWidth={36}
      spacing={5.2}
      grain={4.4}
      shape="circle"
      pour="rain"
      summary={false}
      labels={false}
      values={false}
      surface={false}
      baseline={false}
      theme="dark"
      accentColor={color}
      interactive={false}
    />
  );
});
export function Loads({ cpu, gpu, ram }) {
  const data = useMemo(
    () => [
      { label: "CPU", value: cpu },
      { label: "GPU", value: gpu },
      { label: "RAM", value: ram },
    ],
    [cpu, gpu, ram],
  );
  return (
    <Chart
      data={data}
      autoplay={false}
      max={100}
      height={128}
      barWidth={48}
      summary={false}
      suffix="%"
      decimals={1}
      theme="dark"
      accentColor="#7fceff"
      textColor="#daf3ff"
      interactive={false}
    />
  );
}
