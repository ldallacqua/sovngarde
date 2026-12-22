# 0004. Generate LOD on the player's PC, with no clicks

- **Status:** proposed
- **Date:** 2026-12-22
- **Summary:** Sovngarde makes the grass cache and the distant world on the player's PC, driving FasterNGIO, xLODGen,
  TexGen and DynDOLOD itself, each into its own output mod.

## Context

The list shows the game's own distant world, which doesn't match its trees, mountains, roads or ground. The owner
called it the biggest problem left, and asked for the generation to run by itself from start to end inside the app.
Almost every comparable list uses the same tools ([../research/lod.md](../research/lod.md)).

CONFLICTS.md ("Generated outputs") asks for a record for each generator. [0003](0003-pgpatcher-on-the-players-pc.md)
is the first. These tools differ from PGPatcher in three ways: they have no autorun switch, they take much longer, and
their plugins end up in the player's saves.

## Options considered

- **Run them on the player's PC, Sovngarde pressing the buttons.** Matches each player's load order. Costs a long run
  and code that depends on the tools' windows.
- **Ship finished output.** Holds many authors' meshes and textures, which CRITERIA.md point 9 rules out, and breaks
  as soon as a player adds a mod.
- **Tell the player how to do it.** What most guides do. The owner asked for the opposite.
- **AnvilLOD,** a newer generator with a real command line. Pre-release, and none of the lists read uses it. Worth
  another look later.

## Decision

Run them on the player's PC.

### The order

1. Grass cache (FasterNGIO).
2. Ground (xLODGen), with SSE Terrain Tamriel Extend on only for this step.
3. PGPatcher, as today.
4. TexGen.
5. DynDOLOD, with its occlusion plugin.

A step runs only when what it reads changed. Each keeps its own fingerprint, record and progress, as PGPatcher does,
and no fingerprint counts another generator's output mod or plugins as one of the player's mods.

### One step

1. **Check:** the game and MO2 are closed, .NET Desktop Runtime 10 is there, and the disk has room.
2. **Write the settings** the tool reads at start, so the window opens already filled in.
3. **Turn the old output off,** but keep it.
4. **Start the tool through MO2** for the profile, writing to a folder outside MO2, as the tools' author asks.
5. **Press only known buttons,** found by process, window class and text. An unknown window stops the step and is
   reported in the tool's words. Never "Save, Zip and Exit".
6. **Decide by the log and the boxes.** The window title isn't proof.
7. **Check the output,** then swap it in as the profile's output mod. If anything failed, the old output goes back on.

### Where things go

- Tools in `<workspace>\Tools\`, downloaded from Nexus or GitHub by exact file, size and hash. Never redistributed.
- The list names the tool versions, not the app: DynDOLOD is an alpha that changes often, so a new one should need
  only a list update.
- One output mod per step and profile, on top of the list in the order above. `DynDOLOD.esm` is the last ESM;
  `DynDOLOD.esp` and `Occlusion.esp` close the load order.

### What the player sees

- One "Distant world" row in the Mod list stage: the step it's on, its progress, and the time so far.
- The game can be played before it runs, and a failure never blocks Play.
- Quality follows the graphics preset: DynDOLOD's Low, Medium or High.

## Consequences

- **Saves:** new DynDOLOD plugins on an old save need DynDOLOD's clean save steps. Sovngarde never replaces them
  silently on a profile that has saves: it asks first.
- **The manifest and the installer:** a new schema for the tools and their settings, a new progress phase, and the
  UI review for the Mod list and Ready stages.
- **Time and disk:** possibly more than an hour and many gigabytes. Measured in the lab before release.
- **Other mods:** mods that only make sense with DynDOLOD are allowed. The "far" grass choice can come back.

## Confirmation

- Every step's log has its success line, for every world.
- No tool window is left open, and nobody clicked one.
- The in-world test passes 16 of 16 on the candidate, and Overwrite gains no files.
- Pictures from the same places, before and after, show the ground, trees and mountains matching near and far.

## Revisit when

- DynDOLOD gets an autorun switch, or its windows change.
- AnvilLOD, or another command-line generator, is used by established lists.

## Evidence

- [../research/lod.md](../research/lod.md).
- [DynDOLOD's command line](https://dyndolod.info/Help/Command-Line-Argument) and its author's
  [answer on automation](https://stepmodifications.org/forum/topic/14995-does-dyndolod-support-being-run-from-the-command-line-im-trying-to-automate-my-process/).
