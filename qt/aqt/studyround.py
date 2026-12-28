# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

from __future__ import annotations

from anki.collection import Collection
from aqt.utils import tr


class StudyRound:
    """A small number of cards, after which the user can stop or continue.

    The current round follows from the number of cards that were answered today.
    So one that was interrupted goes on where it was left, even after closing
    Anki or on another device, and undoing an answer is taken into account.
    """

    def __init__(self, col: Collection) -> None:
        self._col = col

    def size(self) -> int:
        "0 if studying is not split into rounds."
        return self._col.get_preferences().reviewing.cards_per_round

    def answered(self) -> int:
        "The number of answers in the current round."
        return self.answered_today() % self.size() if self.size() else 0

    def finished_today(self) -> int:
        return self.answered_today() // self.size() if self.size() else 0

    def is_finished(self) -> bool:
        "True if the last answer completed a round."
        return self.finished_today() > 0 and self.answered() == 0

    def progress(self) -> str:
        """The position of the current card, such as '3 / 10'.

        The total stays the same, even if there are fewer cards left. New cards come
        back several times, so a total that follows them would keep growing."""
        return f"{self.answered() + 1} / {self.size()}"

    def percentage(self) -> int:
        "How much of the current round is done."
        return 100 * self.answered() // self.size() if self.size() else 0

    def button_label(self, cards_left: int) -> str:
        "For the button that starts or continues a round."
        if self.answered():
            return tr.studying_continue_round()
        if self.is_finished():
            return tr.studying_another_round()
        return tr.studying_study_cards(count=min(cards_left, self.size()))

    def answered_today(self) -> int:
        "The number of answers in all rounds of today."
        start_of_day = self._col.sched.day_cutoff - 86_400
        # types from 4 are manual changes, such as setting a due date
        return self._col.db.scalar(
            "select count() from revlog where id >= ? and type < 4", start_of_day * 1000
        )
