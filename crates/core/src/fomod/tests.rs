use std::path::Path;

use super::*;

fn facts() -> Facts {
    Facts {
        game_version: "1.5.97".into(),
        script_extender: Some("2.0.20".into()),
        active_plugins: vec!["Skyrim.esm".into(), "ccQDRSSE002-Firewood.esl".into()],
        data_dirs: vec![],
    }
}

fn choice(step: &str, group: &str, select: &[&str]) -> FomodChoice {
    FomodChoice { step: step.into(), group: group.into(), select: select.iter().map(|s| s.to_string()).collect() }
}

fn write(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

/// Engine Fixes' installer: one DLL per game version, typed by the game version.
const ENGINE_FIXES: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<config xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:noNamespaceSchemaLocation="http://qconsulting.ca/fo3/ModConfig5.0.xsd">
  <moduleName>EngineFixes</moduleName>
  <requiredInstallFiles><folder source="Required" destination="" /></requiredInstallFiles>
  <installSteps order="Explicit">
    <installStep name="Main">
      <optionalFileGroups order="Explicit">
        <group name="DLL" type="SelectExactlyOne">
          <plugins order="Explicit">
            <plugin name="SSE v1.6.1170 (&quot;Anniversary Edition&quot;)">
              <description>For Skyrim AE 1.6.1170</description>
              <files><folder source="AE/SKSE/Plugins" destination="SKSE/Plugins" priority="0" /></files>
              <typeDescriptor><dependencyType><defaultType name="Optional" /><patterns>
                <pattern><dependencies><gameDependency version="1.6.1170" /></dependencies><type name="Recommended" /></pattern>
              </patterns></dependencyType></typeDescriptor>
            </plugin>
            <plugin name="SSE v1.5.97 (&quot;Special Edition&quot;)">
              <description>For Skyrim SE 1.5.97</description>
              <files><folder source="SE\SKSE\Plugins" destination="SKSE\Plugins" priority="0" /></files>
              <typeDescriptor><dependencyType><defaultType name="Optional" /><patterns>
                <pattern><dependencies><gameDependency version="1.6.1170" /></dependencies><type name="Optional" /></pattern>
                <pattern><dependencies><gameDependency version="1.5.97" /></dependencies><type name="Recommended" /></pattern>
              </patterns></dependencyType></typeDescriptor>
            </plugin>
          </plugins>
        </group>
      </optionalFileGroups>
    </installStep>
  </installSteps>
</config>"#;

const SE: &str = "SSE v1.5.97 (\"Special Edition\")";

fn engine_fixes_archive(root: &Path) {
    write(root, "fomod/ModuleConfig.xml", ENGINE_FIXES);
    write(root, "fomod/info.xml", "<fomod/>");
    write(root, "Required/SKSE/Plugins/EngineFixes.toml", "toml");
    write(root, "AE/SKSE/Plugins/EngineFixes.dll", "ae");
    write(root, "SE/SKSE/Plugins/EngineFixes.dll", "se");
}

#[test]
fn runs_an_installer_with_recorded_choices() {
    let installer = parse(ENGINE_FIXES).unwrap();
    assert_eq!(installer.module, "EngineFixes");

    // Without a choice, nothing is picked for us, even with a recommended option.
    let none = run(&installer, &[], &facts());
    assert_eq!(none.problems.len(), 1, "{:?}", none.problems);
    assert!(none.problems[0].contains("Main / DLL: needs a choice, select exactly one"));
    assert!(none.problems[0].contains(&format!("'{SE}' (recommended)")));
    let group = &none.steps[0].groups[0];
    assert!(group.needs_choice && !group.answered);
    assert_eq!(group.options[0].kind, OptionType::Optional);
    assert_eq!(group.options[1].kind, OptionType::Recommended);

    let done = run(&installer, &[choice("Main", "DLL", &[SE])], &facts());
    assert!(done.problems.is_empty(), "{:?}", done.problems);
    let plan: Vec<(&str, &str)> =
        done.files.iter().map(|f| (f.entry.source.as_str(), f.entry.destination.as_str())).collect();
    assert_eq!(plan, [("Required", ""), ("SE/SKSE/Plugins", "SKSE/Plugins")]);
    assert_eq!(done.files[1].from, format!("Main / DLL / {SE}"));

    let dir = tempfile::tempdir().unwrap();
    let staging = dir.path().join("staging");
    engine_fixes_archive(&staging.join("EngineFixes FOMOD Installer"));
    let root = find_root(&staging).unwrap();
    assert!(root.ends_with("EngineFixes FOMOD Installer"));
    let loaded = load(&root).unwrap();
    let done = run(&loaded, &[choice("Main", "DLL", &[SE])], &facts());
    assert_eq!(file_list(&root, &done).unwrap(), ["SKSE/Plugins/EngineFixes.dll", "SKSE/Plugins/EngineFixes.toml"]);
    let target = dir.path().join("mod");
    assert_eq!(install(&root, &done, &target).unwrap(), 2);
    assert_eq!(std::fs::read_to_string(target.join("SKSE/Plugins/EngineFixes.dll")).unwrap(), "se");
    assert!(!target.join("fomod").exists());
}

/// Particle Patch's installer: options set flags, and conditional files with priorities read them.
const PARTICLES: &str = r#"<config>
  <moduleName>Particle Patch</moduleName>
  <installSteps order="Explicit">
    <installStep name="Installation">
      <optionalFileGroups order="Explicit">
        <group name="Installation Format" type="SelectExactlyOne">
          <plugins order="Explicit">
            <plugin name="BSA"><description>
                Core assets in a BSA.&#13;&#10;
                Second line.
              </description>
              <conditionFlags><flag name="bsa">active</flag></conditionFlags>
              <typeDescriptor><type name="Recommended"/></typeDescriptor></plugin>
            <plugin name="Loose Files"><description>Loose.</description>
              <conditionFlags><flag name="bsa">inactive</flag></conditionFlags>
              <typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
          </plugins>
        </group>
        <group name="Remove Fake Glow" type="SelectAny">
          <plugins order="Explicit">
            <plugin name="Remove Candle Glow"><description/>
              <conditionFlags><flag name="nocandleglow">active</flag></conditionFlags>
              <typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
          </plugins>
        </group>
        <group name="Custom Textures" type="SelectExactlyOne">
          <plugins order="Explicit">
            <plugin name="Yes"><description/><conditionFlags><flag name="tex">active</flag></conditionFlags>
              <typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
            <plugin name="No"><description/><conditionFlags><flag name="tex">inactive</flag></conditionFlags>
              <typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
          </plugins>
        </group>
      </optionalFileGroups>
    </installStep>
  </installSteps>
  <conditionalFileInstalls><patterns>
    <pattern><dependencies operator="And"><flagDependency flag="tex" value="active"/></dependencies>
      <files><folder source="assets/tex" destination="" priority="3"/></files></pattern>
    <pattern><dependencies operator="And"><flagDependency flag="bsa" value="active"/></dependencies>
      <files><folder source="assets/bsa" destination="" priority="1"/></files></pattern>
    <pattern><dependencies operator="And"><flagDependency flag="bsa" value="inactive"/></dependencies>
      <files><folder source="assets/loose" destination="" priority="1"/></files></pattern>
    <pattern><dependencies operator="And"><flagDependency flag="nocandleglow" value="active"/></dependencies>
      <files><folder source="assets/candle" destination="" priority="1"/></files></pattern>
    <pattern><dependencies operator="And">
        <flagDependency flag="bsa" value="active"/>
        <fileDependency file="ccQDRSSE002-Firewood.esl" state="Active"/>
      </dependencies>
      <files><file source="assets/campfire/fire.nif" destination="meshes/" priority="1"/></files></pattern>
    <pattern><dependencies operator="And">
        <fileDependency file="ccbgssse069-contest.esl" state="Active"/>
      </dependencies>
      <files><folder source="assets/webmother" destination="" priority="1"/></files></pattern>
    <pattern><dependencies><flagDependency flag="bsa" value="active"/></dependencies>
      <files><file source="plugin/Particle Patch.esp" destination="Particle Patch.esp"/></files></pattern>
  </patterns></conditionalFileInstalls>
</config>"#;

#[test]
fn flags_and_conditional_files_follow_priority() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("x");
    write(&root, "fomod/ModuleConfig.xml", PARTICLES);
    write(&root, "assets/bsa/Particle Patch.bsa", "bsa");
    write(&root, "assets/bsa/textures/effects/cloud.dds", "bsa cloud");
    write(&root, "assets/loose/meshes/a.nif", "loose");
    write(&root, "assets/tex/textures/effects/cloud.dds", "custom cloud");
    write(&root, "assets/candle/meshes/candle.nif", "candle");
    write(&root, "assets/campfire/fire.nif", "fire");
    write(&root, "assets/webmother/meshes/web.nif", "web");
    write(&root, "plugin/Particle Patch.esp", "esp");
    let installer = load(&root).unwrap();
    assert_eq!(installer.steps[0].groups[0].options[0].description, "Core assets in a BSA.\n\nSecond line.");

    let choices = [
        choice("Installation", "Installation Format", &["BSA"]),
        choice("Installation", "Remove Fake Glow", &[]),
        choice("Installation", "Custom Textures", &["Yes"]),
    ];
    let done = run(&installer, &choices, &facts());
    assert!(done.problems.is_empty(), "{:?}", done.problems);
    assert_eq!(done.flags.get("bsa").map(String::as_str), Some("active"));
    assert_eq!(done.flags.get("tex").map(String::as_str), Some("active"));
    // Priority 0 first, then 1 (installer order), then 3; the contest plugin isn't active.
    let sources: Vec<&str> = done.files.iter().map(|f| f.entry.source.as_str()).collect();
    assert_eq!(sources, ["plugin/Particle Patch.esp", "assets/bsa", "assets/campfire/fire.nif", "assets/tex"]);

    let target = dir.path().join("mod");
    install(&root, &done, &target).unwrap();
    // The custom texture (priority 3) wins over the BSA set's copy (priority 1).
    assert_eq!(std::fs::read_to_string(target.join("textures/effects/cloud.dds")).unwrap(), "custom cloud");
    assert_eq!(
        file_list(&root, &done).unwrap(),
        ["meshes/fire.nif", "Particle Patch.bsa", "Particle Patch.esp", "textures/effects/cloud.dds"]
    );

    // Loose files instead, a candle option, and no custom textures.
    let choices = [
        choice("Installation", "Installation Format", &["Loose Files"]),
        choice("Installation", "Remove Fake Glow", &["Remove Candle Glow"]),
        choice("Installation", "Custom Textures", &["No"]),
    ];
    let done = run(&installer, &choices, &facts());
    assert!(done.problems.is_empty(), "{:?}", done.problems);
    assert_eq!(file_list(&root, &done).unwrap(), ["meshes/a.nif", "meshes/candle.nif"]);
}

#[test]
fn hidden_steps_types_and_rules() {
    let xml = r#"<config><moduleName>M</moduleName>
      <moduleDependencies operator="And"><gameDependency version="1.5.97.0"/></moduleDependencies>
      <installSteps>
        <installStep name="B Patches">
          <visible><flagDependency flag="patches" value="yes"/></visible>
          <optionalFileGroups><group name="Patches" type="SelectAny"><plugins>
            <plugin name="USSEP patch"><description/><files><file source="p/u.esp" destination=""/></files>
              <typeDescriptor><dependencyType><defaultType name="NotUsable"/><patterns>
                <pattern><dependencies><fileDependency file="Unofficial Skyrim Special Edition Patch.esp" state="Active"/></dependencies><type name="Optional"/></pattern>
              </patterns></dependencyType></typeDescriptor></plugin>
          </plugins></group></optionalFileGroups>
        </installStep>
        <installStep name="A Main">
          <optionalFileGroups>
            <group name="Core" type="SelectAll"><plugins>
              <plugin name="Core"><description/><files><folder source="core"/></files></plugin>
            </plugins></group>
            <group name="Ask" type="SelectExactlyOne"><plugins>
              <plugin name="Want patches"><description/><conditionFlags><flag name="patches">yes</flag></conditionFlags></plugin>
              <plugin name="No patches"><description/></plugin>
              <plugin name="Old"><description/><typeDescriptor><type name="NotUsable"/></typeDescriptor></plugin>
            </plugins></group>
            <group name="Must" type="SelectAny"><plugins>
              <plugin name="Base"><description/><typeDescriptor><type name="Required"/></typeDescriptor></plugin>
              <plugin name="Extra"><description/></plugin>
            </plugins></group>
          </optionalFileGroups>
        </installStep>
      </installSteps></config>"#;
    let installer = parse(xml).unwrap();
    // Ascending by default: "A Main" comes before "B Patches", and its groups are sorted too.
    assert_eq!(installer.steps[0].name, "A Main");
    let groups: Vec<&str> = installer.steps[0].groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(groups, ["Ask", "Core", "Must"]);

    // "No patches": the patch step stays hidden, and a choice for it is a problem.
    let no =
        [choice("A Main", "Ask", &["No patches"]), choice("A Main", "Must", &[]), choice("B Patches", "Patches", &[])];
    let done = run(&installer, &no, &facts());
    assert_eq!(done.problems, ["B Patches / Patches: that step isn't shown with these choices"]);
    assert!(!done.steps[1].shown);
    assert_eq!(done.steps[1].shown_when.as_deref(), Some("flag patches = yes"));
    // "Select all" needs no choice; a required option is selected without being named.
    let must = &done.steps[0].groups[2];
    assert!(must.options[0].selected && !must.options[1].selected);

    // "Want patches" shows the step. Its option isn't usable without USSEP active.
    let want = [
        choice("A Main", "Ask", &["Want patches"]),
        choice("A Main", "Must", &["Extra"]),
        choice("B Patches", "Patches", &["USSEP patch"]),
    ];
    let done = run(&installer, &want, &facts());
    assert_eq!(done.problems, ["B Patches / Patches: the installer marks 'USSEP patch' as not usable"]);
    let mut with_ussep = facts();
    with_ussep.active_plugins.push("Unofficial Skyrim Special Edition Patch.esp".into());
    let done = run(&installer, &want, &with_ussep);
    assert!(done.problems.is_empty(), "{:?}", done.problems);
    let destinations: Vec<&str> = done.files.iter().map(|f| f.entry.destination.as_str()).collect();
    assert_eq!(destinations, ["core", "u.esp"]);

    // Unknown names, broken rules, a game too old for the installer.
    let bad = [
        choice("A Main", "Ask", &["Want patches", "No patches"]),
        choice("A Main", "Must", &["Typo"]),
        choice("A Main", "Nope", &["x"]),
    ];
    let mut old_game = facts();
    old_game.game_version = "1.5.80".into();
    let done = run(&installer, &bad, &old_game);
    assert_eq!(
        done.problems,
        [
            "the installer needs game 1.5.97.0 or later",
            "A Main / Ask: select exactly one (2 selected)",
            "A Main / Must: no option 'Typo' (options: 'Base' (required), 'Extra')",
            "A Main / Nope: the installer has no such step and group",
        ]
    );
}

#[test]
fn reads_utf16_paths_and_choices() {
    let xml = "<config><moduleName>Wide</moduleName></config>";
    let mut utf16 = vec![0xFF, 0xFE];
    utf16.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    assert_eq!(parse(&decode(&utf16)).unwrap().module, "Wide");
    let declared = "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n<config><moduleName>D</moduleName></config>";
    assert_eq!(parse(declared).unwrap().module, "D");

    // An installer can't reach outside its archive or the mod.
    let escape = r#"<config><requiredInstallFiles><file source="../x.dll" destination="x.dll"/></requiredInstallFiles></config>"#;
    assert!(parse(escape).unwrap_err().contains("leaves its folder"));
    let absolute = r#"<config><requiredInstallFiles><folder source="a" destination="C:\Windows"/></requiredInstallFiles></config>"#;
    assert!(parse(absolute).unwrap_err().contains("isn't relative"));
    let file_dest = r#"<config><requiredInstallFiles>
        <file source="a\b\c.esp"/><file source="a/d.esp" destination=""/><file source="e.esp" destination="x\"/>
      </requiredInstallFiles></config>"#;
    let dests: Vec<String> = parse(file_dest).unwrap().required_files.into_iter().map(|f| f.destination).collect();
    assert_eq!(dests, ["a/b/c.esp", "d.esp", "x/e.esp"]);

    let list = "[[choices]]\nstep = \"Main\"\ngroup = \"DLL\"\nselect = ['SSE v1.5.97 (\"Special Edition\")']\n";
    assert_eq!(read_choices(list).unwrap(), [choice("Main", "DLL", &[SE])]);
    let mod_file =
        "name = \"X\"\n[install]\nkind = \"fomod\"\n[[install.choices]]\nstep = \"A\"\ngroup = \"B\"\nselect = []\n";
    assert_eq!(read_choices(mod_file).unwrap(), [choice("A", "B", &[])]);
    assert!(read_choices("[[choices]]\nstep = \"A\"\ngroup = \"B\"\nselect = [\"x\", \"x\"]\n").is_err());
}

#[test]
fn versions_compare_by_part() {
    assert!(at_least("1.5.97", "1.5.97.0"));
    assert!(at_least("1.5.97", "1.5"));
    assert!(!at_least("1.5.97", "1.6.1170"));
    assert!(!at_least("1.5.97", "1.7"));
    let mut f = facts();
    assert!(Condition::ScriptExtender("0.2.0.20".into()).holds(&BTreeMap::new(), &f));
    assert!(Condition::ScriptExtender("2.0.17".into()).holds(&BTreeMap::new(), &f));
    assert!(!Condition::ScriptExtender("2.2.3".into()).holds(&BTreeMap::new(), &f));
    f.script_extender = None;
    assert!(!Condition::ScriptExtender("2.0.17".into()).holds(&BTreeMap::new(), &f));
}
