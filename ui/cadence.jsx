import { Canvas as FiberCanvas, useThree } from "@react-three/fiber";
import { useEffect } from "react";
export { useThree, useFrame } from "@react-three/fiber";

// Keep pointer events responsive while rate-limiting autonomous rotation.
function Pulse() {
  const invalidate = useThree((s) => s.invalidate);
  useEffect(() => {
    const timer = setInterval(() => {
      if (!document.hidden) invalidate();
    }, 1000 / 30);
    return () => clearInterval(timer);
  }, [invalidate]);
  return null;
}
export function Canvas({ frameloop, children, ...props }) {
  return (
    <FiberCanvas {...props} frameloop="demand" resize={{ offsetSize: true }}>
      {frameloop === "always" && <Pulse />}
      {children}
    </FiberCanvas>
  );
}
