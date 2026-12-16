# Attended ETW session inventory

For a new supervised run, pin [etw_inventory.py](../../probe/etw_inventory.py) with the worker inputs. Require the normal console user and verified Performance Log Users membership. Keep the separate service, job, acquisition owner, power, resource and emergency stop checks.

## Protocol

1. Run `inventory()` in the guarded preflight and retain the private pair of count and digest. Pin the module, its parent directories and the interpreter through use. The helper launches an isolated Python child with a deadline of at most 1.7 seconds.
2. Pass the unchanged pair to `confirm(reference)` before acquisition, after trace closure and at the independent supplemental boundary. Keep the original reference for the external reviewer. A command-line caller must require exit zero, empty stderr and exactly one ASCII line matching `AFETW1 <count> <digest>`, with count 1–64 and 64 lowercase hex digits. Compare both fields. A missing result, late response, change or failure excludes the attempt. Never silently reset the reference.
3. Keep only pass status, counts and bounded error categories or codes in public evidence. Do not publish the reference, raw output, paths, GUIDs or session names. No helper starts, changes or stops a trace.

Each call compares two complete [QueryAllTracesW](https://learn.microsoft.com/en-us/windows/win32/api/evntrace/nf-evntrace-queryalltracesw) snapshots. The API covers caller-visible nonprivate sessions. The fixed 64-slot limit is a conservative admission bound. Any nonzero status including partial data or 4200 fails immediately. Session order and changing counters are irrelevant. Exact name, GUID and session ID must match. Duplicate or malformed names and conflicts with Astral Forge or PresentMon fail. Equal snapshots cannot rule out activity between observations.

This replaces text parsing of `logman query -ets` in the attended launch and final inventory checks. It does not identify the cause of the earlier nonzero exit. The historical scoped attempt stays excluded and the full Faults profile still requires a separate successful attended run.
