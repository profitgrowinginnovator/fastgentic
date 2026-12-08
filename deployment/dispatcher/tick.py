"""One bounded, retryable scheduler tick. Deployment config supplies discovery and transport."""
import re


def tick(discover, resume):
    # The query only returns IDs for the operator-bound tenant and actor.
    ids = discover("SELECT id FROM fg_dispatch.ready ORDER BY sequence LIMIT 4")
    if (
        len(ids) > 4
        or len(set(ids)) != len(ids)
        or not all(
            isinstance(i, str) and re.fullmatch(r"[A-Za-z0-9_-]{1,160}", i) for i in ids
        )
    ):
        raise ValueError("invalid ready result")
    for execution in ids:
        result = resume(execution)
        if result.get("execution") != execution or result.get("status") not in (
            "runnable",
            "waiting",
            "completed",
            "failed",
            "cancelled",
        ):
            raise RuntimeError("invalid resume receipt")
    return len(ids)
