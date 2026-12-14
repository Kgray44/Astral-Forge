import Binary from "./restricted-assets/binary-orbits";
import Luminous from "./restricted-assets/luminous-type";
import Staggered from "./restricted-assets/staggered-text";
export const licensed = true;
export function Galaxy() {
  return (
    <Binary
      colors={["#338ca8", "#ffae55"]}
      backgroundColor="#000000"
      mode="glow"
      stars={12000}
      arms={4}
      tilt={27}
      roll={-13}
      centerY={0.5}
      speed={0.34}
      innerVoid={0.22}
      core={0.14}
      starSize={1.4}
      glow={0.17}
      twist={2.7}
    />
  );
}
export function Light({ text }) {
  return (
    <Luminous
      as="span"
      text={text}
      fontSize="inherit"
      letterSpacing=".02em"
      radius={3.4}
      color="#fff"
      tint="#80eaff"
      baseOpacity={0.82}
      idle="center"
      trail={0.12}
    />
  );
}
export function Heading({ text }) {
  return (
    <Staggered
      as="span"
      text={text}
      segmentBy="chars"
      delay={28}
      duration={0.42}
      staggerDirection="center"
    />
  );
}
