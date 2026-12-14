# Nexus and Overdrive — Adaptive optimization

## Profiles
Equilibrium (balanced), Overdrive (validated maximum practical performance), Vanguard (gaming), Foundry (engineering), Swarm (concurrent agents), Fusion (gaming + development), Radiance (rendering), Drift (quiet), Endurance (battery), Nightfall (unattended), Custom, AutoTune. Profiles are versioned reference policies with objectives, allowable actions, validated contexts, thresholds, rollback and evidence. They are not blindly applied vendor presets.

## Objective
For configuration x and context t maximize:
J(x,t) = sum_i w_i(t)*mhat_i(x,t) - lambda*d(x,x_previous)
subject to x belonging to the validated safe set S(t).

Metrics normalized against versioned matched baselines, oriented so larger is better. Gaming emphasizes average FPS, low-percentile FPS, frame-time consistency, responsiveness, energy and thermal headroom. Engineering emphasizes completed work/time, build latency, concurrent throughput and responsiveness. Mixed work optimizes foreground experience with a minimum background progress constraint. Battery emphasizes useful work/Wh. Noise only if measured or explicitly labeled proxy. Use bounded weights summing to one; avoid optimizing missing metrics as zero. Hard safety constraints are not tradeable weighted penalties.

## AutoTune
Estimate context continuously: foreground intent, active background families, thermal/cooling confidence, power source, memory pressure and user goals. Interpolate reference priorities, smooth weight transitions and evaluate validated configurations. Use hysteresis, dwell, cooldown, rate limits, minimum improvement and change penalty. Continuous evaluation does not mean constant mutation. Unknown evidence -> observe or conservative fallback. Allow manual lock and global disable.

Start with deterministic constrained policy selection and measured lookup tables. Investigate local predictive control only once model accuracy and actuator behavior are proven. MPC can penalize target deviation and control changes while enforcing hard constraints; compare with simpler baseline before adopting. No live reinforcement-learning exploration of unsafe settings. AI proposes, never directly actuates.

## Overdrive experiment lifecycle
Proposed -> safety reviewed -> baseline -> candidate trial -> repeated comparison -> stability check -> accepted/rejected/inconclusive -> enrolled only after authorization. Use isolated reproducible recipes. Store configuration and device/driver/cooling identity; invalidate on material drift. Report Pareto alternatives rather than universal fastest setting.

## Runtime control
Fast hardware safeguards remain OEM/OS-owned. Initial observation 1 s, classification 1–5 s, policy evaluation 5–30 s, thermal forecast 30–120 s; adaptive rates measured in Phase 0. Broker applies only validated supported actions. Persist rollback before apply, verify, watch health, restore on failure or lease expiration. No automatic voltage manipulation, firmware changes, protection bypass or process killing. Do not modify anti-cheat processes. Coordinate with OEM utilities; no competing writers.

## User experience
Show active objective constellation, normalized weights, workload evidence, constraints, eligible settings, actual changes, predicted benefit versus observed results and rollback. Manual profile choice remains independent of AutoTune. Provide shadow mode with proposed changes and no writes; default until qualified. Profile switching and animation follow successful authoritative state, not optimistic clicks.
