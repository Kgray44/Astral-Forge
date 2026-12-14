# Helios — Thermal intelligence and environment

## Observations versus inference
Track AC/battery, OEM mode, attached displays, USB topology, available fan RPM, temperatures, component power, workload and coarse local network environment. A USB cooling tray may enumerate or may be power-only. Connection does not prove operation. Distinguish connected, confirmed active, inferred cooling improvement, absent and unknown. Allow manual device registration and one-time labels. Never fabricate ambient temperature or fan RPM.

## Thermal identification
First-order approximation: C_theta*dT/dt = P - (T-Ta)/R_theta, equilibrium T=Ta+P*R_theta, tau=R_theta*C_theta. Fit only to suitable stable measured intervals. CPU/GPU coupling requires a multi-node model when supported:
C_i*dT_i/dt = P_i - G_ia*(T_i-Ta) - sum_j G_ij*(T_i-T_j).
Use positive physically plausible parameters, uncertainty, validation on held-out runs and versioned calibration. If ambient unavailable, estimate relative response under matched conditions; absolute thermal resistance may be unidentifiable. Do not label model parameters as sensor measurements.

## Calibration
Compare matched power steps, warmup, sustained equilibrium and recovery with tray absent, connected/off, active and available speeds. Record room conditions if measured, OEM fan behavior, laptop placement, AC and power. Do not assume tray benefit before testing. Repeat to separate cooling effects from firmware, workload and ambient changes.

Phase 0 records current portable baseline. Actual tray, home OLED and router tests deferred until present. Implement capability discovery and UI states first.

## Inference and forecast
Use explicit device evidence plus power-normalized thermal response and historical fingerprints. Estimate cooling effectiveness with confidence and validity expiry; ambiguity remains unknown. Predict future temperatures over bounded horizons with uncertainty bands, compare forecast errors and invalidate on drift, sensor dropout or changed configuration. No aggressive control from inferred cooling alone until calibrated and enrolled.

## Context
Environment fingerprints use local identifiers, not GPS. Support portable AC, battery, home station and unknown conditions with independent cooling/display/network state. On disconnect, stale evidence, sleep or power transition immediately re-evaluate safety and downgrade to validated conservative envelope. Cooling never increases manufacturer-rated limits.

## UI
Thermal node map, measured temperatures, modeled heat pathways, power/temperature overlays, heating/cooling curves, forecast bands, confidence and calibration history. Visually separate facts from model. Show why cooling is believed active and allow correction.
