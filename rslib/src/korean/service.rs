// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use crate::prelude::*;
use crate::types::IntoNewtypeVec;

impl crate::services::KoreanService for Collection {
    fn set_up_korean_study(
        &mut self,
        input: anki_proto::korean::SetUpKoreanStudyRequest,
    ) -> Result<anki_proto::collection::OpChangesWithId> {
        self.set_up_korean_study(input.add_starter_words)
            .map(|out| out.map(|deck_id| deck_id.0).into())
    }

    fn add_korean_words(
        &mut self,
        input: anki_proto::generic::String,
    ) -> Result<anki_proto::korean::AddKoreanWordsResponse> {
        let out = self.add_korean_words(&input.val)?;
        Ok(anki_proto::korean::AddKoreanWordsResponse {
            changes: Some(out.changes.into()),
            added: out.output.added,
            duplicates: out.output.duplicates,
            unrecognized_lines: out.output.unrecognized_lines,
        })
    }

    fn fill_korean_forms(
        &mut self,
        input: anki_proto::notes::NoteIds,
    ) -> Result<anki_proto::collection::OpChangesWithCount> {
        self.fill_korean_forms(&input.note_ids.into_newtype(NoteId))
            .map(Into::into)
    }

    fn update_korean_forms_after_edit(
        &mut self,
        input: anki_proto::korean::UpdateKoreanFormsAfterEditRequest,
    ) -> Result<anki_proto::notes::Note> {
        let mut note = input.note.or_invalid("missing note")?.into();
        self.update_korean_forms_after_edit(&mut note, &input.previous_word)?;
        Ok(note.into())
    }
}
