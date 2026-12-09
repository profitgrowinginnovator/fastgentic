"""Derive the Amsterdam fixture from the PR-15 application for compilation."""
import json
from pathlib import Path

base = Path(__file__).resolve().parent.parent / "approval"
out = Path("target/pr-16")
out.mkdir(exist_ok=True)
profile = json.loads((base / "profile.json").read_bytes())
adapter = profile["bindings"]["a2a"]
adapter.update(
    input_field="preference",
    message_id_field="case_id",
    input_defaults={"original_flight": "FG216"},
)
adapter["task_lookup"]["input_subscriptions"] += [
    "specialist_decision",
    "replacement_decision",
]
(out / "profile.json").write_text(json.dumps(profile))
app = json.loads((base / "application.json").read_bytes())
flow = app["capabilities"]["itinerary"]["config"]
original = flow["steps"]
flow["fields"].update(eligible="boolean", escalate="boolean", retry="boolean")


def assign(field, value):
    return {"op": "set", "into": field, "value": value}


def branch(field, equals, yes, no=()):
    return {
        "op": "branch",
        "field": field,
        "equals": equals,
        "yes": yes,
        "no": list(no),
    }


def task(role, name, choices, field, when):
    return dict(
        op="human_choice",
        assignee=role,
        subscription=name,
        choices=choices,
        into=field,
        timeout_ms=3600000,
        when=when,
    )


flow["steps"] = [
    *original[:3],
    branch(
        "offers",
        "[]",
        [assign("eligible", False), assign("escalate", True)],
        [assign("eligible", True), assign("escalate", False)],
    ),
    assign("choice", ""),
    assign("decision", "within_policy"),
    task("specialist", "specialist_decision", ["close"], "decision", "escalate"),
    {**original[3], "when": "eligible"},
    branch(
        "eligible", True, [original[4], original[5]], [assign("needs_manager", False)]
    ),
    original[7],
    original[8],
    original[9],
    branch(
        "status",
        "rejected",
        [assign("retry", True)],
        [
            branch(
                "booking_status",
                "booking_failed",
                [assign("retry", True)],
                [assign("retry", False)],
            )
        ],
    ),
    task("traveller", "replacement_decision", ["train-1840"], "choice", "retry"),
    branch(
        "retry",
        True,
        [original[4], assign("decision", "within_policy"), original[8], original[9]],
    ),
]
(out / "application.json").write_text(json.dumps(app))
