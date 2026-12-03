use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{self, Read},
    path::{Component, Path, PathBuf, Prefix},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

const MAX_BYTES: u64 = 6 * 1024 * 1024;
pub(super) const MAX_IMAGES: usize = 24;

#[derive(Clone, Eq, Hash, PartialEq)]
pub(super) enum Source {
    Local(PathBuf),
    Https(String),
}

impl Source {
    pub(super) fn resolve(url: &str, document: Option<&Path>) -> Option<Self> {
        let url = url.split('#').next()?;
        if url.starts_with("https://") {
            return Some(Self::Https(url.to_owned()));
        }
        if url.is_empty() || url.contains("://") || url.starts_with("//") {
            return None;
        }
        let decoded = percent_encoding::percent_decode_str(url)
            .decode_utf8()
            .ok()?;
        if decoded.contains('\0') {
            return None;
        }
        let path = Path::new(decoded.as_ref());
        match path.components().next()? {
            Component::Prefix(prefix)
                if path.is_absolute()
                    && matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) =>
            {
                Some(Self::Local(path.to_path_buf()))
            }
            Component::Prefix(_) => None,
            _ if !decoded.contains(':') => Some(Self::Local(document?.parent()?.join(path))),
            _ => None,
        }
    }
}

pub(super) struct Image {
    pub bytes: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

enum Asset {
    Pending,
    Loaded(Option<Image>),
}

type ResultSender = mpsc::Sender<(Source, Option<Image>)>;
type ResultChannel = (ResultSender, mpsc::Receiver<(Source, Option<Image>)>);

#[derive(Default)]
pub(super) struct Images {
    cache: HashMap<Source, Asset>,
    local: Option<mpsc::SyncSender<Source>>,
    remote: Option<mpsc::SyncSender<Source>>,
    results: Option<ResultChannel>,
    cancel: Arc<AtomicBool>,
}

impl Images {
    pub(super) fn request(&mut self, keys: impl Iterator<Item = Source>) {
        let keys: HashSet<_> = keys.take(MAX_IMAGES).collect();
        self.cache.retain(|source, _| keys.contains(source));
        for key in keys {
            if self.cache.contains_key(&key) {
                continue;
            }
            let (sender, _) = self.results.get_or_insert_with(mpsc::channel);
            let worker = match key {
                Source::Local(_) => &mut self.local,
                Source::Https(_) => &mut self.remote,
            };
            if worker.is_none() {
                *worker = start_worker(Arc::clone(&self.cancel), sender.clone()).ok();
            }
            if worker
                .as_ref()
                .is_some_and(|worker| worker.try_send(key.clone()).is_ok())
            {
                self.cache.insert(key, Asset::Pending);
            }
        }
    }

    pub(super) fn collect(&mut self) -> bool {
        let mut updated = false;
        if let Some((_, results)) = &self.results {
            for (source, image) in results.try_iter() {
                if let Some(asset @ Asset::Pending) = self.cache.get_mut(&source) {
                    *asset = Asset::Loaded(image);
                    updated = true;
                }
            }
        }
        updated
    }

    pub(super) fn pending(&self) -> bool {
        self.cache
            .values()
            .any(|asset| matches!(asset, Asset::Pending))
    }

    pub(super) fn get(&self, source: &Source) -> Option<&Image> {
        match self.cache.get(source) {
            Some(Asset::Loaded(Some(image))) => Some(image),
            _ => None,
        }
    }
}

impl Drop for Images {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

fn start_worker(
    cancel: Arc<AtomicBool>,
    results: ResultSender,
) -> io::Result<mpsc::SyncSender<Source>> {
    let (sender, requests) = mpsc::sync_channel(MAX_IMAGES);
    std::thread::Builder::new()
        .name("notex-preview-images".into())
        .spawn(move || {
            while let Ok(source) = requests.recv() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let image = load(&source, &cancel).ok();
                if results.send((source, image)).is_err() {
                    break;
                }
            }
        })?;
    Ok(sender)
}

fn load(source: &Source, cancel: &AtomicBool) -> io::Result<Image> {
    let mut bytes = Vec::new();
    match source {
        Source::Local(path) => File::open(path)?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)?,
        Source::Https(url) => crate::plugin_admin::preview_image(url, cancel)?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)?,
    };
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::other("Preview image exceeds the size limit"));
    }
    let size = imagesize::blob_size(&bytes).map_err(io::Error::other)?;
    if size.width == 0 || size.height == 0 || size.width.saturating_mul(size.height) > 16_000_000 {
        return Err(io::Error::other("Preview image dimensions are too large"));
    }
    Ok(Image {
        bytes,
        width: size.width,
        height: size.height,
    })
}
