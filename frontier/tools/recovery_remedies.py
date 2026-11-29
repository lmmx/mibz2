"""Discover recovery remedies from registered conditions, never claim identities.

A remedy declaration is a relationship in reviewed frontier state, not a grant
of authority. The caller still classifies each candidate through the ordinary
acquisition path, including flags, ownership, capacity and review gates.
"""
from dataclasses import dataclass
import re


CONDITIONS = frozenset({"integration-admission", "integration-reservation"})
_CLAIM_ID = re.compile(r"[a-z0-9][a-z0-9_-]*\Z")


@dataclass(frozen=True)
class Obstruction:
    condition: str
    claim: str


def integration_obstruction(card, lease):
    """Describe the structural failure, not the text of a diagnostic.

    Call only after normal integration classification returns blocked, using
    the same fresh card and reservation observations. Other blockers retain
    their existing reasons and receive no fabricated dependency here.
    """
    if not isinstance(card, dict):
        return None
    cid = card.get("id")
    if not isinstance(cid, str) or not _CLAIM_ID.fullmatch(cid):
        return None
    if card.get("status") == "idea":
        return Obstruction("integration-admission", cid)
    if card.get("status") in ("open", "review") and lease is None:
        return Obstruction("integration-reservation", cid)
    return None


def validate_remedy_declaration(card):
    """Reject misspelled/unknown conditions or a malformed declaration."""
    if "remedies" not in card:
        return ()
    tags = card["remedies"]
    if (not isinstance(tags, list) or not tags
            or any(not isinstance(t, str) or t not in CONDITIONS for t in tags)
            or len(set(tags)) != len(tags)):
        return ("remedies must be a nonempty, unique list of known obstruction conditions",)
    return ()


def remedy_ids(obstruction, claims):
    """Return distinct registered candidates; not an admission decision.

    Only a known, current obstruction and explicit valid declarations match.
    Terminal cards and the blocked claim itself cannot be remedies. Held,
    capability-blocked or pending-PR candidates are retained for the caller to
    classify, not silently substituted or treated as free work. An unadmitted
    candidate is not a takeable leaf until normal admission has occurred.
    """
    if obstruction is None or obstruction.condition not in CONDITIONS:
        return ()
    found = set()
    for cid, card in claims.items():
        if (not isinstance(cid, str) or not _CLAIM_ID.fullmatch(cid)
                or not isinstance(card, dict) or card.get("id") != cid
                or cid == obstruction.claim
                or card.get("status") not in ("idea", "open", "review", "blocked")
                or validate_remedy_declaration(card)):
            continue
        if obstruction.condition in card.get("remedies", ()):
            found.add(cid)
    return tuple(sorted(found))
