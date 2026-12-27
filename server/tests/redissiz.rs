//! Redis yokken arama sürer; geri geldiğinde kaçan geçersiz kılma telafi edilir.
use serde_json::json;
use studio::cache;

#[test]
fn works_without_redis_and_recovers() {
    let set = |k: &str, v: &str| unsafe { std::env::set_var(k, v) };
    let port = studio::config::get("REDIS_PORT", "6390");
    let name = format!("video_ekibi_test_{}", uuid::Uuid::new_v4().simple());
    set("POSTGRES_DB", &name);
    set("REDIS_PORT", "1");
    let began = std::time::Instant::now();
    assert_eq!(*cache::get("a", || Ok(json!(1))).unwrap(), json!(1));
    cache::invalidate();
    assert_eq!(*cache::get("a", || Ok(json!(2))).unwrap(), json!(2));
    assert!(began.elapsed().as_secs_f64() < 2.0);
    set("REDIS_PORT", &port);
    cache::retry_now();
    cache::get("b", || Ok(json!(1))).unwrap();
    let mut r = cache::connect().unwrap();
    let version: i64 = redis::cmd("GET").arg(cache::name("surum")).query(&mut r).unwrap();
    assert_eq!(version, 1);
    let keys: Vec<String> = redis::cmd("KEYS").arg(format!("{name}:*")).query(&mut r).unwrap();
    for key in keys { let _: () = redis::cmd("DEL").arg(key).query(&mut r).unwrap(); }
}
