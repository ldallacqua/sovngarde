//! The fixtures in `testdata/` are signed with a throwaway key made for these tests (`key.pub`); its secret
//! half was deleted. `ok.json` is list 9.9.0 signed as 9.9.0, `mislabeled.sig` signs the same bytes as 9.8.0, and
//! `needs-app.json` is list 9.9.1 for Sovngarde 99.0.0 with a field this app doesn't know.

use super::*;

const KEY: &str = include_str!("testdata/key.pub");
const OK: &[u8] = include_bytes!("testdata/ok.json");
const OK_SIG: &str = include_str!("testdata/ok.json.sig");
const MISLABELED_SIG: &str = include_str!("testdata/mislabeled.sig");
const NEEDS_APP: &[u8] = include_bytes!("testdata/needs-app.json");
const NEEDS_APP_SIG: &str = include_str!("testdata/needs-app.json.sig");

fn key() -> &'static str {
    KEY.trim()
}

#[test]
fn accepts_a_signed_list_and_refuses_tampering() {
    match accept(OK, OK_SIG, key()).unwrap() {
        Feed::Usable(manifest) => {
            assert_eq!(manifest.version, "9.9.0");
            assert_eq!(manifest.saves_from.as_deref(), Some("9.0.0"));
        }
        other => panic!("{other:?}"),
    }

    let mut tampered = OK.to_vec();
    let at = tampered.iter().position(|&b| b == b'M').unwrap();
    tampered[at] = b'N';
    let error = accept(&tampered, OK_SIG, key()).unwrap_err().to_string();
    assert!(error.contains("doesn't match"), "{error}");

    let error = accept(OK, MISLABELED_SIG, key()).unwrap_err().to_string();
    assert!(error.contains("signed as 9.8.0"), "{error}");

    // The app's real key didn't sign it.
    if let Some(real) = update::public_key() {
        assert!(accept(OK, OK_SIG, real).is_err());
    }
}

#[test]
fn a_list_for_a_newer_app_is_read_from_its_head_only() {
    assert_eq!(
        accept(NEEDS_APP, NEEDS_APP_SIG, key()).unwrap(),
        Feed::NeedsApp(NeedsApp { version: "9.9.1".into(), min_app_version: "99.0.0".into() })
    );
}

#[test]
fn caches_what_verifies_and_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("list");

    let error = store_in(&cache, OK, MISLABELED_SIG, key()).unwrap_err().to_string();
    assert!(error.contains("signed as"), "{error}");
    assert!(!cache.exists());

    let first = store_in(&cache, OK, OK_SIG, key()).unwrap();
    assert_eq!(first, FeedCheck { version: "9.9.0".into(), needs_app: None, changed: true });
    assert!(!store_in(&cache, OK, OK_SIG, key()).unwrap().changed);
    assert_eq!(cached_in(&cache, Some(key())).unwrap().version, "9.9.0");
    assert_eq!(cached_in(&cache, None), None);

    // A file changed on disk afterwards is ignored.
    std::fs::write(cache.join(MANIFEST_FILE), [OK, b" "].concat()).unwrap();
    assert_eq!(cached_in(&cache, Some(key())), None);

    let later = store_in(&cache, NEEDS_APP, NEEDS_APP_SIG, key()).unwrap();
    assert_eq!(later.needs_app.as_deref(), Some("99.0.0"));
    assert_eq!(cached_in(&cache, Some(key())), None);
    assert!(matches!(read_cache(&cache, key()), Some(Feed::NeedsApp(_))));
}

#[test]
fn offers_the_newest_list_for_the_same_game() {
    let bundled = manifest::bundled().unwrap();
    let with = |version: &str| Manifest { version: version.into(), ..bundled.clone() };

    assert_eq!(choose(bundled.clone(), None), bundled);
    assert_eq!(choose(bundled.clone(), Some(with("99.0.0"))).version, "99.0.0");
    assert_eq!(choose(bundled.clone(), Some(with("0.0.1"))), bundled);
    assert_eq!(choose(bundled.clone(), Some(with(&bundled.version))), bundled);

    let mut other_game = with("99.0.0");
    other_game.game.version = "1.6.1170".into();
    assert_eq!(choose(bundled.clone(), Some(other_game)), bundled);
}

#[test]
fn describes_an_update_from_the_lockfile() {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    let bundled = manifest::bundled().unwrap();
    assert_eq!(pending_update(&layout, &bundled), None, "nothing installed: a first install, not an update");

    // The installed list: the bundled one minus its last mod, plus one mod that has left, as version 0.0.1.
    let kept = &bundled.mods[..bundled.mods.len() - 1];
    let mut mods: Vec<modlist::LockedMod> = kept
        .iter()
        .map(|m| modlist::LockedMod {
            id: m.id.clone(),
            folder: m.name.clone(),
            source: m.source.clone(),
            version: m.version.clone(),
            // As the installer records it: the hash tells whether the list's own files changed.
            blake3: m.blake3.clone().unwrap_or_default(),
            files: 1,
        })
        .collect();
    mods[0].source = manifest::Source::Nexus(manifest::NexusFile { mod_id: 1, file_id: 1 });
    mods.push(modlist::LockedMod { id: "gone".into(), folder: "Gone".into(), ..mods[1].clone() });
    for m in &mods {
        std::fs::create_dir_all(layout.mo2_mods().join(&m.folder)).unwrap();
    }
    let lock = modlist::Lockfile {
        name: bundled.name.clone(),
        version: "0.0.1".into(),
        installed_at: chrono::Utc::now(),
        mods,
        plugins: vec![],
        updating_to: None,
        options: vec![],
        options_unseen: vec![],
    };
    std::fs::create_dir_all(layout.internal()).unwrap();
    std::fs::write(modlist::lock_path(&layout), serde_json::to_string(&lock).unwrap()).unwrap();

    let update = pending_update(&layout, &bundled).unwrap();
    assert_eq!((update.added, update.changed, update.removed), (1, 1, 1));
    assert_eq!(update.from, "0.0.1");
    assert_eq!(update.download_size, bundled.mods[0].size + bundled.mods.last().unwrap().size);
    assert!(update.notes_url.ends_with(&format!("list-v{}", bundled.version)));
    // 0.0.1 is older than the list's savesFrom.
    assert!(!update.saves_safe);

    let mut safe = bundled.clone();
    safe.saves_from = Some("0.0.1".into());
    assert!(pending_update(&layout, &safe).unwrap().saves_safe);
    safe.saves_from = None;
    assert!(!pending_update(&layout, &safe).unwrap().saves_safe, "no savesFrom: assume a new game");

    let older = Manifest { version: "0.0.1".into(), ..bundled };
    assert_eq!(pending_update(&layout, &older), None);
}
