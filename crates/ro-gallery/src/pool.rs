//! Sınırlı küçük resim işçi havuzu.
//!
//! * İş parçacığı sayısı `max(1, çekirdek - 1)`; boştayken hepsi koşul değişkeninde bekler (CPU ~0).
//! * Kuyruk her görünür-aralık güncellemesinde bütünüyle değiştirilir: görünen öğeler önde, ekrandan
//!   çıkanlar kuyruktan düşer (iptal). Çalışmakta olan iş bitirilir.
//! * Sonuç `on_done` ile bildirilir (arayüz iş parçacığına aktarmak çağıranın işidir).

use crate::thumbs::{Bucket, Outcome, Thumbnailer};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// Görünüm dönemi: görünüm yeniden kurulduysa sonuç yok sayılır.
    pub epoch: u64,
    /// Görüntü sırasındaki fotoğraf indisi ya da kapak sırası.
    pub key: u32,
    pub cover: bool,
    pub path: String,
    pub need: Bucket,
}

struct Queue {
    jobs: VecDeque<Job>,
    shutdown: bool,
    /// Şu anda iş yürüten işçi sayısı.
    busy: usize,
}

struct Shared {
    queue: Mutex<Queue>,
    cv: Condvar,
}

fn lock(m: &Mutex<Queue>) -> MutexGuard<'_, Queue> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub struct Pool {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

pub fn default_workers() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .saturating_sub(1)
        .max(1)
}

impl Pool {
    pub fn new<F>(workers: usize, thumbs: Arc<Thumbnailer>, on_done: F) -> Self
    where
        F: Fn(Job, Outcome) + Send + Sync + 'static,
    {
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue {
                jobs: VecDeque::new(),
                shutdown: false,
                busy: 0,
            }),
            cv: Condvar::new(),
        });
        let on_done = Arc::new(on_done);
        let workers = (0..workers.max(1))
            .map(|i| {
                let shared = Arc::clone(&shared);
                let thumbs = Arc::clone(&thumbs);
                let on_done = Arc::clone(&on_done);
                std::thread::Builder::new()
                    .name(format!("thumb-{i}"))
                    .spawn(move || worker(&shared, &thumbs, &*on_done))
                    .expect("küçük resim iş parçacığı başlatılamadı")
            })
            .collect();
        Self { shared, workers }
    }

    /// Bekleyen işleri verilenlerle değiştirir (öncelik sırası: baştakiler önce).
    pub fn set_wanted(&self, jobs: Vec<Job>) {
        let mut q = lock(&self.shared.queue);
        q.jobs = jobs.into();
        drop(q);
        self.shared.cv.notify_all();
    }

    #[cfg(test)]
    fn pending(&self) -> usize {
        lock(&self.shared.queue).jobs.len()
    }
}

fn worker(shared: &Shared, thumbs: &Thumbnailer, on_done: &(dyn Fn(Job, Outcome) + Send + Sync)) {
    loop {
        let job = {
            let mut q = lock(&shared.queue);
            loop {
                if q.shutdown {
                    return;
                }
                if let Some(j) = q.jobs.pop_front() {
                    q.busy += 1;
                    break j;
                }
                q = shared
                    .cv
                    .wait(q)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };
        let outcome = thumbs.ensure(&job.path, job.need);
        on_done(job, outcome);
        // Son işçi de boşa çıkınca (kuyruk bitti) çözme tamponlarının bıraktığı yığın belleği geri verilir.
        let mut q = lock(&shared.queue);
        q.busy -= 1;
        let drained = q.busy == 0 && q.jobs.is_empty() && !q.shutdown;
        drop(q);
        if drained {
            crate::app::trim_memory();
        }
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        {
            let mut q = lock(&self.shared.queue);
            q.shutdown = true;
            q.jobs.clear();
        }
        self.shared.cv.notify_all();
        for h in self.workers.drain(..) {
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    #[test]
    fn missing_files_fail_and_queue_is_replaced() {
        let thumbs = Arc::new(Thumbnailer::with_root(
            std::env::temp_dir().join("ro-gallery-pool-test"),
            "0",
        ));
        let done = Arc::new(AtomicUsize::new(0));
        let d2 = Arc::clone(&done);
        let pool = Pool::new(2, thumbs, move |_, o| {
            assert_eq!(o, Outcome::Failed);
            d2.fetch_add(1, Ordering::SeqCst);
        });
        let job = |k: u32| Job {
            epoch: 1,
            key: k,
            cover: false,
            path: format!("/yok/{k}.jpg"),
            need: Bucket::Large,
        };
        pool.set_wanted((0..10).map(job).collect());
        let t = Instant::now();
        while done.load(Ordering::SeqCst) < 10 && t.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(done.load(Ordering::SeqCst), 10);
        assert_eq!(pool.pending(), 0);
        pool.set_wanted(Vec::new());
        assert_eq!(pool.pending(), 0);
    }
}
