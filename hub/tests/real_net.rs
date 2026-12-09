//! REAL network checks (ignored by default): registries and GitHub validation.
//! Run: cargo test --test real_net -- --ignored --nocapture
use somnia_hub::error::AppError;
use somnia_hub::{pkgmgr, upm};

fn client() -> reqwest::Client {
    reqwest::Client::builder().timeout(std::time::Duration::from_secs(30)).build().unwrap()
}

#[tokio::test]
#[ignore]
async fn unity_registry_exact_lookup_has_no_search_api() {
    let c = client();
    let d = upm::lookup_detail(&c, upm::UNITY_REGISTRY, "com.unity.cinemachine", None).await.unwrap();
    let i = d.info.unwrap();
    println!("cinemachine latest={:?} versions={} unity(latest)={:?}", i.latest, i.versions.len(), d.versions.first().and_then(|v| v.unity.clone()));
    assert!(i.versions.len() > 5);
    let s = upm::search(&c, upm::UNITY_REGISTRY, "cinemachine", None).await.unwrap();
    assert!(!s.supported, "Unity registry must be reported as having no search endpoint");
    assert!(matches!(upm::lookup(&c, upm::UNITY_REGISTRY, "com.does.not.exist.zzz", None).await, Err(AppError::NotFound(_))));
}

#[tokio::test]
#[ignore]
async fn openupm_search_and_lookup() {
    let c = client();
    let s = upm::search(&c, "https://package.openupm.com", "vrchat", None).await.unwrap();
    println!("openupm 'vrchat': {} results; first={:?}", s.items.len(), s.items.first().map(|p| (&p.name, &p.latest, p.keywords.len())));
    assert!(s.supported && !s.items.is_empty());
    let first = &s.items[0].name;
    let d = upm::lookup_detail(&c, "https://package.openupm.com", first, None).await.unwrap();
    assert!(d.info.unwrap().latest.is_some());
}

#[tokio::test]
#[ignore]
async fn github_validation_real_repos() {
    let c = client();
    // a real UPM package repository (package.json at the root)
    let ok = pkgmgr::validate_github(&c, pkgmgr::GITHUB_RAW, &pkgmgr::parse_git("https://github.com/mob-sakai/ParticleEffectForUGUI.git").unwrap()).await.unwrap();
    println!("UPM repo: {} {}", ok.name, ok.version);
    // an ordinary repository without package.json is NOT installable
    let e = pkgmgr::validate_github(&c, pkgmgr::GITHUB_RAW, &pkgmgr::parse_git("torvalds/linux").unwrap()).await.unwrap_err();
    assert!(matches!(e, AppError::NotFound(_)), "{e:?}");
}

#[tokio::test]
#[ignore]
async fn offline_is_reported_not_hung() {
    // port 9 on localhost refuses; the error must come back quickly as an Http error
    let c = reqwest::Client::builder().timeout(std::time::Duration::from_secs(5)).build().unwrap();
    let t = std::time::Instant::now();
    let e = pkgmgr::validate_github(&c, "http://127.0.0.1:9", &pkgmgr::parse_git("o/r").unwrap()).await.unwrap_err();
    assert!(matches!(e, AppError::Http(_)), "{e:?}");
    assert!(t.elapsed() < std::time::Duration::from_secs(6));
}
