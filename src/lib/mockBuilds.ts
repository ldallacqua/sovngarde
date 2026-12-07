// The Mods view's data in the browser preview (`builds::overview` in the app): the bundled list, an optional
// release candidate, and a large made-up list for checking search, filters and folded sections.

import modlistManifest from "../../modlist/manifest.json";
import type { BuildMod, BuildPlugin, BuildSection, Builds } from "./types";

/** A manifest mod's Nexus file. undefined: the list's own files (`bundled`) or a file from a link (`url`). */
export function nexusOf(source: object): { modId: number; fileId: number } | undefined {
  return (source as { nexus?: { modId: number; fileId: number } }).nexus;
}

interface MockState {
  /** Ids of the list's mods that are installed. */
  installed: string[];
  skse: boolean;
  mo2: boolean;
}

/** Which mod each of the list's plugins comes from. */
const LIST_PLUGIN_MOD: Record<string, string> = {
  "Unofficial Skyrim Special Edition Patch.esp": "Unofficial Skyrim Special Edition Patch - USSEP",
  "SkyUI_SE.esp": "SkyUI",
  "Alternate Start - Live Another Life.esp": "Alternate Start - Live Another Life - SSE",
};

/** The installed list, and with `candidate` the release candidate, with two trial mods. */
export function mockBuilds(state: MockState, candidate: boolean): Builds {
  const sections = modlistManifest.sections ?? [];
  const sectionOf = (id: string) => sections.find((s) => s.mods.includes(id))?.name ?? null;
  const listed: BuildMod[] = modlistManifest.mods
    .filter((m) => state.installed.includes(m.id))
    .reverse()
    .map((m) => ({
      name: m.name,
      version: m.version,
      modId: nexusOf(m.source)?.modId ?? null,
      section: sectionOf(m.id),
      inList: true,
      inCandidate: candidate,
      trial: false,
      own: false,
    }));
  // Sovngarde makes the list settings on top, outside the list's mods but inside its top section.
  if (listed.length > 0) {
    listed.unshift({ name: "Sovngarde List Settings", version: null, modId: null, section: listed[0]!.section, inList: true, inCandidate: candidate, trial: false, own: true });
  }
  if (state.skse) {
    listed.push({ name: "SKSE64", version: "2.0.20", modId: 30379, section: sections[0]?.name ?? null, inList: true, inCandidate: candidate, trial: false, own: false });
  }
  const trial: BuildMod[] = candidate
    ? [
        { name: "Static Mesh Improvement Mod - SMIM", version: "2.08", modId: 659, section: "Visuals", inList: false, inCandidate: true, trial: true, own: false },
        { name: "Immersive Citizens - AI Overhaul SSE", version: "0.4.0", modId: 173, section: "Gameplay", inList: false, inCandidate: true, trial: true, own: false },
      ]
    : [];
  const listSections: BuildSection[] = listed.length
    ? [...sections].reverse().map((s) => ({ name: s.name, blurb: s.blurb ?? null, inList: true, inCandidate: candidate }))
    : [];
  const listPlugins: BuildPlugin[] = modlistManifest.plugins
    .filter(() => state.installed.length > 0)
    .map((name) => ({ name, provider: LIST_PLUGIN_MOD[name] ?? null, inList: true, inCandidate: candidate, trial: false }));
  return {
    candidate,
    sections: candidate && listSections.length
      ? [{ name: "Visuals", blurb: null, inList: false, inCandidate: true }, ...listSections]
      : listSections,
    // MO2 order: highest priority first. The trial mods sit at the top of their sections.
    mods: [...(candidate ? [trial[0]!, ...insertAfterSectionTop(listed, trial[1]!)] : listed), ...cleaned(state, candidate)],
    gameContent: state.mo2 ? 78 : 0,
    plugins: candidate
      ? [
          ...listPlugins,
          { name: "SMIM-SE-Merged-All.esp", provider: "Static Mesh Improvement Mod - SMIM", inList: false, inCandidate: true, trial: true },
          { name: "Immersive Citizens - AI Overhaul.esp", provider: "Immersive Citizens - AI Overhaul SSE", inList: false, inCandidate: true, trial: true },
        ]
      : listPlugins,
    anniversaryPlugins: state.mo2 ? 17 : 0,
  };
}

/** The cleaned masters, at the lowest priority below every separator, once the list is installed. */
function cleaned(state: MockState, candidate: boolean): BuildMod[] {
  if (state.installed.length === 0) return [];
  return [{ name: "Sovngarde Clean Masters", version: null, modId: null, section: null, inList: true, inCandidate: candidate, trial: false, own: true }];
}

function insertAfterSectionTop(mods: BuildMod[], mod: BuildMod): BuildMod[] {
  const at = mods.findIndex((m) => m.section === mod.section);
  return at < 0 ? [mod, ...mods] : [...mods.slice(0, at), mod, ...mods.slice(at)];
}

/** Made-up sections and mods, lowest priority first, the size of a real curated list's first hundreds. */
const LARGE_LIST: [string, string, string[]][] = [
  ["Foundation", "Frameworks other mods build on.", ["SKSE64", "Address Library for SKSE Plugins", "Backported Extended ESL Support", "BEES Papyrus Scripts", "PapyrusUtil SE", "powerofthree's Papyrus Extender", "JContainers SE", "ConsoleUtilSSE", "Spell Perk Item Distributor", "Keyword Item Distributor", "Base Object Swapper", "Description Framework"]],
  ["Fixes", "Engine and game bug fixes.", ["Unofficial Skyrim Special Edition Patch - USSEP", "SSE Engine Fixes", "Scrambled Bugs", "Bug Fixes SSE", "Actor Limit Fix", "Animation Limit Crash Fix", "Papyrus Tweaks NG", "Save Game Script Cleaner", "Grass Precache Fix", "Crash Logger SSE"]],
  ["Interface", "Menus, HUD and the Mod Configuration Menu.", ["SkyUI", "SkyHUD", "moreHUD", "moreHUD Inventory Edition", "A Matter of Time", "Better MessageBox Controls", "Quick Loot RE", "TrueHUD", "Compass Navigation Overhaul", "Dear Diary Dark Mode", "Racemenu", "Better Dialogue Controls"]],
  ["Gameplay", "How a game starts and plays.", ["Alternate Start - Live Another Life - SSE", "Immersive Citizens - AI Overhaul SSE", "Simonrim - Adamant", "Simonrim - Mysticism", "Simonrim - Thunderchild", "Simonrim - Apothecary", "Simonrim - Artificer", "Simonrim - Andromeda", "Simonrim - Scion", "Simonrim - Trade and Barter", "Simonrim - Mundus", "Simonrim - Arcanum", "Simonrim - Wildcat", "Simonrim - Diziet", "Simonrim - Hunterborn"]],
  ["Combat", "Fighting, timing and enemy AI.", ["Precision", "Valhalla Combat", "Ultimate Combat", "Smart NPC Potions", "Blade and Blunt", "Stagger on Hit", "Elden Rim Combat", "Combat Gameplay Overhaul Lite", "Archery Gameplay Overhaul", "Wildcat Combat Patches"]],
  ["Quests and places", "New stories and locations.", ["Beyond Skyrim - Bruma", "Clockwork", "Helgen Reborn", "Moonpath to Elsweyr", "The Forgotten City", "Wyrmstooth", "Undeath", "Vigilant", "Falskaar", "Gray Cowl of Nocturnal", "Interesting NPCs", "Legacy of the Dragonborn"]],
  ["NPCs", "The people of Skyrim, how they look and act.", ["Bijin Warmaidens", "Pandorable's NPCs", "Ethereal Elven Overhaul", "Northbourne NPCs", "High Poly Head", "Expressive Facial Animation", "Fix Mouth Bug", "Seasonal Clothing", "Dynamic Follower Dialogue", "Relationship Dialogue Overhaul"]],
  ["Animation", "Movement and idles.", ["Open Animation Replacer", "Dynamic Animation Replacer", "Movement Behavior Overhaul", "True Directional Movement", "Immersive Interactions", "Animated Interactions", "Flinching", "Subtle Idles", "Animated Potions", "Animated Eating"]],
  ["Audio", "Sound and music.", ["Audio Overhaul for Skyrim", "Immersive Sounds Compendium", "Reverb and Ambiance Overhaul", "Sounds of Skyrim", "Music of the Spheres", "The Northern Sea - Music", "Dragonborn Voice Over", "Unofficial Material Fix"]],
  ["Landscape", "Ground, rocks, trees and grass.", ["Majestic Landscapes", "Skyland AIO", "Mountain Mesh Overhaul", "Folkvangr Grass", "Cathedral Landscapes", "Seasons of Skyrim", "Happy Little Trees", "Aspens Ablaze", "Northfire's Bridges", "Rudy HQ Rocks"]],
  ["Visuals", "Textures and meshes for everything else.", ["Static Mesh Improvement Mod - SMIM", "Skyrim 202X", "Noble Skyrim", "Rally's Riverwood", "JS Barenziah's Treasures", "Embers XD", "Water for ENB", "Enhanced Lights and FX", "Particle Patch for ENB", "Window Shadows"]],
  ["Weather and lighting", "Skies, light and color.", ["Azurite Weathers", "Cathedral Weathers", "Lux", "Lux Orbis", "Lux Via", "ENB Light", "Obsidian Weathers", "Natural View Tamriel", "Rudy ENB", "Wonders of Weather"]],
  ["Patches", "Make the mods above work together.", ["Lux - Patch Hub", "Synthesis Output", "Smashed Patch", "Bashed Patch", "Wildcat - Valhalla Patch", "Interesting NPCs - Audio Patch", "Bruma - Landscape Patch", "Final Overrides"]],
];

/** A big list with a release candidate: three trial mods in two sections, and one the candidate turns off. */
export function largeBuilds(): Builds {
  const trial = new Set(["Immersive Citizens - AI Overhaul SSE", "Static Mesh Improvement Mod - SMIM", "Window Shadows"]);
  const dropped = "Bug Fixes SSE";
  const sections: BuildSection[] = [...LARGE_LIST].reverse().map(([name, blurb]) => ({ name, blurb, inList: true, inCandidate: true }));
  const mods: BuildMod[] = [];
  let id = 1000;
  for (const [section, , names] of [...LARGE_LIST].reverse()) {
    for (const name of [...names].reverse()) {
      id += 17;
      const isTrial = trial.has(name);
      mods.push({
        name,
        version: `${1 + (id % 5)}.${id % 10}`,
        modId: id,
        section,
        inList: !isTrial,
        inCandidate: name !== dropped,
        trial: isTrial,
        own: false,
      });
    }
  }
  // Sovngarde's own mods: both builds' PGPatcher output and the list settings on top, the cleaned masters at the
  // bottom. Above them, a trial mod not under a separator yet: the one that needs a section.
  const own = { version: null, modId: null, section: "Patches", trial: false, own: true };
  mods.unshift(
    { ...own, name: "Sovngarde PGPatcher (RC)", inList: false, inCandidate: true },
    { ...own, name: "Sovngarde PGPatcher", inList: true, inCandidate: false },
    { ...own, name: "Sovngarde List Settings", inList: true, inCandidate: true },
  );
  mods.push(
    { name: "Wet and Cold SE", version: "2.0.2", modId: 644, section: null, inList: false, inCandidate: true, trial: true, own: false },
    { ...own, name: "Sovngarde Clean Masters", section: null, inList: true, inCandidate: true },
  );
  // Plugins: most mods bring one, in load order (the lowest priority first, roughly).
  const plugins: BuildPlugin[] = [...mods]
    .reverse()
    .filter((m, i) => !m.own && i % 4 !== 3)
    .map((m) => ({
      name: `${m.name.replace(/[^A-Za-z0-9 -]/g, "")}.esp`,
      provider: m.name,
      inList: m.inList,
      inCandidate: m.inCandidate,
      trial: m.trial,
    }));
  return { candidate: true, sections, mods, gameContent: 78, plugins, anniversaryPlugins: 17 };
}
