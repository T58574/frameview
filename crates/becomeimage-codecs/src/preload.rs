use crate::decoder::{DecodedImage, ImageDecoder};
use crossbeam_channel::{unbounded, Receiver, Sender};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

#[derive(Debug)]
struct PreloadRequest {
    priority_paths: Vec<PathBuf>,
}

pub struct PreloadBuffer {
    cache: Arc<RwLock<HashMap<PathBuf, Arc<DecodedImage>>>>,
    max_entries: usize,
    sender: Sender<PreloadRequest>,
    running: Arc<AtomicBool>,
    _worker_thread: Option<JoinHandle<()>>,
}

impl PreloadBuffer {
    pub fn new(max_entries: usize) -> Self {
        let cache = Arc::new(RwLock::new(HashMap::new()));
        let (sender, receiver): (Sender<PreloadRequest>, Receiver<PreloadRequest>) = unbounded();
        let running = Arc::new(AtomicBool::new(true));

        let worker_cache = Arc::clone(&cache);
        let worker_running = Arc::clone(&running);

        let worker_thread = thread::spawn(move || {
            while worker_running.load(Ordering::Relaxed) {
                // Drain requests and only keep the latest
                let mut latest_request = match receiver.recv_timeout(Duration::from_millis(200)) {
                    Ok(req) => req,
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                };

                while let Ok(newer) = receiver.try_recv() {
                    latest_request = newer;
                }

                for path in latest_request.priority_paths {
                    if !worker_running.load(Ordering::Relaxed) {
                        break;
                    }

                    // Check if already in cache
                    {
                        let reader = worker_cache.read();
                        if reader.contains_key(&path) {
                            continue;
                        }
                    }

                    // Decode file
                    if let Ok(decoded) = ImageDecoder::decode_file(&path) {
                        let mut writer = worker_cache.write();
                        if writer.len() >= max_entries {
                            // Simple eviction: pop an arbitrary entry
                            if let Some(evict_key) = writer.keys().next().cloned() {
                                writer.remove(&evict_key);
                            }
                        }
                        writer.insert(path, Arc::new(decoded));
                    }
                }
            }
        });

        Self {
            cache,
            max_entries,
            sender,
            running,
            _worker_thread: Some(worker_thread),
        }
    }

    pub fn request_focus(&self, playlist: &[PathBuf], current_index: usize) {
        if playlist.is_empty() || current_index >= playlist.len() {
            return;
        }

        let mut priority_paths = Vec::with_capacity(3);

        // 1. Current focused image
        priority_paths.push(playlist[current_index].clone());

        // 2. Next image
        if current_index + 1 < playlist.len() {
            priority_paths.push(playlist[current_index + 1].clone());
        }

        // 3. Previous image
        if current_index > 0 {
            priority_paths.push(playlist[current_index - 1].clone());
        }

        let _ = self.sender.send(PreloadRequest { priority_paths });
    }

    pub fn get_cached<P: AsRef<Path>>(&self, path: P) -> Option<Arc<DecodedImage>> {
        let reader = self.cache.read();
        reader.get(path.as_ref()).cloned()
    }

    pub fn insert_cached<P: AsRef<Path>>(&self, path: P, image: DecodedImage) {
        let mut writer = self.cache.write();
        if writer.len() >= self.max_entries
            && let Some(key) = writer.keys().next().cloned()
        {
            writer.remove(&key);
        }
        writer.insert(path.as_ref().to_path_buf(), Arc::new(image));
    }

    pub fn clear(&self) {
        let mut writer = self.cache.write();
        writer.clear();
    }
}

impl Drop for PreloadBuffer {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(handle) = self._worker_thread.take() {
            let _ = handle.join();
        }
    }
}
