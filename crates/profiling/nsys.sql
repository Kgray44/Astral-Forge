-- Use against a private, trusted Nsight Systems SQLite export with both activity tables.
-- Select one recorded scope. Choose an existing globalPid, deviceId and contextId.
-- Export numeric CSV with column names and empty NULLs. Row 257 signals overflow.
WITH events AS (
  SELECT 'kernel' AS activity, start, "end", deviceId, contextId, streamId,
         correlationId, globalPid, NULL AS bytes, NULL AS copyKind
  FROM CUPTI_ACTIVITY_KIND_KERNEL
  UNION ALL
  SELECT 'memcpy', start, "end", deviceId, contextId, streamId,
         correlationId, globalPid, bytes, copyKind
  FROM CUPTI_ACTIVITY_KIND_MEMCPY
)
SELECT * FROM events
WHERE globalPid = :pid AND deviceId = :gpu AND contextId = :ctx
ORDER BY start, "end", streamId, correlationId
LIMIT 257;
