# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

"""The part above the list of decks that starts or continues a round.

A list of decks and numbers asks for several decisions before the first card. This
offers a single one instead, for the deck that was studied last."""

from __future__ import annotations

import html
from collections.abc import Iterator
from dataclasses import dataclass

from anki.collection import Collection
from anki.decks import DeckId, DeckTreeNode
from aqt.studyround import StudyRound
from aqt.utils import tr

# Above these, a deck takes far more than a few minutes a day.
MAX_COMFORTABLE_NEW = 5
MAX_COMFORTABLE_CARDS = 50


@dataclass
class StartPanel:
    deck_id: DeckId | None
    "None if there are no cards left in any deck."
    deck_name: str
    button_label: str
    cards_done: int
    round_size: int
    is_between_rounds: bool
    "True if a round has been finished today, and no other one started."
    offers_daily_limit: bool

    @classmethod
    def for_collection(cls, col: Collection, tree: DeckTreeNode) -> StartPanel | None:
        "None if studying is not split into rounds, or there are no cards at all."
        study_round = StudyRound(col)
        if not study_round.size() or not any(
            node.total_in_deck for node in _descendants(tree)
        ):
            return None
        deck = deck_to_study(tree, col.decks.get_current_id())
        return cls(
            deck_id=DeckId(deck.deck_id) if deck else None,
            deck_name=col.decks.name(DeckId(deck.deck_id)) if deck else "",
            button_label=study_round.button_label(cards_left(deck)) if deck else "",
            cards_done=study_round.answered(),
            round_size=study_round.size(),
            is_between_rounds=study_round.is_finished(),
            offers_daily_limit=bool(deck and _may_need_daily_limit(col, deck)),
        )

    def html(self) -> str:
        if self.deck_id is None:
            return f"<div id=start><h2>{tr.studying_all_done_for_today()}</h2></div>"
        if self.is_between_rounds:
            title = tr.studying_round_done()
            detail = html.escape(self.deck_name)
        else:
            title = html.escape(self.deck_name)
            detail = ""
        progress = ""
        if self.cards_done:
            detail = tr.studying_cards_done_of_round(
                done=str(self.cards_done), total=self.round_size
            )
            progress = (
                f"<progress value={self.cards_done} max={self.round_size}></progress>"
            )
        daily_limit = ""
        if self.offers_daily_limit:
            daily_limit = f"""
<a id=daily-limit href=# onclick="return pycmd('dailylimit:{self.deck_id}')">\
{tr.deck_config_daily_limit_offer()}</a>"""
        # after a round, stopping is as good a choice as going on
        class_ = "" if self.is_between_rounds else "primary"
        return f"""
<div id=start>
<h2>{title}</h2>
{progress}
<div id=start-detail>{detail}</div>
<button id=start-button class="{class_}" autofocus \
onclick="return pycmd('study:{self.deck_id}')">{self.button_label}</button>
{daily_limit}
</div>"""


def deck_to_study(tree: DeckTreeNode, current_id: DeckId) -> DeckTreeNode | None:
    "The current deck, or else the first one that still has cards for today."
    decks = [node for node in _descendants(tree) if cards_left(node)]
    current = (node for node in decks if node.deck_id == current_id)
    return next(current, decks[0] if decks else None)


def cards_left(node: DeckTreeNode) -> int:
    return node.new_count + node.learn_count + node.review_count


def short_count(count: int) -> str:
    """The exact size of a large backlog doesn't help with studying the next cards,
    but may keep the user from starting."""
    return str(count) if count < 100 else "99+"


def _may_need_daily_limit(col: Collection, node: DeckTreeNode) -> bool:
    if node.filtered:
        return False
    deck = col.decks.get(DeckId(node.deck_id))
    # don't question a limit that the user has chosen
    if not deck or deck.get("reviewLimit") is not None:
        return False
    return (
        node.new_count > MAX_COMFORTABLE_NEW or cards_left(node) > MAX_COMFORTABLE_CARDS
    )


def _descendants(node: DeckTreeNode) -> Iterator[DeckTreeNode]:
    for child in node.children:
        yield child
        yield from _descendants(child)
