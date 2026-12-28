# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

from collections.abc import Iterator
from pathlib import Path

import pytest

from anki.collection import Collection
from anki.decks import DailyLimit, DeckId
from aqt.dailylimit import CHOICES, current_limit, decks_with_cards


@pytest.fixture
def col(tmp_path: Path) -> Iterator[Collection]:
    col = Collection(str(tmp_path / "test.anki2"))
    yield col
    col.close()


def add_card(col: Collection, deck_name: str) -> None:
    note = col.new_note(col.models.by_name("Basic"))
    note["Front"] = deck_name
    col.add_note(note, col.decks.id(deck_name))


@pytest.mark.parametrize("limit", CHOICES)
def test_chosen_limit_is_recognized(col: Collection, limit: DailyLimit) -> None:
    deck_id = col.decks.id("Spanish")

    col.decks.set_daily_limit([deck_id], limit)

    assert current_limit(col, deck_id) == limit


def test_limit_that_is_not_a_choice_is_not_recognized(col: Collection) -> None:
    deck_id = col.decks.id("Spanish")
    assert current_limit(col, deck_id) is None

    col.decks.set_daily_limit([deck_id], DailyLimit(new_per_day=3, reviews_per_day=41))

    assert current_limit(col, deck_id) is None


def test_all_decks_are_the_ones_whose_limits_add_up(col: Collection) -> None:
    add_card(col, "Anatomy")
    add_card(col, "Anatomy")
    add_card(col, "Spanish::Verbs")
    col.decks.id("Empty")
    filtered_deck = col.sched.get_or_create_filtered_deck(DeckId(0))
    filtered_deck.config.search_terms[0].search = "deck:Anatomy"
    filtered_deck.config.search_terms[0].limit = 1
    col.sched.add_or_update_filtered_deck(filtered_deck)

    deck_ids = decks_with_cards(col)

    assert [col.decks.name(id) for id in deck_ids] == ["Anatomy", "Spanish"]
