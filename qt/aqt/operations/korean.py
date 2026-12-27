# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

from __future__ import annotations

from collections.abc import Sequence

from anki.collection import (
    AddKoreanWordsResponse,
    OpChangesWithCount,
    OpChangesWithId,
)
from anki.notes import NoteId
from aqt.operations import CollectionOp
from aqt.qt import QWidget
from aqt.utils import tooltip, tr


def set_up_korean_study(
    *, parent: QWidget, add_starter_words: bool
) -> CollectionOp[OpChangesWithId]:
    return CollectionOp(
        parent, lambda col: col.set_up_korean_study(add_starter_words=add_starter_words)
    )


def add_korean_words(
    *, parent: QWidget, text: str
) -> CollectionOp[AddKoreanWordsResponse]:
    return CollectionOp(parent, lambda col: col.add_korean_words(text))


def fill_korean_forms(
    *, parent: QWidget, note_ids: Sequence[NoteId]
) -> CollectionOp[OpChangesWithCount]:
    return CollectionOp(parent, lambda col: col.fill_korean_forms(note_ids)).success(
        lambda out: tooltip(tr.browsing_notes_updated(count=out.count), parent=parent)
    )
