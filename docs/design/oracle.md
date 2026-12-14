# Oracle — Optional OpenAI intelligence

## Role
AI is the scientist, Nexus is the controller. Oracle analyzes sessions, diagnoses likely bottlenecks, compares evidence, designs bounded experiments, explains thermal models and proposes optimization candidates. Local deterministic systems retain control authority. No model-generated shell commands executed automatically; use typed proposals reviewed by policy and owner where required.

## Modes
Disabled (default), Manual, Session Review, Anomaly Analysis, Scheduled Research, Adaptive Advisor and explicit Engineering Campaign. Global kill switch and per-purpose switches. Disable cancels queued calls and prevents new requests; in-flight provider costs may still accrue. Entire local product works without API connectivity.

## Provider design
Use a replaceable OpenAI adapter, current officially supported API/model discovery and structured responses. Verify available models, rates, free usage/credits and account conditions at implementation time; subscription and API allowances are not interchangeable. Do not assume an Astra model identifier or pricing. Keep model selection configurable with approved allowlist and purpose-specific budgets. Prefer compact summaries with progressive evidence expansion; no giant raw telemetry dump. Treat untrusted model output as data and validate schema, evidence links and constraints.

## Security and privacy
OS credential storage, no keys in Git, browser or logs. Owner enables categories and approves transmission scope; redacted application metadata and numeric evidence by default, no private content. Show outbound category manifest, request purpose and retention controls. No automatic upload of raw process commands, captures, paths or identifiers. Local prompt history opt-in and redacted. No provider admin credential required for ordinary inference.

## Accounting
Each request records ID, trigger, purpose, model, API version, timestamps, latency, status, attempts, input/cached/output tokens, reasoning subset if exposed, tool charges where applicable, rate-card version, estimated gross cost, reported billed amount when available, credit coverage only when verified, session/experiment links and recommendation outcomes.
Do not double-count cached input or reasoning tokens. Distinguish estimated gross, actual provider billing, credits and unknown. Use integer microcurrency or decimal arithmetic. Reconcile aggregate billing only through authorized supported endpoints; never claim per-request actual cost if unavailable.

Budget admission reserves conservative estimated maximum cost before dispatch, including concurrency; release/reconcile on completion. Hard daily/weekly/monthly ceilings, request and token caps, model allowlist, bounded retries/backoff, cancellation, timeout and fail-closed when prices unknown for automatic modes. No paid call in CI by default. Free usage does not bypass limits.

## API observatory
Totals and trends by model/purpose/day/session; success/failure/cancel/retries, latency percentiles, token categories, cache ratio, context size, estimated/reconciled cost, budget remaining, recommendation yield and experimentally validated findings per dollar. Drill to request ledger, source quality and redacted payload manifest. Export/delete local history. Show unknown billing rather than zero.

## Evidence
Findings cite metric and event IDs; hypotheses distinct from proven facts. Proposals identify intended improvement, test recipe, baseline, expected uncertainty, safety class and rollback. Overdrive independently validates. Oracle cannot enroll a policy or grant itself privileges.
