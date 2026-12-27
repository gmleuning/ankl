# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

from collections.abc import Iterator
from pathlib import Path
from unittest.mock import MagicMock, patch

import pytest

import anki.lang
from anki.collection import Collection
from anki.scheduler.v3 import CardAnswer
from aqt.main import AnkiQt
from aqt.reviewer import Reviewer
from aqt.studyround import StudyRound
from aqt.utils import tr


@pytest.fixture
def col(tmp_path: Path) -> Iterator[Collection]:
    "Has three new cards."
    col = Collection(str(tmp_path / "test.anki2"))
    col.set_config("cardsPerRound", 2)
    for word in "one", "two", "three":
        note = col.new_note(col.models.by_name("Basic"))
        note["Front"] = word
        col.add_note(note, col.decks.id("Default"))
    yield col
    col.close()


def answer_next_card(col: Collection) -> None:
    queued = col.sched.get_queued_cards().cards[0]
    card = col.get_card(queued.card.id)
    card.start_timer()
    col.sched.answer_card(
        col.sched.build_answer(card=card, states=queued.states, rating=CardAnswer.EASY)
    )


def test_round_finishes_after_configured_number_of_answers(col: Collection) -> None:
    study_round = StudyRound(col)
    assert not study_round.is_finished()

    answer_next_card(col)
    assert not study_round.is_finished()
    answer_next_card(col)
    assert study_round.is_finished()
    assert study_round.finished_today() == 1


def test_interrupted_round_continues_where_it_was_left(col: Collection) -> None:
    answer_next_card(col)

    study_round = StudyRound(col)

    assert study_round.progress() == "2 / 2"
    answer_next_card(col)
    assert study_round.is_finished()


def test_round_continues_when_last_answer_is_undone(col: Collection) -> None:
    study_round = StudyRound(col)
    answer_next_card(col)
    answer_next_card(col)

    col.undo()

    assert study_round.answered() == 1
    assert not study_round.is_finished()


def test_answers_of_previous_days_are_not_part_of_round(col: Collection) -> None:
    answer_next_card(col)
    assert col.db is not None
    col.db.execute("update revlog set id = id - 86400 * 1000")

    assert StudyRound(col).answered() == 0


def test_round_never_finishes_when_turned_off(col: Collection) -> None:
    col.set_config("cardsPerRound", 0)
    study_round = StudyRound(col)
    answer_next_card(col)
    assert not study_round.is_finished()


def test_progress_total_does_not_change_when_fewer_cards_are_left(
    col: Collection,
) -> None:
    col.set_config("cardsPerRound", 5)
    study_round = StudyRound(col)
    assert study_round.progress() == "1 / 5"
    answer_next_card(col)
    assert study_round.progress() == "2 / 5"
    assert study_round.percentage() == 20


@pytest.fixture
def reviewer(col: Collection) -> Reviewer:
    "Shows the first card of a round."
    anki.lang.set_lang("en")
    reviewer = Reviewer(MagicMock(col=col))
    reviewer._round = StudyRound(col)
    reviewer.nextCard = MagicMock()  # type: ignore[method-assign]
    return reviewer


def answer_in_reviewer(reviewer: Reviewer) -> None:
    reviewer.card = MagicMock()
    answer_next_card(reviewer.mw.col)
    reviewer._after_answering(4)


@patch("aqt.reviewer.askUserDialog")
def test_reviewer_closes_when_user_stops_after_round(
    dialog: MagicMock, reviewer: Reviewer
) -> None:
    dialog.return_value.run.return_value = tr.studying_finish()

    answer_in_reviewer(reviewer)
    dialog.assert_not_called()
    answer_in_reviewer(reviewer)

    dialog.assert_called_once()
    reviewer.mw.moveToState.assert_called_once_with("deckBrowser")
    assert reviewer.nextCard.call_count == 1


@patch("aqt.reviewer.askUserDialog")
def test_reviewer_starts_another_round_when_requested(
    dialog: MagicMock, reviewer: Reviewer
) -> None:
    dialog.return_value.run.return_value = tr.studying_another_round()

    answer_in_reviewer(reviewer)
    answer_in_reviewer(reviewer)

    reviewer.mw.moveToState.assert_not_called()
    assert reviewer.nextCard.call_count == 2
    assert reviewer._round.answered() == 0


@patch("aqt.reviewer.askUserDialog")
def test_reviewer_does_not_offer_another_round_when_no_cards_are_left(
    dialog: MagicMock, reviewer: Reviewer
) -> None:
    reviewer.mw.col.set_config("cardsPerRound", 3)

    for _ in range(3):
        answer_in_reviewer(reviewer)

    dialog.assert_not_called()
    assert reviewer.nextCard.call_count == 3


@pytest.mark.parametrize("answers, expected_state", [(1, "review"), (2, None)])
def test_studying_starts_on_open_until_a_round_is_finished(
    col: Collection, answers: int, expected_state: str | None
) -> None:
    mw = MagicMock(spec=AnkiQt, col=col, state="deckBrowser")
    mw.pm = MagicMock()
    mw.pm.start_studying_on_open.return_value = True
    mw.start_studying.side_effect = lambda: AnkiQt.start_studying(mw)
    for _ in range(answers):
        answer_next_card(col)

    AnkiQt._maybe_start_studying_on_open(mw)

    states = [call.args[0] for call in mw.moveToState.call_args_list]
    assert states == ([expected_state] if expected_state else [])
