# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

from __future__ import annotations

from collections.abc import Sequence

from anki.collection import OpChangesWithCount, OpChangesWithId
from anki.notes import NoteId
from aqt.operations import CollectionOp
from aqt.qt import QWidget
from aqt.utils import tooltip, tr


def set_up_korean_study(*, parent: QWidget) -> CollectionOp[OpChangesWithId]:
    return CollectionOp(parent, lambda col: col.set_up_korean_study())


def fill_korean_pronunciations(
    *, parent: QWidget, note_ids: Sequence[NoteId]
) -> CollectionOp[OpChangesWithCount]:
    return CollectionOp(
        parent, lambda col: col.fill_korean_pronunciations(note_ids)
    ).success(
        lambda out: tooltip(tr.browsing_notes_updated(count=out.count), parent=parent)
    )
