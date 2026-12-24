"""Require source identity before editing an export."""


def sub(s, old, new, expected=1):
    """Fail on ambiguous hooks or drift in a source export."""
    assert s.count(old) == expected, (old, s.count(old))
    return s.replace(old, new)
