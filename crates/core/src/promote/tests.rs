//! The lab against the list and the installed list, in a temp workspace.

use super::*;

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

const LIST: &str = "# The list.\n\nname = \"Test\"\nversion = \"0.1.0\"\nchannel = \"beta\"\nmin_app_version = \
                    \"0.1.0\"\n\n# Load order.\nplugins = [\n  \"SkyUI_SE.esp\", # the menus\n  \"USSEP.esp\",\n]\n\n\
                    [[section]]\nname = \"Base\"\nmods = [\"ussep\", \"skyui\"]\n\n[game]\nid = \"skyrimse\"\nversion = \
                    \"1.5.97\"\nedition = \"anniversary\"\n";

/// A workspace with a Creation Club plugin the game loads by itself and one it doesn't, two list
/// mods, a trial mod, a tool and PGPatcher's output, and a list whose order is the other way round from the lab's.
fn world() -> (tempfile::TempDir, Layout, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let layout = Layout::new(dir.path().join("ws"));
    let stock = layout.stock_game();
    write(&stock.join("Skyrim.ccc"), "ccbgssse001-fish.esm\r\n");
    write(&stock.join("Data/Skyrim.esm"), "x");
    write(&stock.join("Data/ccbgssse001-fish.esm"), "x");
    write(&stock.join("Data/ccbgssse002-exoticarrows.esl"), "x");
    let mods = layout.mo2_mods();
    write(&mods.join("Unofficial Patch/USSEP.esp"), "x");
    write(&mods.join("SkyUI/SkyUI_SE.esp"), "x");
    write(&mods.join("SkyUI/Interface/skyui.swf"), "menu");
    write(&mods.join("Trial/Trial.esp"), "x");
    write(&mods.join("Trial/meta.ini"), "[General]\r\nnotes=Curation trial: file 1\r\n");
    write(&mods.join("Tool/Tool.esp"), "x");
    write(&mods.join("Sovngarde PGPatcher (RC)/PGPatcher.esp"), "x");
    let lab = lab::profile(&layout);
    write(
        &lab.join("modlist.txt"),
        "# h\r\n+Sovngarde PGPatcher (RC)\r\n+Tool\r\n+Trial\r\n+SkyUI\r\n+Unofficial Patch\r\n-Base_separator\r\n",
    );
    write(
        &lab.join("plugins.txt"),
        "# h\r\n*ccbgssse002-exoticarrows.esl\r\n*USSEP.esp\r\n*SkyUI_SE.esp\r\n*Trial.esp\r\nTool.esp\r\n*PGPatcher.esp\r\n",
    );

    let list = dir.path().join("modlist");
    write(&list.join("modlist.toml"), LIST);
    write(
        &list.join("mods/ussep.toml"),
        "name = \"Unofficial Patch\"\nwhy = \"x\"\n[source]\nnexus = { mod = 1, file = 2 }\n",
    );
    write(&list.join("mods/skyui.toml"), "name = \"SkyUI\"\nwhy = \"x\"\n[source]\nnexus = { mod = 3, file = 4 }\n");
    (dir, layout, list)
}

#[test]
fn order_compares_the_lab_with_the_list_and_writes_it() {
    let (_dir, layout, list) = world();
    let got = order(&layout, &list, false).unwrap();
    assert_eq!(got.lab, ["USSEP.esp", "SkyUI_SE.esp"], "the Creation Club and the trial's plugins aren't the list's");
    assert_eq!(got.list, ["SkyUI_SE.esp", "USSEP.esp"]);
    assert!(got.added.is_empty() && got.removed.is_empty());
    assert_eq!(got.moved.len(), 1);
    let left: Vec<_> = got.left_out.iter().map(|l| (l.plugin.as_str(), l.provider.as_deref())).collect();
    assert_eq!(left, [("Trial.esp", Some("Trial"))], "an inactive plugin isn't left out, it's off");
    assert!(!got.same && !got.written);
    assert_eq!(std::fs::read_to_string(list.join("modlist.toml")).unwrap(), LIST, "no write without asking");

    let got = order(&layout, &list, true).unwrap();
    assert!(got.written);
    let text = std::fs::read_to_string(list.join("modlist.toml")).unwrap();
    assert!(text.contains("# Load order.\nplugins = [\n  \"USSEP.esp\",\n  \"SkyUI_SE.esp\",\n]\n\n[[section]]"));
    assert!(text.starts_with("# The list.\n"), "comments outside the array stay");
    assert_eq!(manifest::load_sources(&list).unwrap().list.plugins, ["USSEP.esp", "SkyUI_SE.esp"]);

    let again = order(&layout, &list, true).unwrap();
    assert!(again.same && !again.written && again.moved.is_empty());
}

#[test]
fn order_counts_new_and_gone_plugins() {
    let (_dir, layout, list) = world();
    // The trial got its mods/<id>.toml, and SkyUI left the lab.
    write(&list.join("mods/trial.toml"), "name = \"Trial\"\nwhy = \"x\"\n[source]\nnexus = { mod = 5, file = 6 }\n");
    let text = LIST.replace("mods = [\"ussep\", \"skyui\"]", "mods = [\"ussep\", \"skyui\", \"trial\"]");
    write(&list.join("modlist.toml"), &text);
    write(&lab::profile(&layout).join("plugins.txt"), "# h\r\n*USSEP.esp\r\n*Trial.esp\r\n");
    let got = order(&layout, &list, false).unwrap();
    assert_eq!(got.lab, ["USSEP.esp", "Trial.esp"]);
    assert_eq!(got.added, ["Trial.esp"]);
    assert_eq!(got.removed, ["SkyUI_SE.esp"]);
    assert!(got.moved.is_empty() && got.left_out.is_empty());
}

#[test]
fn replacing_the_plugins_keeps_the_rest_of_the_file() {
    let order = names(&["A.esp", "B [x].esp"]);
    let inline = "name = \"T\"\nversion = \"0.1.0\"\nchannel = \"beta\"\nmin_app_version = \"0.1.0\"\n\
                  plugins = [\"Old.esp\", \"]odd[.esp\"] # old\n[game]\nid = \"skyrimse\"\nversion = \"1.5.97\"\n\
                  edition = \"anniversary\"\n";
    let new = replace_plugins(inline, &order).unwrap();
    assert!(new.contains("plugins = [\n  \"A.esp\",\n  \"B [x].esp\",\n] # old\n[game]"));

    let crlf = inline.replace('\n', "\r\n");
    assert!(replace_plugins(&crlf, &order).unwrap().contains("plugins = [\r\n  \"A.esp\",\r\n"));

    let none = inline.replace("plugins = [\"Old.esp\", \"]odd[.esp\"] # old\n", "");
    assert!(replace_plugins(&none, &order).unwrap_err().to_string().contains("no top-level"));
    // A `plugins` key inside a table isn't the list's.
    let in_table = format!("{none}[other]\nplugins = []\n");
    assert!(replace_plugins(&in_table, &order).is_err());
}

#[test]
fn compare_names_the_fewest_moves() {
    let (a, b, moved) = compare(&names(&["A", "B", "C", "D", "E"]), &names(&["a", "C", "D", "B", "F"]));
    assert_eq!(a, ["E"]);
    assert_eq!(b, ["F"]);
    assert_eq!(moved, ["B"], "B moved; A, C and D kept their order, whatever the case");
}

#[test]
fn diff_compares_the_lab_with_the_installed_list() {
    let (_dir, layout, _list) = world();
    // The one-click install: Default has the list's mods (SkyUI over the patch), and Sovngarde's own mods.
    let default = layout.profile();
    write(
        &default.join("modlist.txt"),
        "# h\r\n+Sovngarde Player Settings\r\n+SkyUI\r\n+Unofficial Patch\r\n-Base_separator\r\n*DLC: Dawnguard\r\n",
    );
    write(&default.join("plugins.txt"), "# h\r\n*ccbgssse002-exoticarrows.esl\r\n*USSEP.esp\r\n*SkyUI_SE.esp\r\n");
    assert!(diff(&layout).unwrap().recorded.is_none());

    let recorded = record(&layout).unwrap();
    assert_eq!((recorded.mods, recorded.files), (4, 5), "Tool, Trial (its meta.ini aside), SkyUI and the patch");

    // The installer put back different files.
    let mods = layout.mo2_mods();
    write(&mods.join("SkyUI/Interface/skyui.swf"), "a bigger menu");
    std::fs::remove_file(mods.join("Unofficial Patch/USSEP.esp")).unwrap();
    write(&mods.join("Unofficial Patch/USSEP.esp.bak"), "x");
    write(&mods.join("SkyUI/meta.ini"), "[General]\r\nnotes=Installed by Sovngarde\r\n");

    let got = diff(&layout).unwrap();
    assert!(!got.same && got.recorded.is_some());
    assert_eq!(got.mods_only_lab, ["Tool", "Trial"]);
    assert!(got.mods_only_list.is_empty() && got.mods_moved.is_empty(), "Sovngarde's own mods don't count");
    assert_eq!(got.plugins_only_lab, ["Trial.esp"]);
    assert!(got.plugins_only_list.is_empty() && got.plugins_moved.is_empty());
    assert_eq!(got.trial, ["Trial"]);
    let files: Vec<_> = got.files.iter().map(|f| (f.name.as_str(), f.missing, f.extra, f.resized)).collect();
    assert_eq!(files, [("SkyUI", 0, 0, 1), ("Unofficial Patch", 1, 1, 0)], "meta.ini isn't compared");
    assert_eq!(got.files[1].missing_paths, ["ussep.esp"]);

    // The lab as the list installed it: the same. Each profile's PGPatcher output is its own, so it doesn't count.
    write(
        &lab::profile(&layout).join("modlist.txt"),
        "# h\r\n+Sovngarde PGPatcher (RC)\r\n+SkyUI\r\n+Unofficial Patch\r\n-Base_separator\r\n",
    );
    write(&mods.join("Sovngarde PGPatcher (RC)/PGPatcher.esp"), "x");
    write(
        &lab::profile(&layout).join("plugins.txt"),
        "# h\r\n*ccbgssse002-exoticarrows.esl\r\n*USSEP.esp\r\n*SkyUI_SE.esp\r\n*PGPatcher.esp\r\n*PG_1.esp\r\n",
    );
    record(&layout).unwrap();
    let same = diff(&layout).unwrap();
    assert!(same.same, "{same:?}");
    assert_eq!((same.lab_mods, same.list_mods, same.lab_plugins, same.list_plugins), (3, 3, 3, 3));
}
