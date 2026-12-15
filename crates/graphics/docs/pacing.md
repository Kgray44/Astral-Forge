# Offline Phase 0 and Phase 1 pacing comparison

This reader cannot launch a trace, change admission or grant qualification. No physical paired results exist yet. Run the built graphics worker with `pacing <absolute path to pacing.json>` on an already closed private study. All input paths below are relative to the marker's directory. Use a trusted local copy. Preserve original files. SHA-256 detects changes but cannot authenticate the recorder.

The index is version 1. See [the synthetic writer](../tests/pacing.rs) for exact field types. It contains a synthetic flag and three chronological pairs in AB, BA, AB order. A is Phase 0, B is Phase 1. Each pair has a distinct controller session, complete and cleanupVerified flags, busyQpc interference intervals including late reports and two ordered arms. Each link gives a lowercase 32-hex run and sha256 of its arm.json. Each run directory must contain the original single-run T4 start, complete and sequence JSON files, events.jsonl and the arm receipt. No D3D9 smoke replacement or detached tape. Publish the index last after cleanup and outer release. An excluded.json or incomplete.json at study or run level invalidates the whole result.

Use a single boot and QPC frequency. Each pair needs a fresh T8 slot, one outer controller and T0 Governor, independent safety watchdog, stop, AC, identified thermal margins, storage admission and no competing work. Capture only an owned, visible, uniquely attributed presenting process and chain. The controller must record phase, session, run, manifestSha256 of complete.json, packageSha256, setupSha256, pid, creationTicks and chain. Hash the fixed display path, scaling, routing, viewport, workload, motion settings, observer, feed and power conditions in setupSha256. Bind the exact app, assets and revision separately in packageSha256. Use common workload and display settings in both T4 manifests.

windowQpc contains preflight, scene ready, start, end and cleanup on the same QPC clock. Warm up at least 10 seconds, capture 22 seconds with guard rows around a 20 second half-open window. sceneQpc contains independent ordered application frame submissions spanning that window. Callback ticks alone are insufficient. The recorded admitted, isolated, cleanupVerified, foreground and presentingOwnerVerified flags are controller attestations requiring independent review. They cannot be derived from rendering speed. Keep actual admission logs private with the study.

The reducer verifies source hashes and task identity through the existing T4 decoder. It reads one bounded raw stream at a time to avoid the smaller Explorer tape cap. It groups by CPUStartQPC, uses positive v2 DisplayedTime and Application FrameTime in ms and retains missing display counts. This is a CPU-start cohort, not exact scanout timing. Over-budget means longer than one nominal period plus 0.1 ms. Each pair contributes Phase 1 minus Phase 0 regardless of acquisition order. Report mean and sample standard deviation across three deltas. A rejected study yields a nonzero exit with no comparison. Synthetic inputs remain synthetic. No pass threshold or physical approval follows from this output.

The reader requires a positive display interval and independent scene activity in the first and last measured seconds. It rejects a pair longer than 170 seconds from first preflight through final cleanup. Admission may require a shorter budget. Never extend a lease or watchdog for this protocol. Reject any missing or inconsistent receipt as inconclusive. The 22-second guard window is part of the stated capture duration, with the 20-second measurement inside it.

## Producer boundary

[Study](../../../probe/graphics_pacing.py) is a receipt writer for one trusted controller.
It has no command line, launch path, renderer instrumentation or admission authority.
Its fresh private subdirectory under the graphics capture root keeps these runs separate
from historical captures and D3D9 functional pairs. Existing stop markers still apply.

1. For each separately authorized pair enter `study.pair(session, final_check=...)`
   **instead of** acquiring another qualification slot. It acquires the stock outer
   lease once. Perform all required preflight, storage, low-level exclusion, T0,
   watchdog and safety work inside it. No lease is a grant. Never nest acquisitions.
2. The controller calls the existing supervised `capture_in_slot` for each arm in
   order. After each arm's cleanup, supply the yielded function with the independent
   controller observations. A real `renderer-submission` source needs a clock-bound
   sequence from the owned scene and an independently verified presenting owner.
   Browser callbacks, a timer, guessed identity and PresentMon self-correlation do
   not qualify. The controller must keep the independent proof privately. A source
   label cannot authenticate it. No qualifying live scene source is provided here.
3. Exit only after owned teardown. The mandatory final check must raise on any hold
   and return `cleanupVerified` and all known `busyQpc` intervals. The stock supervisor
   checks conflicts and releases the outer lease before publishing separate manifests,
   arm hashes and single-run markers. An error closes the producer, with exclusion
   records where storage permits. Keep partial directories for diagnosis.
4. After the three pairs, call `finish(late_busy_qpc=...)` once with the final review.
   An interval crossing any pair, including an earlier pair, invalidates the study.
   The producer flushes the index under a staging name before renaming it in place.
   A leftover `pacing.pending` is provisional even if the JSON parses. Never promote it.
   Run the offline Rust reader on the returned marker for full event, chain, digest
   and timing validation. Neither a single-run marker nor a file's existence establishes
   a valid study. Preserve original inputs and all subsequent exclusions.

Both the pacing producer and reader require an explicit `environment.ac = true`
and `sessionObservation.otherPresentMon = false` for each run. The supervisor's
`conflict` flag covers other named sessions separately. Missing, null or contradictory
power and competition observations invalidate the comparison even when the controller
asserts admission and isolation. These snapshots cannot replace continuous monitoring.
This requirement is scoped to pacing. Historical T4 recordings retain their original rules.

The hosted contract starts with **raw synthetic events only** from an ignored Rust
fixture. It replaces the machine, target, clock and trace boundary with test doubles.
Python runs the supervisor and producer against closed files. The built Rust executable
replays each stream and compares the six arms. The writer derives the evidence kind
from available T0 descriptors, requires matching scene provenance and refuses mixed
sources. The reader independently rejects relabelled synthetic data. No physical
comparison, sensor access, application launch or measured improvement is implied.
