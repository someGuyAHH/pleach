//! Finding installed fonts for text the interface has none for.
//!
//! Looking through every font on a computer can take seconds, so it normally happens on a thread of
//! its own. The interface only ever gets the few fonts that it needs.

use std::{
    collections::HashSet,
    sync::mpsc::{Sender, channel},
    thread,
};

use cosmic_text::{
    Buffer, FontSystem, Metrics, Shaping,
    fontdb::{self, FaceInfo},
};

use crate::{remote::Remote, text};

/// Something the interface has no font for.
pub(crate) enum Wanted {
    /// Nothing in particular, but there will be more.
    Soon,
    /// Every face of a family. With a sender, the answer goes there.
    Family(String, Option<Sender<Found>>),
    Letters {
        text: String,
        family: String,
        bold: bool,
        missing: Vec<char>,
    },
}

/// The answer to one or more requests. Letters without a font are answered as well.
#[derive(Default)]
pub(crate) struct Found {
    pub faces: Vec<FaceInfo>,
    pub letters: Vec<(char, bool)>,
}

/// Every installed font.
pub(crate) struct Library {
    fonts: FontSystem,
    /// What the interface has already.
    given: HashSet<fontdb::ID>,
}

impl Library {
    pub fn new(locale: String) -> Self {
        let mut db = text::bundled_fonts();
        let given = db.faces().map(|f| f.id).collect();
        db.load_system_fonts();
        Library { fonts: FontSystem::new_with_locale_and_db(locale, db), given }
    }

    pub fn find(&mut self, wanted: Wanted, found: &mut Found) {
        let ids: Vec<_> = match wanted {
            Wanted::Soon => return,
            Wanted::Family(name, _) => {
                self.fonts.db().faces().filter(|f| text::is_family(f, &name)).map(|f| f.id).collect()
            }
            Wanted::Letters { text, family, bold, missing } => {
                let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(16.0, 16.0));
                buffer.set_text(&text, &text::attrs(&family, bold), Shaping::Advanced, None);
                buffer.shape_until_scroll(&mut self.fonts, false);
                let runs: Vec<_> = buffer.layout_runs().collect();
                let glyphs = runs.iter().flat_map(|r| r.glyphs.iter().map(|g| (&r.text[g.start..g.end], g)));
                let useful = glyphs.filter(|(t, g)| g.glyph_id != 0 && t.chars().any(|c| missing.contains(&c)));
                let ids = useful.map(|(_, g)| g.font_id).collect();
                found.letters.extend(missing.into_iter().map(|c| (c, bold)));
                ids
            }
        };
        for id in ids {
            if self.given.insert(id) {
                found.faces.extend(self.fonts.db().face(id).cloned());
            }
        }
    }
}

/// Starts a thread that answers requests through `remote`, until the sender is dropped.
pub(crate) fn search_in_background(locale: String, remote: Remote) -> std::io::Result<Sender<Wanted>> {
    let (tx, rx) = channel();
    thread::Builder::new().name("pleach fonts".into()).spawn(move || {
        let mut library = Library::new(locale);
        while let Ok(mut first) = rx.recv() {
            let mut found = Found::default();
            let direct = if let Wanted::Family(_, to) = &mut first { to.take() } else { None };
            library.find(first, &mut found);
            if let Some(to) = direct {
                to.send(found).ok();
                continue;
            }
            // Every answer costs a new layout, so whatever else is waiting goes along.
            rx.try_iter().for_each(|w| library.find(w, &mut found));
            let news = !found.faces.is_empty() || !found.letters.is_empty();
            if news && !remote.run(move |ui| ui.fonts_found(found)) {
                return;
            }
        }
    })?;
    Ok(tx)
}
