# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

from __future__ import annotations

import aqt
import aqt.main
from anki.collection import Collection
from anki.decks import DailyLimit, DeckId
from aqt.operations.deck import set_daily_limit
from aqt.qt import *
from aqt.utils import disable_help_button, tr

# In simulated years with 85% desired retention, the reviews that result from
# this many new cards stayed below the limit even on busy days. If they didn't,
# a backlog would never get smaller.
CHOICES = [
    DailyLimit(reviews_per_day=20, new_per_day=1),
    DailyLimit(reviews_per_day=40, new_per_day=3),
    DailyLimit(reviews_per_day=60, new_per_day=5),
    DailyLimit(reviews_per_day=100, new_per_day=8),
]
RECOMMENDED = CHOICES[1]


class DailyLimitDialog(QDialog):
    "Limits how much of a backlog is shown in a day, for a deck or all decks."

    def __init__(self, mw: aqt.main.AnkiQt, deck_id: DeckId) -> None:
        super().__init__(mw)
        self._mw = mw
        self._deck_id = deck_id
        self._all_deck_ids = decks_with_cards(mw.col)
        mw.garbage_collect_on_dialog_finish(self)
        disable_help_button(self)
        self.setWindowTitle(tr.deck_config_daily_limit())
        layout = QVBoxLayout(self)

        deck_name = QLabel(mw.col.decks.name(deck_id))
        deck_name.setTextFormat(Qt.TextFormat.PlainText)
        font = deck_name.font()
        font.setBold(True)
        deck_name.setFont(font)
        layout.addWidget(deck_name)
        explanation = QLabel(tr.deck_config_daily_limit_explanation())
        explanation.setWordWrap(True)
        layout.addWidget(explanation)

        self._choices = QButtonGroup(self)
        preselected = current_limit(mw.col, deck_id) or RECOMMENDED
        for index, limit in enumerate(CHOICES):
            button = QRadioButton(
                tr.deck_config_daily_limit_choice(
                    reviews=limit.reviews_per_day, cards=limit.new_per_day
                )
            )
            button.setChecked(limit == preselected)
            self._choices.addButton(button, index)
            layout.addWidget(button)
        no_limit = QRadioButton(tr.deck_config_daily_limit_none())
        self._choices.addButton(no_limit, len(CHOICES))
        layout.addWidget(no_limit)

        self._all_decks = QCheckBox(tr.deck_config_daily_limit_all_decks())
        self._all_decks.setVisible(len(self._all_deck_ids) > 1)
        layout.addWidget(self._all_decks)
        self._total = QLabel()
        self._total.setWordWrap(True)
        layout.addWidget(self._total)
        qconnect(self._choices.idToggled, lambda *_: self._update_total())
        qconnect(self._all_decks.toggled, lambda _: self._update_total())

        buttons = QDialogButtonBox(
            QDialogButtonBox.StandardButton.Ok | QDialogButtonBox.StandardButton.Cancel
        )
        qconnect(buttons.accepted, self.accept)
        qconnect(buttons.rejected, self.reject)
        layout.addWidget(buttons)

    def limit(self) -> DailyLimit | None:
        index = self._choices.checkedId()
        return CHOICES[index] if index in range(len(CHOICES)) else None

    def _update_total(self) -> None:
        "A limit in each of many decks can still be a lot of work."
        limit = self.limit()
        decks = len(self._all_deck_ids)
        self._total.setText(
            tr.deck_config_daily_limit_total(
                decks=decks, reviews=decks * limit.reviews_per_day
            )
            if limit and self._all_decks.isChecked()
            else ""
        )

    def accept(self) -> None:
        deck_ids = self._all_deck_ids if self._all_decks.isChecked() else []
        if self._deck_id not in deck_ids:
            deck_ids = [*deck_ids, self._deck_id]
        set_daily_limit(
            parent=self._mw, deck_ids=deck_ids, limit=self.limit()
        ).run_in_background()
        super().accept()


def current_limit(col: Collection, deck_id: DeckId) -> DailyLimit | None:
    "None if it isn't one of the choices."
    deck = col.decks.get(deck_id)
    assert deck is not None
    for limit in CHOICES:
        if (deck.get("reviewLimit"), deck.get("newLimit")) == (
            limit.reviews_per_day,
            limit.new_per_day,
        ):
            return limit
    return None


def decks_with_cards(col: Collection) -> list[DeckId]:
    "Without subdecks, as their cards count towards the limit of the parent."
    return [
        DeckId(node.deck_id)
        for node in col.sched.deck_due_tree().children
        if node.total_including_children and not node.filtered
    ]
