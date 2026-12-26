// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

use crate::prelude::*;
use crate::types::IntoNewtypeVec;

impl crate::services::KoreanService for Collection {
    fn set_up_korean_study(&mut self) -> Result<anki_proto::collection::OpChangesWithId> {
        self.set_up_korean_study()
            .map(|out| out.map(|deck_id| deck_id.0).into())
    }

    fn fill_korean_pronunciations(
        &mut self,
        input: anki_proto::notes::NoteIds,
    ) -> Result<anki_proto::collection::OpChangesWithCount> {
        self.fill_korean_pronunciations(&input.note_ids.into_newtype(NoteId))
            .map(Into::into)
    }
}
