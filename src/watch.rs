//! Files that are read again whenever they change.

use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, SystemTime},
};

use crate::{remote::Remote, ui::Ui};

pub(crate) type WatchFn = Box<dyn FnMut(&mut Ui, crate::Result<String>)>;

const LOOK_EVERY: Duration = Duration::from_millis(400);
/// How long a file has to stay the same, as editors may write it in several steps.
const SETTLED: Duration = Duration::from_millis(40);

/// Changes whenever the file does. `None` if there is no such file.
type Stamp = Option<(Option<SystemTime>, u64)>;

fn stamp(path: &Path) -> Stamp {
    fs::metadata(path).ok().map(|m| (m.modified().ok(), m.len()))
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("could not read {}: {e}", path.display()))
}

impl Ui {
    /// Reads a text file and gives it to `f`, now and again whenever it is saved. Made for working
    /// on a look while the application runs:
    ///
    /// ```no_run
    /// # use pleach::prelude::*;
    /// # fn build(ui: &mut Ui) {
    /// ui.watch_file("my.theme", |ui, text| match text.and_then(|t| Ok(Theme::parse(&t)?)) {
    ///     Ok(theme) => ui.set_theme(theme),
    ///     // The last good one stays.
    ///     Err(e) => eprintln!("my.theme: {e}"),
    /// });
    /// # }
    /// ```
    ///
    /// Another thread looks at the file a few times a second, for as long as the interface exists.
    /// The window itself only wakes up when something has changed.
    pub fn watch_file(&mut self, path: impl Into<PathBuf>, f: impl FnMut(&mut Ui, crate::Result<String>) + 'static) {
        let path = path.into();
        let (seen, text, index) = (stamp(&path), read(&path), self.files.len());
        self.files.push(Some(Box::new(f)));
        self.file_changed(index, text);
        let remote = self.remote();
        let run = move || watch(&path, seen, index, &remote);
        if let Err(e) = thread::Builder::new().name("pleach files".into()).spawn(run) {
            self.file_changed(index, Err(format!("could not watch the file: {e}")));
        }
    }

    fn file_changed(&mut self, index: usize, text: Result<String, String>) {
        // Taken out, so that it can use the interface.
        if let Some(mut f) = self.files[index].take() {
            f(self, text.map_err(Into::into));
            self.files[index] = Some(f);
        }
    }
}

fn watch(path: &Path, mut seen: Stamp, index: usize, remote: &Remote) {
    while !remote.is_closed() {
        thread::sleep(LOOK_EVERY);
        let mut now = stamp(path);
        if now == seen {
            continue;
        }
        while std::mem::replace(&mut seen, now) != now {
            thread::sleep(SETTLED);
            now = stamp(path);
        }
        let text = read(path);
        remote.run(move |ui| ui.file_changed(index, text));
    }
}
