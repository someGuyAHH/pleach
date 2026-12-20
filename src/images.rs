//! Pictures that are read, decoded and shrunk on a thread of their own.
//!
//! Whatever is drawn asks for its picture in every frame until it has it. So a picture that is no
//! longer asked for has gone out of sight, and is skipped if its turn has not come yet.

use std::{
    cmp::Reverse,
    collections::HashMap,
    fmt,
    io::Cursor,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
};

use image::{DynamicImage, ImageDecoder, ImageReader, RgbaImage, imageops};

use crate::{
    draw::Texture,
    geom::{Vec2, vec2},
    remote::Remote,
    ui::Ui,
    widget::NodeId,
};

/// Where a picture comes from: a PNG, JPEG or WebP file, or the bytes of one.
///
/// It is read and decoded on another thread once something shows it. Cloning is cheap. Two sources
/// are equal if they have the same path or key, and then they share one picture in memory.
#[derive(Clone)]
pub struct ImageSource(Arc<Source>);

struct Source {
    key: Key,
    read: Box<dyn Fn() -> crate::Result<Vec<u8>> + Send + Sync>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Key {
    File(PathBuf),
    Named(String),
}

impl ImageSource {
    pub fn file(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let key = Key::File(path.clone());
        ImageSource(Arc::new(Source { key, read: Box::new(move || Ok(std::fs::read(&path)?)) }))
    }

    /// A file held in memory. The `key` tells it apart from others.
    pub fn bytes(key: impl Into<String>, data: impl AsRef<[u8]> + Send + Sync + 'static) -> Self {
        Self::read(key, move || Ok(data.as_ref().to_vec()))
    }

    /// Gets the file from your own code, such as the cover out of a song. `read` runs on another
    /// thread, and again if the picture has left memory or is needed larger. The `key` tells it
    /// apart from others.
    pub fn read(key: impl Into<String>, read: impl Fn() -> crate::Result<Vec<u8>> + Send + Sync + 'static) -> Self {
        ImageSource(Arc::new(Source { key: Key::Named(key.into()), read: Box::new(read) }))
    }

    fn load(&self, need: Need) -> Result<Loaded, String> {
        let load = || -> crate::Result<Loaded> {
            let picture = decode(&(self.0.read)()?)?;
            let size = vec2(picture.width() as f32, picture.height() as f32);
            Ok(Loaded { picture: shrink(picture, need.scale(size)), size })
        };
        // Reading is foreign code, and damaged files can surprise a decoder.
        match catch_unwind(AssertUnwindSafe(load)) {
            Ok(r) => r.map_err(|e| e.to_string()),
            Err(_) => Err("the code that loads this picture panicked".into()),
        }
    }
}

impl PartialEq for ImageSource {
    fn eq(&self, other: &Self) -> bool {
        self.0.key == other.0.key
    }
}

impl Eq for ImageSource {}

impl fmt::Debug for ImageSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ImageSource({:?})", self.0.key)
    }
}

/// Decodes a PNG, JPEG or WebP file, and turns it the way its camera was held.
pub(crate) fn decode(data: &[u8]) -> crate::Result<RgbaImage> {
    let mut decoder = ImageReader::new(Cursor::new(data)).with_guessed_format()?.into_decoder()?;
    let turned = decoder.orientation()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(turned);
    Ok(picture.into_rgba8())
}

fn shrink(mut picture: RgbaImage, scale: f32) -> RgbaImage {
    // Not worth losing sharpness for.
    if scale > 0.8 {
        return picture;
    }
    let side = |n: u32| ((n as f32 * scale).ceil() as u32).max(1);
    let (w, h) = (side(picture.width()), side(picture.height()));
    // Clear pixels have a colour too, which must not leak into their neighbours.
    let clear = picture.pixels().any(|p| p.0[3] < 255);
    if clear {
        for p in picture.pixels_mut() {
            let a = p.0[3] as u32;
            p.0[..3].iter_mut().for_each(|c| *c = ((*c as u32 * a + 127) / 255) as u8);
        }
    }
    let mut small = imageops::thumbnail(&picture, w, h);
    if clear {
        for p in small.pixels_mut().filter(|p| p.0[3] > 0) {
            let a = p.0[3] as u32;
            p.0[..3].iter_mut().for_each(|c| *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8);
        }
    }
    small
}

/// How large a picture has to be, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Need {
    area: Vec2,
    /// Whether it has to fill the area, or only fit in it.
    fill: bool,
}

impl Need {
    pub fn new(area: Vec2, fill: bool) -> Self {
        Need { area, fill }
    }

    /// A little larger, so that a node that grows does not load its picture for every pixel.
    fn rounded_up(self) -> Self {
        let up = |v: f32| {
            let n = (v.ceil() as u32).clamp(32, 1 << 16).next_power_of_two();
            if v <= n as f32 * 0.75 { n as f32 * 0.75 } else { n as f32 }
        };
        Need { area: vec2(up(self.area.x), up(self.area.y)), ..self }
    }

    /// How much a picture of this size can shrink. Never more than 1.0.
    fn scale(&self, size: Vec2) -> f32 {
        let (x, y) = (self.area.x / size.x.max(1.0), self.area.y / size.y.max(1.0));
        (if self.fill { x.max(y) } else { x.min(y) }).min(1.0)
    }
}

/// A decoded picture on its way between threads.
pub(crate) struct Loaded {
    picture: RgbaImage,
    size: Vec2,
}

/// A picture in memory, perhaps smaller than it is in its file.
#[derive(Clone, Debug)]
pub(crate) struct Picture {
    pub texture: Texture,
    /// As in the file.
    pub size: Vec2,
}

impl Picture {
    fn new(l: Loaded) -> Self {
        let (w, h) = l.picture.dimensions();
        Picture { texture: Texture::from_rgba(w, h, l.picture.into_raw()), size: l.size }
    }

    pub fn is_enough(&self, need: Need) -> bool {
        let has = self.texture.size();
        has.x >= self.size.x || has.x + 1.0 >= self.size.x * need.scale(self.size)
    }

    fn bytes(&self) -> usize {
        let s = self.texture.size();
        s.x as usize * s.y as usize * 4
    }
}

type TextureFn = Box<dyn FnOnce(&mut Ui, Result<Texture, String>)>;

enum Asker {
    Nodes(Vec<NodeId>),
    Call(TextureFn),
}

/// A picture that was asked for and is not there yet.
struct Pending {
    ticket: u64,
    source: ImageSource,
    need: Need,
    asker: Asker,
    /// The last frame that asked for it.
    seen: u64,
}

struct Job {
    ticket: u64,
    /// The first frame that asked for it.
    frame: u64,
    source: ImageSource,
    need: Need,
}

#[derive(Default)]
struct Queue {
    jobs: Vec<Job>,
    closed: bool,
}

#[derive(Default)]
struct Worker {
    queue: Mutex<Queue>,
    more: Condvar,
}

impl Worker {
    fn start(remote: Remote) -> std::io::Result<Arc<Self>> {
        let worker = Arc::new(Worker::default());
        let w = worker.clone();
        thread::Builder::new().name("pleach images".into()).spawn(move || {
            while let Some(job) = w.next() {
                let result = job.source.load(job.need);
                remote.run(move |ui| ui.image_loaded(job.ticket, result));
            }
        })?;
        Ok(worker)
    }

    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for something to do. What the latest frame asked for comes first, from top to bottom.
    fn next(&self) -> Option<Job> {
        let mut queue = self.lock();
        loop {
            if queue.closed {
                return None;
            }
            let first = (0..queue.jobs.len()).max_by_key(|i| (queue.jobs[*i].frame, Reverse(queue.jobs[*i].ticket)));
            if let Some(i) = first {
                return Some(queue.jobs.swap_remove(i));
            }
            queue = self.more.wait(queue).unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn add(&self, job: Job) {
        self.lock().jobs.push(job);
        self.more.notify_one();
    }

    /// Returns `false` if the job has already been started.
    fn take_back(&self, ticket: u64) -> bool {
        let mut queue = self.lock();
        let before = queue.jobs.len();
        queue.jobs.retain(|j| j.ticket != ticket);
        queue.jobs.len() < before
    }
}

struct Cached {
    picture: Picture,
    used: u64,
}

/// The pictures of one interface.
pub(crate) struct Images {
    cache: HashMap<Key, Cached>,
    /// How many bytes the cache may hold.
    limit: usize,
    /// Counts up with every use of a picture.
    clock: u64,
    pending: Vec<Pending>,
    next_ticket: u64,
    /// What brings pictures back from another thread. Without it, everything waits.
    remote: Option<Remote>,
    worker: Option<Arc<Worker>>,
}

impl Images {
    pub fn new() -> Self {
        Images {
            cache: HashMap::new(),
            limit: 64 << 20,
            clock: 0,
            pending: Vec::new(),
            next_ticket: 0,
            remote: None,
            worker: None,
        }
    }

    pub fn work_in_background(&mut self, remote: Remote) {
        self.remote = Some(remote);
    }

    /// The picture in memory, whatever its size. This also keeps it there for longer.
    pub fn cached(&mut self, source: &ImageSource) -> Option<&Picture> {
        let c = self.cache.get_mut(&source.0.key)?;
        self.clock += 1;
        c.used = self.clock;
        Some(&c.picture)
    }

    fn keep(&mut self, source: &ImageSource, picture: &Picture) {
        let larger = |c: &Cached| c.picture.texture.size().x > picture.texture.size().x;
        if self.cache.get(&source.0.key).is_some_and(larger) {
            return;
        }
        self.clock += 1;
        self.cache.insert(source.0.key.clone(), Cached { picture: picture.clone(), used: self.clock });
        self.limit_memory();
    }

    fn limit_memory(&mut self) {
        let mut total: usize = self.cache.values().map(|c| c.picture.bytes()).sum();
        while total > self.limit {
            let Some((key, size)) =
                self.cache.iter().min_by_key(|(_, c)| c.used).map(|(k, c)| (k.clone(), c.picture.bytes()))
            else {
                return;
            };
            self.cache.remove(&key);
            total -= size;
        }
    }

    /// Asks the other thread, which is started for the first picture. Hands everything back if there
    /// is none.
    fn ask(&mut self, source: &ImageSource, need: Need, asker: Asker, frame: u64) -> Result<(), Asker> {
        if self.worker.is_none() {
            self.worker = self.remote.clone().and_then(|r| Worker::start(r).ok());
        }
        let Some(worker) = &self.worker else { return Err(asker) };
        self.next_ticket += 1;
        let ticket = self.next_ticket;
        worker.add(Job { ticket, frame, source: source.clone(), need });
        self.pending.push(Pending { ticket, source: source.clone(), need, asker, seen: frame });
        Ok(())
    }

    /// Skips the pictures that this frame did not ask for.
    pub fn skip_unseen(&mut self, frame: u64) {
        let Some(worker) = &self.worker else { return };
        self.pending.retain(|p| p.seen == frame || matches!(p.asker, Asker::Call(_)) || !worker.take_back(p.ticket));
    }
}

impl Drop for Images {
    fn drop(&mut self) {
        if let Some(w) = &self.worker {
            w.lock().closed = true;
            w.more.notify_one();
        }
    }
}

impl Ui {
    /// How much memory pictures from an [`ImageSource`] may take while nothing shows them, in bytes.
    /// It starts at 64 MB. Those that were not shown for the longest time go first.
    pub fn set_image_memory(&mut self, bytes: usize) {
        self.images.limit = bytes;
        self.images.limit_memory();
    }

    /// Loads a picture again because it has changed, or because it could not be loaded before. What
    /// shows it keeps the old one until the new one is there.
    pub fn forget_image(&mut self, source: &ImageSource) {
        self.images.cache.remove(&source.0.key);
        let worker = &self.images.worker;
        self.images.pending.retain_mut(|p| {
            let outdated = p.source == *source && matches!(p.asker, Asker::Nodes(_));
            if outdated && let Some(w) = worker {
                w.take_back(p.ticket);
            }
            !outdated
        });
        self.reload_pictures(source);
        self.request_redraw();
    }

    /// Loads a picture on another thread, and then calls `f` with it. No side will be longer than
    /// `max_size`. To show one, [`TextureRect::from_source`](crate::TextureRect::from_source) is all
    /// you need.
    pub fn load_texture(
        &mut self,
        source: &ImageSource,
        max_size: f32,
        f: impl FnOnce(&mut Ui, Result<Texture, String>) + 'static,
    ) {
        let need = Need::new(vec2(max_size, max_size), false);
        let frame = self.frame();
        if let Err(Asker::Call(f)) = self.images.ask(source, need, Asker::Call(Box::new(f)), frame) {
            let result = source.load(need).map(|l| Picture::new(l).texture);
            self.after(std::time::Duration::ZERO, move |ui| f(ui, result));
        }
    }

    /// A picture that is large enough, if it is there. If not, the node gets it later, as long as it
    /// keeps asking.
    pub(crate) fn find_picture(
        &mut self,
        node: NodeId,
        source: &ImageSource,
        need: Need,
    ) -> Option<Result<Picture, String>> {
        if let Some(p) = self.images.cached(source).filter(|p| p.is_enough(need)) {
            return Some(Ok(p.clone()));
        }
        let (need, frame) = (need.rounded_up(), self.frame());
        for p in &mut self.images.pending {
            if let Asker::Nodes(nodes) = &mut p.asker
                && p.need == need
                && p.source == *source
            {
                p.seen = frame;
                if !nodes.contains(&node) {
                    nodes.push(node);
                }
                return None;
            }
        }
        if self.images.ask(source, need, Asker::Nodes(vec![node]), frame).is_ok() {
            return None;
        }
        let result = source.load(need).map(Picture::new);
        if let Ok(p) = &result {
            self.images.keep(source, p);
        }
        Some(result)
    }

    fn image_loaded(&mut self, ticket: u64, result: Result<Loaded, String>) {
        // Not pending any more if it was forgotten meanwhile.
        let Some(i) = self.images.pending.iter().position(|p| p.ticket == ticket) else { return };
        let Pending { source, asker, .. } = self.images.pending.remove(i);
        let result = result.map(Picture::new);
        match asker {
            Asker::Call(f) => f(self, result.map(|p| p.texture)),
            Asker::Nodes(nodes) => {
                if let Ok(p) = &result {
                    self.images.keep(&source, p);
                }
                for n in nodes {
                    self.give_picture(n, &source, &result);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    #[test]
    fn clear_pixels_do_not_darken_their_neighbours() {
        let stripes = RgbaImage::from_fn(64, 64, |x, _| Rgba(if x % 2 == 0 { [250, 0, 0, 255] } else { [0; 4] }));
        for p in shrink(stripes, 0.25).pixels() {
            assert!(p.0[0] >= 248 && p.0[3].abs_diff(128) < 4, "{p:?}");
        }
    }

    #[test]
    fn a_picture_may_grow_a_little_before_it_is_loaded_again() {
        let area = |w: f32| Need::new(vec2(w, w), true).rounded_up().area.x;
        assert_eq!([1.0, 49.0, 64.0, 65.0, 96.0, 97.0].map(area), [24.0, 64.0, 64.0, 96.0, 96.0, 128.0]);
        for w in 1..3000 {
            assert!(area(w as f32) >= w as f32);
        }
    }
}
