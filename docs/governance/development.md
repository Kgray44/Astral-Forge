# Engineering and acceptance standard

Keep process lightweight: implement, run focused tests, fix, validate the coherent increment, integrate. No custom merge bureaucracy. Use ordinary Git branches/PRs where appropriate; respect protection and existing changes. Do not merge failed checks or fake acceptance. Install normal scoped dependencies autonomously; do not stop because a routine dependency is absent.

## Evidence rules
A phase is complete only when the required behavior is implemented, tested and demonstrated through its real user path. Record source revision, environment, tool versions, configuration, scenario, repetitions, raw evidence location, summary and limitations. Store private captures locally; Git receives only sanitized receipts. Separate simulated, synthetic hardware load, actual hardware, and owner visual acceptance. Never claim real hardware coverage from CI mocks.

## Tests
Pure algorithms: deterministic seeded unit/property tests; adapters: contract tests plus hardware smoke; storage: migrations, retention, corruption/restart and pressure; control: failure injection, rollback and authority; UI: real-data journeys, keyboard, contrast, reduced motion, resizing, high DPI and runtime performance. Test critical safety behavior before live control. CI should not run uncontrolled stress or require live paid AI calls.

## Product quality
Every workspace discoverable from visible navigation; all controls have actual behavior; loading, empty, unavailable and error states designed. Real production captures and motion recordings required. Preserve accepted visual quality. Do not defer design until all backend work is done. Record React Bits Pro component provenance and actual use without publishing restricted material.

## Status
Use PLANNED, IN_PROGRESS, IMPLEMENTED, LOCALLY_VERIFIED, OWNER_ACCEPTED, EXTERNAL_BLOCKED with explicit scope and evidence. A phase can have a bounded external gate without pretending it is passed. Update roadmap/status.json and README on meaningful milestones. Keep documentation proportional; do not generate repetitive receipts.

## Performance
Benchmark observer effect and UI separately. Use clean repeated comparisons and report variance. No unsupported percentage claims. Preserve existing user work and configured free-space reserves. Avoid broad destructive cleanup, unattended reboots or changing unrelated projects.
