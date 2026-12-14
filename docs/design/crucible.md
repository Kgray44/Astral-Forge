# Crucible — Synthetic workload laboratory

## Objective
Generate repeatable, bounded hardware workloads without launching commercial games or spending AI tokens on fake development tasks. Synthetic tests approximate selected resource behavior, not the exact engine or online experience.

## Primitives
CPU: single-thread, multicore, branch/cache-sensitive, integer/vector, compilation and burst/sustained. GPU: raster scenes, compute, ray tracing if supported, texture streaming, VRAM pressure, encode/decode. Memory: bandwidth, latency, bounded allocation and mixed access. Storage: disposable-file sequential/random/metadata I/O, controlled read/write ratio, queue depth and working-set size. Network: approved local endpoint latency/throughput, synthetic loopback clearly distinguished. NPU: supported inference runtime and fixed model. Responsiveness: task completion latency and frame pacing under contention.

Each primitive declares units, supported backends, intensity control, duration, seed, actual achieved load, correctness checks, cleanup, safety bounds, estimated resource costs and unsupported states. Avoid merely pinning CPU/GPU at 100% as a universal test.

## Composite recipes
Codex Light/Heavy/Fleet: realistic process trees, build/test/checkout bursts, local compiler and browser workloads; no API consumption by default. GPU-bound gaming, CPU-bound gaming, mixed gaming and asset streaming. Gaming + background engineering, gaming + encoding, rendering, local AI, web development, extreme multitasking, battery productivity and overnight work. Include foreground responsiveness targets and burst/idle phases. Use fixed assets and deterministic seeds.

Recipe timeline supports parallel lanes, ramp, intensity, memory ceilings, test scratch paths, foreground role, stop conditions and cleanup. Provide editable visual composer and CLI/structured import. Imported recipes are data, not executable code.

## Experimental protocol
1. Inventory capabilities and establish baseline configuration, AC/battery, ambient availability, cooling state, driver versions and background workload.
2. Warm up and stabilize; choose repeatable relevant workload and primary metrics.
3. Run baseline and candidate in alternating/randomized order with cooling/reset conditions. Start with at least three repetitions where practical; extend if noisy.
4. Record achieved workload, throughput, latency percentiles, frame-time distribution, power/energy, thermals, errors and throttling.
5. Compare effect sizes and uncertainty against predefined minimum useful improvement and regression limits. Treat inconclusive as inconclusive.
6. Restore candidate unless accepted under policy; preserve raw evidence and result.
7. Validate against future real sessions. Synthetic success is not guaranteed game improvement.

Use actual completed operations per second, not utilization as throughput. Frame metrics require valid presentation samples and a documented 1% low definition. Normalize power by useful work where appropriate. Compare equal work or equal duration explicitly.

## Safety
Follow governing safety rules. Independent watchdog, visible cancel, bounded duration, memory and storage floors, temperature/power guardrails, no unsafe concurrent stress. Never launch protected games or change their process internals. Run tests only in a suitable idle/authorized environment. Mark tests skipped if hardware missing. Abort cleanly when user resumes work or power state changes according to recipe.

## Learned recipes
Extract resource demand envelopes, burst timing, concurrency, I/O mix and transitions from Echo. Fit against held-out session windows and score fidelity per resource. Do not claim exact application replay. Preserve source session and recipe version links.
