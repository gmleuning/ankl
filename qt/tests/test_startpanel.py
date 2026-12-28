# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

from collections.abc import Iterator
from pathlib import Path

import pytest

import anki.lang
from anki.collection import Collection
from anki.decks import DailyLimit
from anki.scheduler.v3 import CardAnswer
from aqt.startpanel import StartPanel, short_count


@pytest.fixture
def col(tmp_path: Path) -> Iterator[Collection]:
    anki.lang.set_lang("en")
    col = Collection(str(tmp_path / "test.anki2"))
    col.set_config("cardsPerRound", 2)
    yield col
    col.close()


def add_cards(col: Collection, deck_name: str, count: int) -> None:
    for number in range(count):
        note = col.new_note(col.models.by_name("Basic"))
        note["Front"] = f"{deck_name} {number}"
        col.add_note(note, col.decks.id(deck_name))


def select(col: Collection, deck_name: str) -> None:
    col.decks.select(col.decks.id(deck_name))


def answer_next_card(col: Collection) -> None:
    queued = col.sched.get_queued_cards().cards[0]
    card = col.get_card(queued.card.id)
    card.start_timer()
    col.sched.answer_card(
        col.sched.build_answer(card=card, states=queued.states, rating=CardAnswer.EASY)
    )


def start_panel(col: Collection) -> StartPanel | None:
    return StartPanel.for_collection(col, col.sched.deck_due_tree())


def test_offers_current_deck(col: Collection) -> None:
    add_cards(col, "Anatomy", 3)
    add_cards(col, "Spanish::Verbs", 3)
    select(col, "Spanish::Verbs")

    panel = start_panel(col)

    assert panel is not None
    assert panel.deck_name == "Spanish::Verbs"
    assert "Study" in panel.button_label


def test_offers_another_deck_when_current_one_is_finished(col: Collection) -> None:
    add_cards(col, "Anatomy", 3)
    add_cards(col, "Spanish", 1)
    select(col, "Spanish")
    answer_next_card(col)

    panel = start_panel(col)

    assert panel is not None
    assert panel.deck_name == "Anatomy"


def test_continues_interrupted_round(col: Collection) -> None:
    add_cards(col, "Spanish", 3)
    select(col, "Spanish")
    answer_next_card(col)

    panel = start_panel(col)

    assert panel is not None
    assert (panel.cards_done, panel.round_size) == (1, 2)
    assert panel.button_label == "Continue"


def test_leaves_stopping_open_after_round(col: Collection) -> None:
    add_cards(col, "Spanish", 3)
    select(col, "Spanish")
    answer_next_card(col)
    answer_next_card(col)

    panel = start_panel(col)

    assert panel is not None
    assert panel.is_between_rounds
    assert panel.button_label == "Another Round"
    assert 'class="primary"' not in panel.html()


def test_says_so_when_nothing_is_left(col: Collection) -> None:
    add_cards(col, "Spanish", 1)
    select(col, "Spanish")
    answer_next_card(col)

    panel = start_panel(col)

    assert panel is not None
    assert "All done for today" in panel.html()


def test_is_hidden_without_cards_or_rounds(col: Collection) -> None:
    assert start_panel(col) is None

    add_cards(col, "Spanish", 1)
    col.set_config("cardsPerRound", 0)

    assert start_panel(col) is None


def test_daily_limit_is_offered_until_one_is_chosen(col: Collection) -> None:
    add_cards(col, "Spanish", 30)
    select(col, "Spanish")
    before = start_panel(col)
    assert before is not None
    assert before.offers_daily_limit

    limit = DailyLimit(new_per_day=8, reviews_per_day=100)
    col.decks.set_daily_limit([col.decks.id("Spanish")], limit)

    after = start_panel(col)
    assert after is not None
    assert not after.offers_daily_limit


def test_deck_name_is_escaped(col: Collection) -> None:
    add_cards(col, "<img src=x>", 1)
    select(col, "<img src=x>")

    panel = start_panel(col)

    assert panel is not None
    assert "<img" not in panel.html()


@pytest.mark.parametrize("count, text", [(0, "0"), (99, "99"), (100, "99+")])
def test_large_counts_are_shortened(count: int, text: str) -> None:
    assert short_count(count) == text
