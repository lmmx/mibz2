"""F34. Sampling and consumption policies. No implementation."""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class Rule:
    key: str
    family: str
    label: str
    cut: int = 1
    band: str = "first"
    loc: str = "middle"
    target: str = "all"
    cap: int = 128
    number: int = 1
    fallback: bool = False
    no_last: bool = False

    @property
    def stride(self):
        return dict(
            Index=132,
            Length=134,
            Within=130,
            Mask=132,
            Branch=134,
            Select=132,
            Look=132,
            End=132,
            Two=136,
            Prefix=140,
            Reverse=132,
            Side=130,
            Add=132,
            Bias=134,
        )[self.family]

    @property
    def extra(self):
        return self.stride - 130 + (4 if self.family == "Side" else 0)


def rules():
    # Keys distinguish alternative selectors even when they share a
    # consumer. Rank leaders from distinct actual consumer layouts.
    return [
        Rule("Index", "Index", "One u16 key and two byte lengths, indexed by equality"),
        Rule("Front", "Index", "Start of first band", loc="first"),
        Rule("Back", "Index", "Last row of first band", loc="last"),
        Rule("Recent", "Index", "Midpoint of last contributing band", band="last"),
        Rule("Large", "Index", "Select the widest contributing band", band="biggest"),
        Rule("Twice", "Index", "Sample only spans of two or more", 2),
        Rule("Four", "Index", "Amortise sample across four or more rows", 4),
        Rule("Eight", "Index", "Require eight rows before looking up either link", 8),
        Rule("Sixteen", "Index", "Carry only a sample amortised over sixteen rows", 16),
        Rule("Many", "Index", "Only the first spans of at least 32 rows", 32),
        Rule("Hot", "Index", "Spend the sample on first spans of at least 64", 64),
        Rule("Deep", "Index", "First span of at least 128, leave others alone", 128),
        Rule("WideEight", "Index", "Use the widest span of at least eight", 8, band="biggest"),
        Rule(
            "LastFour", "Index", "Use the last band when the span is at least four", 4, band="last"
        ),
        Rule("NextLong", "Index", "Install only another LONG", target="long"),
        Rule("NextInline", "Index", "Install only a nonempty short word", target="short"),
        Rule("NextLetter", "Index", "Original literal is itself the payload", target="literal"),
        Rule("NextCell", "Index", "Any final short with a full 16-byte spare store", target="full"),
        Rule("Quads", "Index", "Limit the combined length to 96", 4, cap=96),
        Rule("Half", "Index", "Limit the combined length to 64", 4, cap=64),
        Rule("Length", "Length", "Unchanged width, separate key and full matched width"),
        Rule("FrequentLength", "Length", "Separate widths after a frequent-source filter", 8),
        Rule("CommonLength", "Length", "Separate widths at spans of at least 32", 32),
        Rule("Within", "Within", "Store the key at the end of a shortened 126-byte head", cap=126),
        Rule("Within8", "Within", "Use only eight-row band midpoints and a tail key", 8, cap=126),
        Rule(
            "WithinEnd", "Within", "Reserve four bytes for both fields and a sentinel", 16, cap=124
        ),
        Rule("Mask", "Mask", "Blend two byte lengths with the full comparison mask"),
        Rule("Mask8", "Mask", "Masked width delta with eight-row sample", 8),
        Rule("Branch", "Branch", "Branch on the actual prediction before consuming"),
        Rule("BranchLong", "Branch", "Only branch to a candidate second LONG", 8, target="long"),
        Rule("Select", "Select", "Only a provisioned key enters the check"),
        Rule(
            "Select8", "Select", "Branch to tested split when a span of eight paid for the key", 8
        ),
        Rule("Select32", "Select", "Only perform probes on keys supported by 32 rows", 32),
        Rule("Look", "Look", "Take the next code at each of the eight exits, fence slot seven"),
        Rule("Look8", "Look", "Preload within the group, filter by first span", 8),
        Rule("End", "End", "Skip the probe at the last position of an eight-group", no_last=True),
        Rule("End8", "End", "Restrict both the last position and the first span", 8, no_last=True),
        Rule("Two", "Two", "Take two words on one u32 equality", number=2),
        Rule("Two8", "Two", "Only a frequent first band issues the second prediction", 8, number=2),
        Rule("TwoFirst", "Two", "Take two using the first source row", loc="first", number=2),
        Rule(
            "TwoWide",
            "Two",
            "Take two at a midpoint of the widest span",
            8,
            band="biggest",
            number=2,
        ),
        Rule(
            "Prefix",
            "Prefix",
            "Allow a one-ID match when a second ID fails",
            number=2,
            fallback=True,
        ),
        Rule(
            "Prefix16",
            "Prefix",
            "Reuse the longest available suffix on frequent leaders",
            16,
            number=2,
            fallback=True,
        ),
        Rule("Reverse", "Reverse", "Advance by the larger length then undo a failed prediction", 8),
        Rule("Side", "Side", "Change no old address, separate key and bonus array", 8),
        Rule("Add", "Add", "One byte for width and another for the extra on a match", 8),
        Rule("Bias", "Bias", "Encode skip in the low bit of the selected progress entry", 8),
    ]
