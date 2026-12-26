# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

from __future__ import annotations

from anki.collection import Collection
from anki.utils import int_time


class StudyRound:
    """A small number of cards, after which the user can stop or continue.

    Answers are counted in the review log, so undoing one is taken into account.
    """

    def __init__(self, col: Collection) -> None:
        self._col = col
        self._started_at = int_time(1000)

    def size(self) -> int:
        "0 if studying is not split into rounds."
        return self._col.get_config("cardsPerRound", 0)

    def answered(self) -> int:
        # types from 4 are manual changes, such as setting a due date
        return self._col.db.scalar(
            "select count() from revlog where id >= ? and type < 4", self._started_at
        )

    def is_finished(self) -> bool:
        size = self.size()
        return size > 0 and self.answered() >= size

    def progress(self, remaining: int) -> str:
        """The position of the current card, such as '3 / 10'.

        `remaining` is the number of cards left to study, including this one."""
        answered = self.answered()
        total = min(max(self.size(), answered + 1), answered + remaining)
        return f"{answered + 1} / {total}"
