# Astral Forge Diagnostics service

Windows development enrollment is optional. The service is a persistent machine change and runs only when started for a specific request. It grants no administrator rights to the desktop, repository, build tools or account. Leave UAC enabled. Passive Sentinel collection does not start this service.

## Review and enrollment

Use the standard x64 controller on the AERO host. Read [T8 coordination](qualification-t10.md) and [the per-profile evidence](../evidence/etw-uac-t5.md) first. Enrollment is a separate owner action from any capture. Confirm an exclusive installation slot, no live collectors, clear storage and a clean service name and folder. The deployment uses a new directory under `C:\Program Files`. Do not enroll on a machine with a redirected or user-writable Program Files tree.

1. Review the exact source and Windows checks. Finish the isolated, guarded, locked release build of `crates/etw` and freeze its SHA-256. For a cached x64 build allow 768 MiB on C and zero on D. Allow 64 MiB on C and zero on D for management. Acquire the qualification lease before ReserveGuard and hold through cleanup. Verify the management script separately before approving elevation.
2. For [Manage-Diagnostics.ps1](../../crates/etw/Manage-Diagnostics.ps1) use 64-bit Windows PowerShell 5.1 under the same account with a normal UAC prompt. Pass `-Action Install`, `-Owner` with the interactive account SID and `-Sha256` with the reviewed binary digest. The script copies only the adjacent release executable. It verifies the protected copy before service registration. Never point a service at a checkout or a writable staging directory.
3. Check that `AstralForgeDiagnostics` is stopped, manual, own-process, has the reviewed digest and image path, and has the approved account as its only non-administrative query/start principal. Check the two required privilege names and the directory and image ACLs. Installation performs no capture.

## Duration and authority

The new service is registered under LocalSystem. The [SCM privilege allowlist](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/ns-winsvc-service_required_privileges_infow) requests only traversal and system profiling. The enrolled user receives [start and status query](https://learn.microsoft.com/en-us/windows/win32/services/service-security-and-access-rights) on this service. Only SYSTEM and administrators may replace the protected binary or change the service configuration. Do not give development folders or tools service configuration access. Enrollment does not change UAC policy, group membership, existing service descriptors or account privileges.

A start takes one 32-hex-digit connection nonce. The privileged endpoint checks the protected controller image, enrolled SID, standard token, active console and outer gate. A local message pipe connects only to that controller. The controller checks the [SCM running PID](https://learn.microsoft.com/en-us/windows/win32/api/winsvc/nf-winsvc-queryservicestatusex) before dispatch. A service process accepts one fixed profile and exits. It cannot run supplied commands, select an executable, write an arbitrary path, load a plugin or set a provider mask. The existing private watchdog uses the same installed image. A disconnect, stop, expiry or failure terminates the attempt. Check worker exit, restoration, the session inventory and service state.

In T10 open **Observation → Deep Trace → Windows diagnostic** and choose **Review and run**. With enrollment the protected user process presents a native review. Without enrollment T10 uses the temporary UAC flow. A registered service error does not automatically fall back to elevation. After an update to the diagnostic protocol or worker, review the installed digest before use.

For attended verification only, start the protected user executable under the reviewed external supervisor with `verify-nine --supervised --service --only Scheduling Interrupts Faults FrameContext DiskRequests`. The native review shows the immutable list once. The ordered approval expires after 90 seconds, cannot repeat a profile and ends on failure or cancellation. Preflight, T0, independent safety checks, a visible stop, the owned-session watchdog and cleanup still apply to each dispatch. The installer does not authorize unattended work or timed comparisons. Keep one fresh independent T8 handoff per sequence.

## Supervised one-time Windows verification of Faults

For a separately approved short Faults check, a reviewed supervisor can launch the verified standard-user controller with `verify-nine --supervised --windows-once --only Faults`. This exact selection is case sensitive. It cannot be combined with `--service`, other profiles or extra arguments. Omitting `--service` alone leaves automatic routing in effect and can select the installed worker. Do not run the supervised command by hand. It requires a dedicated control pipe.

The supervisor must identify the fresh private release by path and digest, use a new receipt location and verify that the installed service stays stopped and unchanged. Independently review the same-image executable, supervisor and safety policy before a fresh T8 handoff. Preserve the qualification and low-level leases, storage checks, full preflight, visible cancellation, session inventory, activation marker and final acknowledgment. Never start a second controller.

After the initial barrier, the owner reviews Faults in the native confirmation and personally approves one same-account Windows UAC request for this executable. The ordinary controller repeats admission and T0 after approval. The temporary worker accepts one fixed profile. Only its positive activation signal permits the existing unelevated functional probe. No service discovery, service fallback, installation or enrollment change occurs on this route. Reject denial, cancellation or missing supervision without another launch.

Keep the full [short-window evidence](../evidence/etw-uac-t5.md#short-faults-diagnostic-under-review), including active time, raw callbacks and every drop. Confirm worker and watchdog exit, privilege restoration, owned-session closure, unchanged idle service and guard release independently. An interrupted run or failed cleanup supplies no permission to retry.

## Update and revocation

Use `-Action Update` with the enrolled SID and reviewed **new** SHA-256 under fresh UAC. The service must be stopped. The previous copy is retained during replacement and restored on verification failure. If the prompt is declined leave the last installation untouched.

To revoke, stop any active diagnostic through Astral Forge and verify cleanup. Run the same script under fresh UAC with `-Action Remove`, the enrolled SID and the **installed** SHA-256. Verify the service, protected image and dedicated folder are gone. A foreign registration, unexpected file, active service or digest mismatch blocks removal. Do not delete unrelated artifacts. Keep the private receipts. No normal application exit, reboot or repository cleanup revokes enrollment.
