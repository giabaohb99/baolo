//! Lấy lại ảnh cũ từ dữ liệu của Zalo PC chính thức cài trên cùng máy (CHỈ ĐỌC).
//!
//! Máy chủ Zalo xoá ảnh sau một thời gian (CDN trả 404), nhưng Zalo PC giữ bản đã tải ở:
//! `<ZaloData>/media/<uid của mình>/ZaloDownloads/resource/<thread | g<group>>/picture/`
//! với tên tệp `<ts tin nhắn (ms)>_<uid người gửi>_<thread>_<md5>.<jxl|jpg>`.
//!
//! Module này dựng chỉ mục `ts → đường dẫn` theo từng hội thoại và tra theo thời gian tin nhắn.
//! Không ghi, không xoá, không sửa bất cứ thứ gì trong thư mục của Zalo PC.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Chỉ mục một hội thoại: danh sách `(ts ms, đường dẫn)` đã sắp theo `ts`.
type ThreadIndex = Arc<Vec<(i64, PathBuf)>>;

/// Thời gian giữ chỉ mục trong RAM trước khi quét lại thư mục (ảnh mới Zalo PC vừa tải).
const INDEX_TTL: Duration = Duration::from_secs(60);

struct Cache {
    threads: HashMap<String, (Instant, ThreadIndex)>,
    logged: HashSet<String>,
}

fn cache() -> &'static Mutex<Cache> {
    static C: OnceLock<Mutex<Cache>> = OnceLock::new();
    C.get_or_init(|| {
        Mutex::new(Cache {
            threads: HashMap::new(),
            logged: HashSet::new(),
        })
    })
}

/// Các vị trí `ZaloData` có thể có theo từng hệ điều hành.
fn zalo_data_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut push_env = |var: &str, tail: &[&str]| {
        if let Ok(base) = std::env::var(var) {
            if !base.trim().is_empty() {
                let mut p = PathBuf::from(base);
                for t in tail {
                    p.push(t);
                }
                out.push(p);
            }
        }
    };
    push_env("APPDATA", &["ZaloData"]);
    push_env("XDG_CONFIG_HOME", &["ZaloData"]);
    push_env("HOME", &[".config", "ZaloData"]);
    push_env("HOME", &["Library", "Application Support", "ZaloData"]);
    out
}

/// Chỉ nhận mã hội thoại toàn chữ số (bỏ tiền tố `g` nếu có) để không bao giờ ghép ra
/// đường dẫn ngoài thư mục `resource/`.
fn clean_thread_id(thread_id: &str) -> Option<&str> {
    let t = thread_id.trim();
    let t = t.strip_prefix('g').unwrap_or(t);
    (!t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())).then_some(t)
}

/// `1796447867112_<uid>_<thread>_<md5>.jxl` → `1796447867112`.
fn ts_of_file_name(name: &str) -> Option<i64> {
    let (head, _) = name.split_once('_')?;
    if head.len() != 13 || !head.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    head.parse().ok()
}

/// Quét các thư mục `picture/` của một hội thoại dưới gốc `ZaloData` cho trước.
pub fn index_thread_in(root: &Path, thread_id: &str) -> Vec<(i64, PathBuf)> {
    let Some(tid) = clean_thread_id(thread_id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let Ok(accounts) = std::fs::read_dir(root.join("media")) else {
        return out;
    };
    for acc in accounts.flatten() {
        let res = acc.path().join("ZaloDownloads").join("resource");
        for dir_name in [tid.to_string(), format!("g{tid}")] {
            let Ok(files) = std::fs::read_dir(res.join(&dir_name).join("picture")) else {
                continue;
            };
            for f in files.flatten() {
                let name = f.file_name();
                let Some(name) = name.to_str() else { continue };
                if name.ends_with(".rescache") {
                    continue;
                }
                if let Some(ts) = ts_of_file_name(name) {
                    out.push((ts, f.path()));
                }
            }
        }
    }
    out.sort();
    out
}

/// Tìm tệp có `ts` khớp CHÍNH XÁC một trong các mốc thời gian ứng viên (không đoán gần đúng,
/// để không bao giờ hiện nhầm ảnh của tin nhắn khác).
pub fn pick(index: &[(i64, PathBuf)], candidates: &[i64]) -> Option<PathBuf> {
    candidates.iter().filter(|c| **c > 0).find_map(|c| {
        let i = index.partition_point(|(ts, _)| ts < c);
        index.get(i).filter(|(ts, _)| ts == c).map(|(_, p)| p.clone())
    })
}

/// Đường dẫn ảnh Zalo PC đã lưu cho tin nhắn `(thread_id, ts | cli_id)`, nếu có.
pub fn find(thread_id: &str, ts: i64, cli_id: &str) -> Option<String> {
    let tid = clean_thread_id(thread_id)?;
    let candidates = [ts, cli_id.trim().parse::<i64>().unwrap_or(0)];
    if candidates.iter().all(|c| *c <= 0) {
        return None;
    }
    let mut g = cache().lock().ok()?;
    let fresh = g
        .threads
        .get(tid)
        .filter(|(at, _)| at.elapsed() < INDEX_TTL)
        .map(|(_, idx)| idx.clone());
    let index = match fresh {
        Some(idx) => idx,
        None => {
            let mut all = Vec::new();
            for root in zalo_data_roots() {
                all.extend(index_thread_in(&root, tid));
            }
            all.sort();
            let idx: ThreadIndex = Arc::new(all);
            g.threads.insert(tid.to_string(), (Instant::now(), idx.clone()));
            idx
        }
    };
    let hit = pick(&index, &candidates);
    // Ghi log mỗi ảnh đúng 1 lần để biết tỉ lệ khớp mà không làm ngập `app.log`.
    let log_key = format!("{tid}:{ts}:{cli_id}");
    if g.logged.insert(log_key) {
        match &hit {
            Some(_) => tracing::info!("[zalopc] tìm thấy ảnh cũ trong ZaloData (ts={ts})"),
            None => {
                let nearest = index
                    .iter()
                    .flat_map(|(t, _)| candidates.iter().filter(|c| **c > 0).map(move |c| (t - c).abs()))
                    .min()
                    .unwrap_or(-1);
                tracing::info!(
                    "[zalopc] không có ảnh khớp trong ZaloData (ts={ts}, cli={cli_id}, {} tệp, lệch gần nhất {nearest} ms)",
                    index.len()
                );
            }
        }
    }
    hit.map(|p| p.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("baolo-zalopc-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        p
    }

    fn touch(root: &Path, acc: &str, thread_dir: &str, name: &str) {
        let d = root
            .join("media")
            .join(acc)
            .join("ZaloDownloads")
            .join("resource")
            .join(thread_dir)
            .join("picture");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(name), b"x").unwrap();
    }

    #[test]
    fn indexes_user_and_group_threads_and_matches_exact_ts() {
        let root = temp_root("idx");
        touch(&root, "111", "222", "1796447867112_111_222_71ae8ebc1de71cadaa85e19f61e41bd0.jxl");
        touch(&root, "111", "222", "1796447869999_222_222_c8e872bb61ec50f53421b3f3e44b88e2.jpg");
        touch(&root, "111", "222", ".rescache");
        touch(&root, "111", "222", "not-a-photo.txt");
        touch(&root, "111", "g333", "1700000000001_444_g333_0715a52429e01c0a5a2074ec4f184c7f");

        let user = index_thread_in(&root, "222");
        assert_eq!(user.len(), 2);
        assert!(pick(&user, &[1796447867112]).unwrap().to_string_lossy().ends_with(".jxl"));
        assert!(pick(&user, &[0, 1796447869999]).unwrap().to_string_lossy().ends_with(".jpg"));
        // Lệch 1 ms cũng không nhận: thà báo lỗi còn hơn hiện nhầm ảnh.
        assert!(pick(&user, &[1796447867113]).is_none());

        // Nhóm: nhận cả mã có lẫn không có tiền tố `g`.
        assert_eq!(index_thread_in(&root, "333").len(), 1);
        assert_eq!(index_thread_in(&root, "g333").len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_unsafe_thread_ids_and_bad_names() {
        let root = temp_root("safe");
        touch(&root, "111", "222", "1796447867112_111_222_abc.jxl");
        assert!(index_thread_in(&root, "../222").is_empty());
        assert!(index_thread_in(&root, "").is_empty());
        assert!(index_thread_in(&root, "22a").is_empty());
        assert_eq!(ts_of_file_name("123_a_b_c.jxl"), None);
        assert_eq!(ts_of_file_name("1796447867112.jxl"), None);
        assert_eq!(ts_of_file_name("1796447867112_a.jxl"), Some(1796447867112));
        let _ = std::fs::remove_dir_all(&root);
    }
}
