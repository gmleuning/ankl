# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

"""The dialogs of the Korean menu, and support for Korean notes in the editor."""

from __future__ import annotations

import aqt
import aqt.main
from anki.collection import (
    AddKoreanWordsResponse,
    Collection,
    OpChangesWithId,
    SearchNode,
)
from anki.korean_pb2 import KoreanField
from anki.models import NotetypeDict
from anki.notes import Note
from anki.notetypes_pb2 import StockNotetype
from aqt import gui_hooks
from aqt.operations.korean import add_korean_words, set_up_korean_study
from aqt.qt import *
from aqt.utils import (
    disable_help_button,
    restoreGeom,
    saveGeom,
    show_info,
    tooltip,
    tr,
)

VOCABULARY = StockNotetype.ORIGINAL_STOCK_KIND_KOREAN_VOCABULARY
SENTENCE = StockNotetype.ORIGINAL_STOCK_KIND_KOREAN_SENTENCE


def is_vocabulary(notetype: NotetypeDict) -> bool:
    return notetype.get("originalStockKind") == VOCABULARY


def vocabulary_notetype(col: Collection) -> NotetypeDict | None:
    return next((nt for nt in col.models.all() if is_vocabulary(nt)), None)


def has_all_fields(notetype: NotetypeDict) -> bool:
    "False if the notetype was added by an earlier version."
    tags = {field.get("tag") for field in notetype["flds"]}
    return tags.issuperset(KoreanField.values())


def difficult_words_search(col: Collection) -> str:
    "Cards that are not shown any more, because they were forgotten too often."
    notetypes = [
        SearchNode(note=nt["name"])
        for nt in col.models.all()
        if nt.get("originalStockKind") in (VOCABULARY, SENTENCE)
    ]
    if not notetypes:
        return ""
    return col.build_search_string(
        col.group_searches(*notetypes, joiner="OR"),
        SearchNode(tag="leech"),
        SearchNode(card_state=SearchNode.CARD_STATE_SUSPENDED),
    )


class KoreanMenu:
    def __init__(self, mw: aqt.main.AnkiQt) -> None:
        self.mw = mw
        form = mw.form
        qconnect(form.action_add_korean_words.triggered, self.add_words)
        qconnect(form.action_difficult_korean_words.triggered, self.difficult_words)
        qconnect(form.action_set_up_korean_study.triggered, self.set_up)
        FormsUpdater().install()

    def set_up(self) -> None:
        SetUpDialog(self.mw).open()

    def add_words(self) -> None:
        if vocabulary_notetype(self.mw.col):
            AddWordsDialog(self.mw).open()
        else:
            self.set_up()

    def difficult_words(self) -> None:
        search = difficult_words_search(self.mw.col)
        if search and self.mw.col.find_cards(search):
            aqt.dialogs.open("Browser", self.mw, search=(search,))
        else:
            tooltip(tr.korean_no_difficult_words(), parent=self.mw)


class SetUpDialog(QDialog):
    def __init__(self, mw: aqt.main.AnkiQt) -> None:
        super().__init__(mw)
        self.mw = mw
        self.setWindowTitle(tr.korean_set_up_study())
        disable_help_button(self)
        explanation = QLabel(tr.korean_set_up_confirmation(deck=tr.korean_deck_name()))
        explanation.setWordWrap(True)
        self.starter_words = QCheckBox(tr.korean_add_starter_words())
        self.starter_words.setToolTip(tr.korean_add_starter_words_tooltip())
        is_first_time = vocabulary_notetype(mw.col) is None
        # an empty deck is a bad start, but words should not come back uninvited
        self.starter_words.setChecked(is_first_time)
        self.start_on_open = QCheckBox(tr.preferences_start_studying_on_open())
        self.start_on_open.setToolTip(tr.preferences_start_studying_on_open_tooltip())
        self.start_on_open.setChecked(is_first_time or mw.pm.start_studying_on_open())
        buttons = QDialogButtonBox(QDialogButtonBox.StandardButton.Cancel)
        set_up = buttons.addButton(
            tr.korean_set_up(), QDialogButtonBox.ButtonRole.AcceptRole
        )
        qconnect(buttons.accepted, self.accept)
        qconnect(buttons.rejected, self.reject)

        layout = QVBoxLayout(self)
        layout.setSpacing(12)
        layout.addWidget(explanation)
        layout.addWidget(self.starter_words)
        layout.addWidget(self.start_on_open)
        layout.addWidget(buttons)
        # has no effect before the button is part of the dialog
        assert set_up is not None
        set_up.setDefault(True)
        self.setMinimumWidth(480)
        self.setAttribute(Qt.WidgetAttribute.WA_DeleteOnClose)

    def accept(self) -> None:
        notetype = vocabulary_notetype(self.mw.col)
        if (
            notetype
            and not has_all_fields(notetype)
            and not self.mw.confirm_schema_modification()
        ):
            return
        self.mw.pm.set_start_studying_on_open(self.start_on_open.isChecked())
        set_up_korean_study(
            parent=self.mw, add_starter_words=self.starter_words.isChecked()
        ).success(self._on_success).run_in_background()
        super().accept()

    def _on_success(self, _: OpChangesWithId) -> None:
        if self.mw.col.get_config("fsrs"):
            self._take_first_step()
        else:
            show_info(
                tr.korean_turn_on_fsrs(),
                callback=self._take_first_step,
                parent=self.mw,
            )

    def _take_first_step(self) -> None:
        "Study right away, or add a first word if there is nothing to study."
        if not self.mw.start_studying():
            AddWordsDialog(self.mw).open()


class AddWordsDialog(QDialog):
    "Adds a note for each line of text. What was not added is kept for next time."

    GEOMETRY_KEY = "addKoreanWords"
    DRAFT_KEY = "koreanWordsDraft"
    MAX_DUPLICATES_SHOWN = 20

    def __init__(self, mw: aqt.main.AnkiQt) -> None:
        super().__init__(mw)
        self.mw = mw
        self.setWindowTitle(tr.korean_add_words())
        disable_help_button(self)
        self.message = QLabel(tr.korean_add_words_help())
        self.message.setWordWrap(True)
        self.words = QPlainTextEdit()
        self.words.setPlaceholderText("먹다 to eat\n학교 school")
        self.words.setPlainText(mw.pm.profile.get(self.DRAFT_KEY, ""))
        buttons = QDialogButtonBox(QDialogButtonBox.StandardButton.Close)
        self.add_button = buttons.addButton(
            tr.actions_add(), QDialogButtonBox.ButtonRole.ActionRole
        )
        assert self.add_button is not None
        # the enter key alone starts a new line
        self.add_button.setShortcut(QKeySequence("Ctrl+Return"))
        self.add_button.setToolTip(tr.actions_shortcut_key(val="Ctrl+Return"))
        qconnect(self.add_button.clicked, self.add_words)
        qconnect(buttons.rejected, self.reject)

        layout = QVBoxLayout(self)
        layout.addWidget(self.message)
        layout.addWidget(self.words)
        layout.addWidget(buttons)
        self.add_button.setDefault(True)
        self.words.setFocus()
        self.resize(480, 360)
        restoreGeom(self, self.GEOMETRY_KEY)
        self.setAttribute(Qt.WidgetAttribute.WA_DeleteOnClose)

    def add_words(self) -> None:
        if text := self.words.toPlainText().strip():
            add_korean_words(parent=self, text=text).success(
                self._on_added
            ).run_in_background()

    def _on_added(self, out: AddKoreanWordsResponse) -> None:
        self.words.setPlainText("\n".join(out.unrecognized_lines))
        messages = []
        if out.added:
            messages.append(tr.korean_words_added(count=out.added))
        if out.duplicates:
            words = ", ".join(out.duplicates[: self.MAX_DUPLICATES_SHOWN])
            if len(out.duplicates) > self.MAX_DUPLICATES_SHOWN:
                words += ", …"
            messages.append(tr.korean_words_already_exist(words=words))
        if out.unrecognized_lines:
            messages.append(tr.korean_lines_not_recognized())
        if out.duplicates or out.unrecognized_lines:
            self.message.setText("\n\n".join(messages))
        else:
            tooltip(" ".join(messages), parent=self.mw)
            self.accept()

    def done(self, result: int) -> None:
        self.mw.pm.profile[self.DRAFT_KEY] = self.words.toPlainText()
        saveGeom(self, self.GEOMETRY_KEY)
        super().done(result)


class FormsUpdater:
    """Keeps the pronunciation and the polite form up to date in the editor.

    They are updated when the user leaves a field after changing the word."""

    def __init__(self) -> None:
        self._note: Note | None = None
        self._previous_word = ""

    def install(self) -> None:
        gui_hooks.editor_did_focus_field.append(self.on_focus_field)
        gui_hooks.editor_did_unfocus_field.append(self.on_unfocus_field)

    def on_focus_field(self, note: Note, _field_idx: int) -> None:
        self._note = note
        self._previous_word = self._word(note) or ""

    def on_unfocus_field(self, changed: bool, note: Note, _field_idx: int) -> bool:
        word = self._word(note)
        if word is None:
            return changed
        previous_word = self._previous_word if note is self._note else ""
        self._note = note
        self._previous_word = word
        return note.col.update_korean_forms_after_edit(note, previous_word) or changed

    def _word(self, note: Note) -> str | None:
        "None if the note is not for Korean vocabulary."
        notetype = note.note_type()
        if not notetype or not is_vocabulary(notetype):
            return None
        for field, text in zip(notetype["flds"], note.fields):
            if field.get("tag") == KoreanField.KOREAN_FIELD_WORD:
                return text
        return None
