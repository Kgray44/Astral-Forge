# Emberwild · reading the sanctuary

[The binding](../../ui/universes/emberwild/bindings.ts) consumes the same Core metrics, observation state, [validated Graphics lanes](../../ui/graphics.ts) and optional live [Session](../../ui/explorer/session.ts) as the rest of the desktop. It opens no subscription, changes no policy and writes no measurements. [Fusion](../operations/fusion-t10.md) governs availability and the device, age, identity and profile checks.

## What the inscriptions mean

Every stone carries its source metric, unit, quality, device and observation time. The compact inscription uses one decimal for percentages and Celsius, two for MiB/s, three for watts and whole numbers for other units. A tiny nonzero value switches to scientific notation before rounding could suggest zero. The underlying numeric value remains unchanged. An em dash means there is no current number. Estimated values remain labeled and never drive energy. A missing, denied, unsupported, stale, reset, nonfinite or invalid reading never becomes a measured zero. Paused, dormant, disconnected or stale feeds withdraw current readings immediately.

The native Core timestamp is UTC milliseconds. Graphics uses the corresponding provider sample in microseconds converted to milliseconds. The two NVML queries have their own return times. The driver's internal averaging window is unknown. A Core refresh cannot extend the Graphics expiry. Device details group by device identity, including each disk's volume-set or run pseudonym. A logical processor label can include an OS-provided core index. Absent topology stays unknown. Matching by text or vendor would mix adapters. Ambiguous engine aliases stay unavailable under the existing Graphics policy. Use Signals for the full catalog and per-source history.

## What the movement means

The Heart's energy is an artistic weighted mean. Normalize each available input to 0–1 and divide the weighted sum by the sum of available weights. With no eligible input the result is absent. High GPU activity cannot identify gaming or user intent. Only direct activity counts. Battery charge, memory occupancy, meter watts, adapter power state and ambient wind carry no weight.

| Activity | Weight | Normalization |
|---|---:|---|
| Processor time | 40 | busy / 100 |
| GPU | 34 | Maximum reported discrete or integrated percentage / 100. A partial engine summary retains its source label |
| Disk | 10 | Greater of aggregate read or write MiB/s, scaled by log(1 + rate) / log(1 + 1024) |
| Network | 6 | Greater of receive or transmit MiB/s, scaled by log(1 + rate) / log(1 + 128) |
| Neural engine | 10 | Reported utilization / 100 when available. The NPU watt meter remains separate |

Individual flows use the corresponding logarithmic scale independently. Reads and receive traffic travel from the Heart to the receiving instrument. Writes and transmit traffic travel from the instrument toward the Heart. An explicit zero stops that direction at once. Aggregate traffic excludes loopback and filter copies under the native policy. Per-device flows must share an identity and source to pair. Repeated disk lanes and any future adapter-specific lanes do not count a second time in the mean. Current Core exposes only aggregate network rates.

Memory and aggregate charge use their own fractions. Processor and identified NVIDIA power saturate visually at 150 W, NPU power at 20 W and measured fan speed at 6,000 RPM. The unverified System and unassigned GPU meters stay informational. Cooling interface counts cannot drive fan motion. GPU temperature maps 25–95 °C to a local color range. All effects clamp to 0–1. These endpoints describe the artwork only and carry no safety meaning.

When an active Engineering, Forensic or Custom policy supplies [pack readings](../../crates/hardware/src/windows/battery.rs), each identified Windows battery can show signed rate and driver details. Positive rate moves inward and negative rate moves outward. Absolute mW scales to 100,000. Relative units communicate direction only. AC and aggregate charge cannot establish discharge. Per-pack aliases have no direct Core History key. Use Signals for the provider series. Replay books, old runs, inactive providers and records outside their freshness window cannot animate these stones.

## Warnings and gaps

A nonzero Windows throttle mask identifies an **unmapped zone** and cannot establish CPU die temperature. Windows battery flag 8 indicates a critical pack. A legacy NVML maximum threshold applies only to a simultaneous report from the same device and source. The current desktop disables that legacy reader. Projected Graphics temperature alone can never raise that warning. No generic threshold, visual intensity or inferred measurement triggers an emergency indication. All delivered warning text updates independently of motion.

Interpolation affects only normalized creative targets. Exponential rise and decay use 0.36 and 1.25 second time constants. A 0.006 deadband suppresses minor fluctuations except at endpoints and for directional flow. No interpolation crosses a run change, sequence gap, unavailable channel or elapsed frame interval over one second. Replaced device effects start from their new reading. Frame cadence and scene capacity are independent of sensor magnitude. Increasing activity cannot schedule new acquisitions or allocate further particles.

[Focused tests](../../ui/emberwild-bindings.test.mjs) use synthetic descriptors and samples isolated from production. Run `node --test ui/emberwild-bindings.test.mjs`. They cover identity, source quality, precision, topology, interpolation, load, stale recovery, warning attribution, pack rates, GPU clocks and direction. They supply no physical calibration or hardware acceptance.
