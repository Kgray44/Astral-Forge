import { ConsoleGlass } from "./materials";
import { memo, useMemo } from "react";

// All eight projections share the same 800 × 600 plane as the cables.
// A click still selects the original node, including when changing layouts.
const stations = ["gpu", "busy", "memory", "rx", "igpu", "npuW", "temp", "read"];
export function berth(key) {
  const a = (stations.indexOf(key) + .5) * Math.PI / 4;
  return { x: 400 + 317 * Math.cos(a), y: 350 + 194 * Math.sin(a) };
}

function arc(rx, ry, angle, sweep, cy) {
  const point = a => [400 + rx * Math.cos(a), cy + ry * Math.sin(a)].join(" ");
  return "M" + point(angle) + "A" + rx + " " + ry + " 0 0 1 " + point(angle + sweep);
}

// Fixed geometry. Only the light from the selected channel changes.
const Deck = memo(function Deck() {
  return (
    <g className="turntable" stroke="none">
      {/* Solid translucent faces keep the light level independent of the
          WebView's gradient texture and perspective raster scale. */}
      <ellipse cx="400" cy="350" rx="393" ry="234" fill="#102844" fillOpacity=".19" />
      <ellipse cx="400" cy="350" rx="317" ry="188" fill="#06152b" fillOpacity=".22" />
      <ellipse cx="400" cy="350" rx="258" ry="142" fill="#040e22" fillOpacity=".34" />
      <g opacity=".23" stroke="#7dcfff" strokeWidth=".55">
        {[.49,.57,.76,.96,1.16,1.34,1.64,2].map(r =>
          <ellipse key={r} cx="400" cy="350" rx={337*r} ry={197*r} />)}
        <path d={Array.from({length:48},(_,i)=>{
          const a=i*Math.PI/24;
          return "M"+(400+104*Math.cos(a))+" "+(350+60*Math.sin(a))+
            "L"+(400+620*Math.cos(a))+" "+(350+370*Math.sin(a));
        }).join("")} opacity=".46" />
      </g>
      {[ [364,220,350,8], [258,142,350,4], [145,63,366,12], [120,48,362,7], [92,32,355,4] ].map(([rx,ry,cy,h],i) =>
        <g key={rx}>
          <path d={arc(rx,ry,0,Math.PI,cy+h)} stroke="#133854" strokeWidth={h*1.6} />
          <path d={arc(rx,ry,0,Math.PI,cy+1.7*h)} stroke="#47789e" strokeWidth="1.2" opacity=".74" />
          <path d={arc(rx,ry,0,Math.PI,cy+h)} stroke="#8dc8ec" strokeWidth={h} strokeDasharray="1.7 7" opacity=".35" />
          <ellipse cx="400" cy={cy} rx={rx} ry={ry}
            fill={i>1 ? "#07132c" : "none"} stroke={i>1 ? "#84deff" : "#458fc1"} strokeWidth="1" />
          <ellipse cx="400" cy={cy} rx={rx-5} ry={ry-3} stroke="#78ccff" strokeDasharray="1.6 6" strokeWidth="1.6" opacity=".72" />
          {Array.from({length:8},(_,j) =>
            <path key={j} d={arc(rx,ry,j*Math.PI/4+.07,.52,cy)} stroke={j%3 ? "#8fe5ff" : "#ffd28a"} strokeWidth={i===3?3:1.6} />)}
        </g>)}
    </g>
  );
});

// Overlapping cones feather the light toward the globe. Their combined
// opacity stays bounded, with no white stop, filter or animated paint server.
const Projector = memo(function Projector() {
  return (
    <g className="projector" stroke="none">
      <ellipse cx="400" cy="355" rx="77" ry="23" fill="#001531" stroke="#2fa8da" strokeWidth="3" />
      <ellipse cx="400" cy="355" rx="73" ry="21" fill="none" stroke="#64dcff" strokeWidth="1.4" />
      <ellipse cx="400" cy="355" rx="60" ry="17" fill="#4cb5f4" fillOpacity=".28" />
      <g fill="#52c5ff">
        {Array.from({length: 20}, (_, i) => {
          const h = 190 * (1 - i / 20) ** 1.45;
          const w = 43 + h * .29;
          return <path key={i} d={`M357 355L${400-w} ${355-h}h${2*w}L443 355Q400 374 357 355`}
            fillOpacity={.012 + i * .0016} />;
        })}
      </g>
      <ellipse cx="400" cy="355" rx="47" ry="8" fill="#68d9ff" fillOpacity=".36" />
      <ellipse cx="400" cy="355" rx="36" ry="3.5" fill="#91ebff" fillOpacity=".86" />
    </g>
  );
});

export function Platform({ layout, selected, data, active }) {
  const colors = useMemo(() => stations.map(id => layout.find(m => m.key === id).color), [layout]);
  const mask = stations.reduce((bits, key, i) => bits | ((data[key] != null) << i), 0);
  return (
    <div className="orbits platform" aria-hidden="true">
    {active && <ConsoleGlass colors={colors} focus={stations.indexOf(selected.key)} mask={mask} />}
    <svg viewBox="0 0 800 600" preserveAspectRatio="none" aria-hidden="true">
      <Deck />
      {layout.map(m => {
        const {x,y} = berth(m.key);
        const linked = data[m.key] != null;
        const focus = m === selected;
        const dx=x-400, dy=y-350;
        const cable = "M400 350q" + (dx/2-dy*.34) + " " + (dy/2+dx*.22) + " " + dx + " " + dy;
        return (
          <g key={m.key} stroke={m.color}>
            <g className="channelCable" strokeDasharray={linked ? undefined : "3 9"} opacity={linked ? 1 : .6}>
              <path d={cable} stroke="#020917" strokeWidth="7" />
              <path d={cable} strokeWidth={focus ? 11 : 6} opacity=".22" />
              <path d={cable} strokeWidth={focus ? 4 : 2} />
            </g>
            <g transform={"translate("+x+" "+y+")"}>
              <ellipse cy="5" rx="49" ry="14" fill="#020917" strokeWidth="1.4" />
              <ellipse rx="49" ry="14" fill="#0c1a31" strokeWidth={focus ? 3 : 1} />
              <ellipse rx="41" ry="11" strokeWidth="2" strokeDasharray="2 5" opacity=".78" />
              <ellipse rx="32" ry="8" fill={m.color} fillOpacity={focus ? .78:.32} />
              {/* Explicit local tints remain bounded even when a transformed
                  SVG gradient collapses to its last stop in WebView2. */}
              <g className="uplight" stroke="none" fill={m.color} opacity={focus ? .8 : .52}>
                <path d="M-26 0L-58 -52H58L26 0Z" fillOpacity=".075" />
                <path d="M-26 0L-45 -30H45L26 0Z" fillOpacity=".11" />
                <path d="M-26 0L-36 -16H36L26 0Z" fillOpacity=".19" />
                <ellipse rx="18" ry="2" />
              </g>
            </g>
          </g>
        );
      })}
      <Projector />
    </svg>
    </div>
  );
}
