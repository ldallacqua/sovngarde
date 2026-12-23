use super::*;

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn mods_on(profile: &Path) -> Vec<String> {
    mo2::read_modlist_in(profile).into_iter().filter(|m| m.enabled && !m.separator).map(|m| m.name).collect()
}

fn active(profile: &Path) -> Vec<String> {
    std::fs::read_to_string(profile.join("plugins.txt"))
        .unwrap()
        .lines()
        .filter_map(|l| l.strip_prefix('*').map(String::from))
        .collect()
}

/// A `Curation` profile with one mod, the extended ground (off), and every step's output on.
fn lab() -> (tempfile::TempDir, Layout, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path());
    let profile = layout.mo2().join("profiles").join(LAB_PROFILE);
    let outputs: Vec<&str> = Step::ALL.iter().rev().map(|s| s.output_mod(LAB_PROFILE).unwrap()).collect();
    let on: String = outputs.iter().map(|o| format!("+{o}\r\n")).collect();
    write(&profile.join("modlist.txt"), &format!("# MO2\r\n{on}+Trees\r\n-Extend\r\n"));
    write(
        &profile.join("plugins.txt"),
        "# header\r\n*DynDOLOD.esm\r\n*Trees.esp\r\n*DynDOLOD.esp\r\n*Occlusion.esp\r\n",
    );
    write(
        &profile.join("loadorder.txt"),
        "# header\r\nSkyrim.esm\r\nDynDOLOD.esm\r\nTrees.esp\r\nDynDOLOD.esp\r\nOcclusion.esp\r\n",
    );
    write(&layout.mo2_mods().join("Trees/Trees.esp"), "x");
    write(&layout.mo2_mods().join("Extend").join(EXTEND_PLUGIN), "x");
    for output in outputs {
        write(&layout.mo2_mods().join(output).join("made.txt"), "old");
    }
    let run = Run {
        step: Step::Objects,
        quality: Quality::High,
        fingerprint: String::new(),
        finished: Utc::now(),
        seconds: 1,
        files: 1,
        bytes: 1,
        plugins: ["DynDOLOD.esm", "DynDOLOD.esp", "Occlusion.esp"].map(String::from).to_vec(),
        worlds: Vec::new(),
    };
    write(&record_path(&layout, LAB_PROFILE, Step::Objects), &serde_json::to_string(&run).unwrap());
    (dir, layout, profile)
}

#[test]
fn a_step_reads_the_game_without_the_outputs_it_replaces() {
    let (_dir, _layout, profile) = lab();
    let off = set_aside(LAB_PROFILE, &profile, &[Step::Ground, Step::Textures, Step::Objects]).unwrap();
    assert_eq!(off, [Step::Ground, Step::Textures, Step::Objects]);
    assert_eq!(mods_on(&profile), ["Sovngarde Grass Cache (RC)", "Trees"]);
    assert_eq!(active(&profile), ["Trees.esp"]);
}

#[test]
fn the_outputs_go_back_in_order_with_their_plugins() {
    let (_dir, layout, profile) = lab();
    let off = set_aside(LAB_PROFILE, &profile, &Step::ALL).unwrap();
    put_back(&layout, LAB_PROFILE, &off).unwrap();
    // MO2 writes the winner first.
    assert_eq!(
        mods_on(&profile),
        [
            "Sovngarde DynDOLOD (RC)",
            "Sovngarde TexGen (RC)",
            "Sovngarde Ground LOD (RC)",
            "Sovngarde Grass Cache (RC)",
            "Trees"
        ]
    );
    assert_eq!(active(&profile), ["DynDOLOD.esm", "Trees.esp", "DynDOLOD.esp", "Occlusion.esp"]);
}

#[test]
fn a_run_cut_short_is_undone() {
    let (_dir, layout, profile) = lab();
    assert!(!recover(&layout, LAB_PROFILE).unwrap());
    // As the ground step leaves the profile while it runs.
    set_aside(LAB_PROFILE, &profile, &[Step::Ground, Step::Textures, Step::Objects]).unwrap();
    mo2::set_mods_enabled_in(&profile, &[("Extend".into(), true)]).unwrap();
    generated::put_last_master(&profile, EXTEND_PLUGIN, |p| p.ends_with(".esm")).unwrap();
    assert!(active(&profile).contains(&EXTEND_PLUGIN.to_string()));
    let aside = state_dir(&layout, LAB_PROFILE).join(ASIDE_FILE);
    write(&aside, r#"["ground","textures","objects"]"#);

    assert!(recover(&layout, LAB_PROFILE).unwrap());
    assert!(!mods_on(&profile).contains(&"Extend".to_string()));
    assert_eq!(mods_on(&profile).len(), 5);
    assert_eq!(active(&profile), ["DynDOLOD.esm", "Trees.esp", "DynDOLOD.esp", "Occlusion.esp"]);
    assert!(!aside.exists());
}

#[test]
fn new_output_takes_the_old_ones_place() {
    let (_dir, layout, _profile) = lab();
    let out = work_output(&layout, LAB_PROFILE, Step::Ground);
    write(&out.join("made.txt"), "new");
    let dest = layout.mo2_mods().join(Step::Ground.output_mod(LAB_PROFILE).unwrap());
    replace_output(&layout, LAB_PROFILE, Step::Ground, &out, &dest).unwrap();
    assert_eq!(std::fs::read_to_string(dest.join("made.txt")).unwrap(), "new");
    assert!(dest.join("meta.ini").is_file() && !out.exists());
}
