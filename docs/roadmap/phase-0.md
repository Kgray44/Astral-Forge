# Phase 0 — First Light

## Execution brief
Start from current repository main. Read AGENTS.md and relevant design docs. Work locally on the target Windows laptop, not a cloud VM pretending to be the laptop. Preserve active tasks and user files. Continue ordinary safe work autonomously.

## Deliverables
1. Actual OS/driver/OEM power and hardware inventory; CPU, GPU/iGPU/NPU, RAM, SSD, battery, display, network, thermal and supported interfaces. Redact unique identifiers from Git.
2. Capability matrix: measured, supported, unavailable, denied, unknown; read-only versus supported actuators. Explicitly detect current power and external devices. No assumption that home accessories are present.
3. Baseline experiments: idle, CPU single/multicore/bursty, GPU raster/compute where supported, memory and disposable storage, representative development and mixed workload. Select bounded tests, safe ramp and watchdog. Do not interrupt active user work. No gaming executable launch. Capture throughput, timing, thermal/power data and limitations.
4. Investigate ETW/PDH, supported vendor interfaces, local store and desktop runtime. Choose architecture based on evidence. Build small real telemetry and React Bits Pro motion feasibility slice; inspect licensed library from beginning and record concrete component choices. No external generative service needed.
5. Establish visual tokens, System Core composition, navigation and representative hardware drilldown with live data. Record screenshot/motion proof and overhead. This is a feasibility slice, not Phase 1 completion.
6. Write concise sanitized baseline and ADRs, prioritized findings and Phase 1 work package. Update phase status honestly.

## Constraints
No irreversible settings, voltage changes, firmware, security weakening, paid API calls or unsafe stress. Respect free-space reserves; use disposable test scratch only. Do not modify unrelated repositories or stop active tasks. Home OLED/router/cooling tray calibration external-blocked until present. API key not required for this phase.

## Exit
Actual inventory and reproducible baseline evidence, capabilities and unavailable fields, stack decision, visual/motion proof or exact licensed access blocker, observer cost measurement, actionable Phase 1 plan. Do not turn this into an exhaustive research-only project.
