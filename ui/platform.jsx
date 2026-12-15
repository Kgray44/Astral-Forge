import { memo } from "react";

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
    <g>
      <defs>
        <radialGradient id="well">
          <stop stopColor="#030a1b" />
          <stop offset=".68" stopColor="#07152a" stopOpacity=".35" />
          <stop offset=".94" stopColor="#17395b" stopOpacity=".19" />
          <stop offset="1" stopColor="#56bcff" stopOpacity=".04" />
        </radialGradient>
        <linearGradient id="titanium">
          {["#5084aa","#152537","#06314d","#5694be","#132f51","#0a142b","#38759c"].map((c,i) =>
            <stop key={c} offset={i/6} stopColor={c} />)}
        </linearGradient>
        <linearGradient id="flare" x2="0" y2="1">
          <stop stopColor="#8feaff" stopOpacity="0" />
          <stop offset=".78" stopColor="#54bfff" stopOpacity=".25" />
          <stop offset="1" stopColor="#fff" stopOpacity=".93" />
        </linearGradient>
      </defs>
      <ellipse cx="400" cy="350" rx="393" ry="234" fill="url(#well)" />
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
          <path d={arc(rx,ry,0,Math.PI,cy+h)} stroke="url(#titanium)" strokeWidth={h*1.6} />
          <path d={arc(rx,ry,0,Math.PI,cy+h)} stroke="#92caff" strokeWidth={h} strokeDasharray="1 5" opacity=".48" />
          <ellipse cx="400" cy={cy} rx={rx} ry={ry}
            fill={i>1 ? "#07132c" : "none"} stroke={i>1 ? "#84deff" : "#458fc1"} strokeWidth="1" />
          <ellipse cx="400" cy={cy} rx={rx-5} ry={ry-3} stroke="#78ccff" strokeDasharray="1 4" strokeWidth="2" />
          {Array.from({length:8},(_,j) =>
            <path key={j} d={arc(rx,ry,j*Math.PI/4+.07,.52,cy)} stroke={j%3 ? "#8fe5ff" : "#ffd28a"} strokeWidth={i===3?3:1.6} />)}
        </g>)}
    </g>
  );
});

export function Platform({ layout, selected, data }) {
  return (
    <svg className="orbits platform" viewBox="0 0 800 600" preserveAspectRatio="none" aria-hidden="true">
      <Deck />
      {layout.map(m => {
        const {x,y} = berth(m.key);
        const linked = data[m.key] != null;
        const focus = m === selected;
        const dx=x-400, dy=y-350;
        const cable = "M400 350q" + (dx/2-dy*.34) + " " + (dy/2+dx*.22) + " " + dx + " " + dy;
        return (
          <g key={m.key} stroke={m.color}>
            <g strokeDasharray={linked ? undefined : "3 9"} opacity={linked ? 1 : .6}>
              <path d={cable} stroke="#020917" strokeWidth="7" />
              <path d={cable} strokeWidth={focus ? 11 : 6} opacity=".22" />
              <path d={cable} strokeWidth={focus ? 4 : 2} />
              <path d={cable} stroke="#e2fcff" strokeWidth=".8" />
            </g>
            <g transform={"translate("+x+" "+y+")"}>
              <ellipse cy="5" rx="49" ry="14" fill="#020917" strokeWidth="1.4" />
              <ellipse rx="49" ry="14" fill="#0c1a31" strokeWidth={focus ? 3 : 1} />
              <ellipse rx="41" ry="11" strokeWidth="3" strokeDasharray="1 3" />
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
      <g className="projector">
      <ellipse cx="400" cy="355" rx="77" ry="23" fill="#001531" stroke="#59e7ff" strokeWidth="3" />
      <ellipse cx="400" cy="355" rx="60" ry="17" fill="#4cb5f4" opacity=".36" />
      <path d="M302 165H498L443 355Q400 376 357 355Z" fill="url(#flare)" />
      <path d="M371 197H429L406 356H394Z" fill="url(#flare)" />
      <ellipse cx="400" cy="355" rx="38" ry="4" fill="#c9faff" />

      </g>
    </svg>
  );
}
