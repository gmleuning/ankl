# Copyright: Anki Software, LLC and contributors
# License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

from collections.abc import Iterator
from pathlib import Path

import pytest

import anki.lang
from anki.collection import Collection
from anki.notes import Note
from aqt.korean import (
    FormsUpdater,
    difficult_words_search,
    has_all_fields,
    vocabulary_notetype,
)

WORD = 0


@pytest.fixture
def col(tmp_path: Path) -> Iterator[Collection]:
    anki.lang.set_lang("en")
    col = Collection(str(tmp_path / "test.anki2"))
    col.set_up_korean_study(add_starter_words=False)
    yield col
    col.close()


@pytest.fixture
def new_note(col: Collection) -> Note:
    notetype = vocabulary_notetype(col)
    assert notetype is not None
    return col.new_note(notetype)


def edit_word(updater: FormsUpdater, note: Note, word: str) -> bool:
    updater.on_focus_field(note, WORD)
    note["Korean"] = word
    return updater.on_unfocus_field(False, note, WORD)


def test_leaving_the_word_field_fills_in_forms(new_note: Note) -> None:
    assert edit_word(FormsUpdater(), new_note, "듣다")

    assert new_note["Pronunciation"] == "듣따"
    assert new_note["Polite Form"] == "들어요"


def test_changing_the_word_updates_forms(new_note: Note) -> None:
    updater = FormsUpdater()
    edit_word(updater, new_note, "듣다")

    edit_word(updater, new_note, "학교")

    assert new_note["Pronunciation"] == "학꾜"
    assert new_note["Polite Form"] == ""


def test_removed_form_is_not_filled_in_again_when_word_is_unchanged(
    new_note: Note,
) -> None:
    updater = FormsUpdater()
    edit_word(updater, new_note, "학교")
    new_note["Pronunciation"] = ""

    assert not edit_word(updater, new_note, "학교")

    assert new_note["Pronunciation"] == ""


def test_editing_other_notetypes_changes_nothing(col: Collection) -> None:
    note = col.new_note(col.models.by_name("Basic"))
    updater = FormsUpdater()
    updater.on_focus_field(note, 0)
    note["Front"] = "학교"

    assert not updater.on_unfocus_field(False, note, 0)

    assert note.fields == ["학교", ""]


def test_changes_by_other_hooks_are_reported(new_note: Note) -> None:
    assert FormsUpdater().on_unfocus_field(True, new_note, WORD)


def test_difficult_words_are_suspended_leeches(col: Collection) -> None:
    col.add_korean_words("학교 school\n나무 tree\n물 water")
    school, tree, _water = col.find_notes("")
    for note_id in school, tree:
        col.tags.bulk_add([note_id], "leech")
    col.sched.suspend_cards(col.card_ids_of_note(school))

    found = col.find_cards(difficult_words_search(col))

    assert found == col.card_ids_of_note(school)


def test_notetype_without_polite_form_is_reported_as_incomplete(
    col: Collection,
) -> None:
    notetype = vocabulary_notetype(col)
    assert notetype is not None
    assert has_all_fields(notetype)

    field = next(f for f in notetype["flds"] if f["name"] == "Polite Form")
    col.models.remove_field(notetype, field)

    assert not has_all_fields(notetype)
