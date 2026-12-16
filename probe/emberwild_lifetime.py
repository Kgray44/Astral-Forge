"""Aggregate object ownership on the disposable synthetic page only.

Never take a snapshot in a desktop, a recorded-data run, or the timed
Windows comparison. The public fixture exports counts and fixed categories.
Heap chunks and all symbol strings stay in the worker process.
"""

from collections import Counter, deque
import json
import os


def categories(snapshot):
    meta = snapshot["snapshot"]["meta"]
    nodes, edges, strings = (snapshot[k] for k in ("nodes", "edges", "strings"))
    nf, ef = (meta[k + "_fields"] for k in ("node", "edge"))
    n, e = len(nf), len(ef)
    nt, nn, nc = (nf.index(k) for k in ("type", "name", "edge_count"))
    et, en, dest = (ef.index(k) for k in ("type", "name_or_index", "to_node"))
    node_names, edge_names = meta["node_types"][nt], meta["edge_types"][et]
    assert len(nodes) % n == len(edges) % e == 0
    assert len(nodes) // n <= 900000 and len(edges) // e <= 4000000
    offsets = [0]
    for i in range(0, len(nodes), n):
        offsets.append(offsets[-1] + nodes[i + nc] * e)
    assert offsets[-1] == len(edges)

    # Walk outward from the synthetic root, ignoring weak links. This
    # samples one shortest path. It does not compute a dominator tree.
    todo = deque([0])
    parent = {0: None}
    marked = []
    tags = {"ewStudyCanvas": "scene", "ewStudyControl": "control"}
    while todo:
        node = todo.popleft()
        for j in range(offsets[node], offsets[node + 1], e):
            kind = edge_names[edges[j + et]]
            if kind == "weak":
                continue
            if kind == "property":
                tag = tags.get(strings[edges[j + en]])
                if tag:
                    marked.append((node, tag))
            child = edges[j + dest] // n
            if child not in parent:
                parent[child] = node
                todo.append(child)

    def classify(i):
        kind = node_names[nodes[i * n + nt]]
        name = strings[nodes[i * n + nn]].lower()
        for label in ("canvas", "webgl", "observer", "inspector", "debugger",
                      "global object", "persistent", "active script", "pending",
                      "devtools", "handle scope", "listener", "command buffer",
                      "console", "global handles", "stack roots",
                      "window", "promise", "eventlistener", "document",
                      "animation", "timeout", "timer", "weakmap", "weakref", "map",
                      "system / context", "texture", "renderer", "rendering",
                      "boundfunction", "frame", "array", "gc roots"):
            if label in name:
                return label
        return kind if kind in {"object", "closure", "native", "synthetic",
                                "array", "hidden", "code"} else "other"

    counts = Counter()
    for node, tag in marked:
        path = []
        while node is not None and len(path) < 24:
            path.append(classify(node))
            node = parent[node]
        counts[(tag, tuple(path))] += 1
    return [{"group": group, "count": count, "toward_root": path}
            for (group, path), count in counts.most_common(14)]


def trace_retired(session, page, args):
    if (os.getenv("GITHUB_ACTIONS") != "true" or not args.hosted or args.recording
            or not page.evaluate("window.ewPublicFixture === true")):
        raise RuntimeError("Disposable synthetic fixture required")
    chunks = []
    size = 0

    def receive(event):
        nonlocal size
        chunk = event["chunk"]
        size += len(chunk)
        if size <= 48 * 1024**2:
            chunks.append(chunk)

    session.send("HeapProfiler.enable")
    session.on("HeapProfiler.addHeapSnapshotChunk", receive)
    try:
        session.send("HeapProfiler.takeHeapSnapshot", {"reportProgress": False})
    finally:
        session.remove_listener("HeapProfiler.addHeapSnapshotChunk", receive)
        session.send("HeapProfiler.disable")
    if not 0 < size <= 48 * 1024**2:
        raise RuntimeError("Synthetic heap outside the study limit")
    parsed = json.loads("".join(chunks))
    chunks.clear()
    print("WOODLAND_RETAINERS", json.dumps(categories(parsed)), flush=True)
